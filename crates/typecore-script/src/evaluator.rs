//! Evaluation kept between edits: the engine and the document's loaded modules stay, and an
//! evaluation runs again only the modules an edit reaches.
//!
//! A module's instance depends on its source and on the instances of the modules it imports,
//! and on nothing else when no module writes state another module's evaluation reads. With
//! that, running again a changed module and every module importing it, transitively, in the
//! engine that holds the other modules' instances, gives the tree a new engine running every
//! module gives (`docs/design/architecture.md`, 「빠른 경로」). Whether a document's modules write
//! such state is decided from their source before they are evaluated
//! (`typecore_author::module_state`); the caller passes it as `reuse`.
//!
//! The kept engine answers as a new one would in every other respect too: an evaluation that
//! fails on the kept engine is run again on a new one, which gives the error; an evaluation the
//! interrupt budget could stop on a new engine runs on one; and the engine is started anew once
//! the module instances it holds and no specifier reaches pass the source bytes of the live
//! ones or [`SUPERSEDED_FLOOR`], whichever is larger, which bounds what it holds at twice the
//! document's modules (a small document's at that floor).

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use rquickjs::context::intrinsic;
use rquickjs::{CatchResultExt, Context, Function, Module, Object, Runtime, Value};

use crate::modules::{Given, Graph, Modules, Relinkable};
use crate::{
    Evaluated, HOST_GLOBAL, Host, HostSlot, INTERRUPT_BUDGET, KeptNodes, MEMORY_LIMIT,
    ModuleChanges, ModuleSources, ProductModules, ScriptError, locked, read_document, read_patched,
    read_tree, thrown,
};
use typecore_registry::Node;

/// The globals the JSX runtime answers its component records' generation by, makes the calls
/// of modules run again in a tree by, and holds that tree in.
const GENERATION_GLOBAL: &str = "__tcGeneration";
const RELINK_GLOBAL: &str = "__tcRelink";
const RELINKED_GLOBAL: &str = "__tcRelinked";

/// The global the JSX runtime starts an evaluation by.
const EVALUATION_GLOBAL: &str = "__tcEvaluation";
/// The global answering the elements the JSX runtime has made.
const CALLS_GLOBAL: &str = "__tcElementsMade";
/// The global answering the elements the JSX runtime has walked to make calls again in a tree.
const WALKED_GLOBAL: &str = "__tcElementsWalked";
/// The global answering the entries of lists of children the JSX runtime has looked at to make
/// calls again in a tree.
const SCANNED_GLOBAL: &str = "__tcEntriesScanned";

/// The source bytes of superseded module instances a kept engine may hold whatever the document's
/// size, so a small document is not started anew every few edits.
pub const SUPERSEDED_FLOOR: usize = 1 << 20;

/// An engine with the document's modules loaded in it.
pub(crate) struct Live {
    /// The product whose modules are compiled in.
    product: &'static dyn ProductModules,
    // Dropped before the runtime that owns it.
    context: Context,
    runtime: Runtime,
    graph: Arc<Mutex<Graph>>,
    /// The times the engine has asked whether to stop, in the evaluation running now.
    ticks: Arc<AtomicU64>,
    entry: String,
    /// A bound on the ticks a new engine would take to evaluate the document as it is now: the
    /// ticks of the last evaluation on a new engine and of every evaluation since, each with
    /// one more for the asking the engine carries across evaluations.
    ticks_bound: u64,
    /// What the last reading read of the elements the JSX runtime keeps between evaluations.
    kept: KeptNodes,
    /// Elements read, and elements the JSX runtime made, by the evaluations so far.
    read: u64,
    calls: u64,
    /// Elements the JSX runtime walked to make calls again, by the relinks so far.
    walked: u64,
    /// Entries of lists of children the JSX runtime looked at to make calls again, by the
    /// relinks so far.
    scanned: u64,
    /// The entry specifier the tree the runtime holds in its relinked global stands for: the
    /// entry module's own export is older, its imports bound to modules run again since.
    relinked: Option<String>,
    /// The tree the last evaluation read, while it reported nothing.
    last: Option<Node>,
}

impl Live {
    /// A new engine with `modules` and the document `entry` evaluated in it.
    pub(crate) fn start(
        product: &'static dyn ProductModules,
        modules: ModuleSources,
        entry: &str,
        host: HostSlot,
    ) -> Result<(Live, Evaluated), ScriptError> {
        let runtime = Runtime::new().map_err(|e| ScriptError::Engine(e.to_string()))?;
        runtime.set_memory_limit(MEMORY_LIMIT);
        // The engine's stack check misjudges the WebAssembly stack; running time is bounded
        // by the interrupt budget there as everywhere.
        #[cfg(target_arch = "wasm32")]
        runtime.set_max_stack_size(0);
        let ticks = Arc::new(AtomicU64::new(0));
        let t = ticks.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || {
            t.fetch_add(1, Ordering::Relaxed) > INTERRUPT_BUDGET
        })));
        let graph = Arc::new(Mutex::new(Graph::new(product, modules)));
        let loader = Modules(graph.clone());
        runtime.set_loader(loader.clone(), loader);
        // Everything a document needs except Date, so no module can read the clock.
        let context = Context::custom::<(
            intrinsic::Eval,
            intrinsic::RegExpCompiler,
            intrinsic::RegExp,
            intrinsic::Json,
            intrinsic::Proxy,
            intrinsic::MapSet,
            intrinsic::TypedArrays,
            intrinsic::Promise,
        )>(&runtime)
        .map_err(|e| ScriptError::Engine(e.to_string()))?;
        context.with(|ctx| {
            ctx.eval::<(), _>("Math.random = function random() { throw new Error('Math.random is not available in a document: a document gives the same pages every time'); };")
                .catch(&ctx)
                .map_err(|e| thrown(&ctx, e))?;
            // The data module asks the host of the evaluation running now, so the engine kept
            // between evaluations reads each one's files.
            let ask = Function::new(ctx.clone(), move |request: String| -> String {
                match locked(&host).as_ref() {
                    Some(host) => host.call(&request),
                    None => r#"{"error":"data(): this evaluation reads no data files"}"#.to_string(),
                }
            })
            .map_err(|e| ScriptError::Engine(e.to_string()))?;
            ctx.globals()
                .set(HOST_GLOBAL, ask)
                .map_err(|e| ScriptError::Engine(e.to_string()))
        })?;
        let mut live = Live {
            product,
            context,
            runtime,
            graph,
            ticks,
            entry: entry.to_string(),
            ticks_bound: 0,
            kept: KeptNodes::default(),
            read: 0,
            calls: 0,
            walked: 0,
            scanned: 0,
            relinked: None,
            last: None,
        };
        let evaluated = live.run()?;
        live.ticks_bound = live.ticks.load(Ordering::Relaxed);
        Ok((live, evaluated))
    }

    /// Imports the entry under its current specifier and reads the document.
    fn run(&mut self) -> Result<Evaluated, ScriptError> {
        self.ticks.store(0, Ordering::Relaxed);
        let specifier = {
            let mut graph = locked(&self.graph);
            if graph.files.contains_key(&self.entry) {
                graph.entry(&self.entry)
            } else {
                self.entry.clone()
            }
        };
        let entry = self.entry.as_str();
        let relinked = self.relinked.as_deref() == Some(specifier.as_str());
        if !relinked {
            self.relinked = None;
        }
        let Live {
            product,
            context,
            kept,
            read,
            calls,
            ..
        } = self;
        let product = *product;
        let evaluated = context.with(|ctx| {
            // The JSX runtime starts each evaluation once it is loaded.
            let start: Option<Function> = ctx
                .globals()
                .get(EVALUATION_GLOBAL)
                .map_err(|e| ScriptError::Engine(e.to_string()))?;
            if let Some(start) = start {
                start
                    .call::<_, ()>(())
                    .catch(&ctx)
                    .map_err(|e| thrown(&ctx, e))?;
            }
            let evaluated = if relinked {
                let root: Value = ctx
                    .globals()
                    .get(RELINKED_GLOBAL)
                    .map_err(|e| ScriptError::Engine(e.to_string()))?;
                read_tree(product, root, entry, kept, read)
            } else {
                let promise = Module::import(&ctx, specifier)
                    .catch(&ctx)
                    .map_err(|e| thrown(&ctx, e))?;
                let namespace: Object =
                    promise.finish().catch(&ctx).map_err(|e| thrown(&ctx, e))?;
                read_document(product, &ctx, namespace, entry, kept, read)
            };
            let run: Option<Function> = ctx
                .globals()
                .get(CALLS_GLOBAL)
                .map_err(|e| ScriptError::Engine(e.to_string()))?;
            if let Some(run) = run {
                *calls = run.call(()).catch(&ctx).map_err(|e| thrown(&ctx, e))?;
            }
            evaluated
        });
        self.last = last_tree(&evaluated);
        evaluated
    }

    /// Runs again only the modules whose source changed among `modules`, where the modules
    /// importing them use their exports only as element types ([`Graph::relinkable`]), and
    /// stands each call of the functions they exported made again in the document's tree in place
    /// of running the importers. `Ok(None)` where it cannot: the graph then reruns the
    /// importers as [`Graph::update`] would, for [`Live::run`] to evaluate.
    fn relink(
        &mut self,
        modules: Given,
        changed: Option<&BTreeSet<String>>,
    ) -> Result<Relinked, ScriptError> {
        let relinkable = locked(&self.graph).relinkable(modules, &self.entry, changed);
        let Some(Relinkable { changed, values }) = relinkable else {
            return Ok(Relinked::Not(0));
        };
        self.ticks.store(0, Ordering::Relaxed);
        let entry_specifier = locked(&self.graph).entry(&self.entry);
        let relinked = self.relinked.as_deref() == Some(entry_specifier.as_str());
        let olds: Vec<String> = {
            let graph = locked(&self.graph);
            changed.iter().filter_map(|p| graph.current(p)).collect()
        };
        let graph = Arc::clone(&self.graph);
        let entry = self.entry.clone();
        let Live {
            product,
            context,
            kept,
            read,
            calls,
            walked,
            scanned,
            last,
            ..
        } = self;
        let product = *product;
        let out = context.with(|ctx| -> Result<Option<Evaluated>, ScriptError> {
            let import = |specifier: &str| -> Result<Object, ScriptError> {
                let promise = Module::import(&ctx, specifier.to_string())
                    .catch(&ctx)
                    .map_err(|e| thrown(&ctx, e))?;
                promise.finish().catch(&ctx).map_err(|e| thrown(&ctx, e))
            };
            let root: Value = if relinked {
                ctx.globals()
                    .get(RELINKED_GLOBAL)
                    .map_err(|e| ScriptError::Engine(e.to_string()))?
            } else {
                let namespace = import(&entry_specifier)?;
                namespace
                    .get("default")
                    .catch(&ctx)
                    .map_err(|e| thrown(&ctx, e))?
            };
            // A document exported as a function runs its calls when it is read.
            if root.is_function() || olds.len() != changed.len() {
                return Ok(None);
            }
            let globals = ctx.globals();
            let (generation, relink): (Option<Function>, Option<Function>) = (
                globals
                    .get(GENERATION_GLOBAL)
                    .map_err(|e| ScriptError::Engine(e.to_string()))?,
                globals
                    .get(RELINK_GLOBAL)
                    .map_err(|e| ScriptError::Engine(e.to_string()))?,
            );
            let (Some(generation), Some(relink)) = (generation, relink) else {
                return Ok(None);
            };
            let before: f64 = generation
                .call(())
                .catch(&ctx)
                .map_err(|e| thrown(&ctx, e))?;
            let old_namespaces = olds
                .iter()
                .map(|s| import(s))
                .collect::<Result<Vec<_>, _>>()?;
            let news = locked(&graph).respecify(&changed);
            // A module that throws now throws in the full evaluation too, through its importer.
            let Ok(new_namespaces) = news
                .iter()
                .map(|s| import(s))
                .collect::<Result<Vec<_>, _>>()
            else {
                return Ok(None);
            };
            let tree: Value = relink
                .call((old_namespaces, new_namespaces, values, root, before))
                .catch(&ctx)
                .map_err(|e| thrown(&ctx, e))?;
            if tree.is_null() {
                return Ok(None);
            }
            globals
                .set(RELINKED_GLOBAL, tree.clone())
                .map_err(|e| ScriptError::Engine(e.to_string()))?;
            let changes: Option<Value> = tree
                .as_object()
                .map(|o| o.get("$$tcChanges"))
                .transpose()
                .map_err(|e| ScriptError::Engine(e.to_string()))?;
            let evaluated = match (tree.as_object(), last.as_ref()) {
                (Some(object), Some(previous)) if changes.is_some_and(|c| !c.is_undefined()) => {
                    read_patched(product, object, previous, kept, read)?
                }
                _ => read_tree(product, tree, &entry, kept, read)?,
            };
            let run: Option<Function> = globals
                .get(CALLS_GLOBAL)
                .map_err(|e| ScriptError::Engine(e.to_string()))?;
            if let Some(run) = run {
                *calls = run.call(()).catch(&ctx).map_err(|e| thrown(&ctx, e))?;
            }
            let count: Option<Function> = globals
                .get(WALKED_GLOBAL)
                .map_err(|e| ScriptError::Engine(e.to_string()))?;
            if let Some(count) = count {
                *walked = count.call(()).catch(&ctx).map_err(|e| thrown(&ctx, e))?;
            }
            let count: Option<Function> = globals
                .get(SCANNED_GLOBAL)
                .map_err(|e| ScriptError::Engine(e.to_string()))?;
            if let Some(count) = count {
                *scanned = count.call(()).catch(&ctx).map_err(|e| thrown(&ctx, e))?;
            }
            Ok(Some(evaluated))
        });
        match out {
            Ok(Some(evaluated)) => {
                self.relinked = Some(entry_specifier);
                self.last = last_tree(&Ok(evaluated.clone()));
                Ok(Relinked::Done(Box::new(evaluated), changed.len()))
            }
            Ok(None) => {
                let mut graph = locked(&self.graph);
                if graph.current(&changed[0]).as_deref() != olds.first().map(String::as_str) {
                    let importers = graph.rerun_importers(&changed);
                    return Ok(Relinked::Not(changed.len() + importers));
                }
                Ok(Relinked::Not(0))
            }
            Err(e) => {
                locked(&self.graph).rerun_importers(&changed);
                Err(e)
            }
        }
    }

    /// The bytes the engine has allocated.
    fn memory(&self) -> i64 {
        self.runtime.memory_usage().memory_used_size
    }
}

/// The tree a later relink may share nodes with: one whose reading reported nothing, since a
/// relink reads again only the elements it made anew.
fn last_tree(evaluated: &Result<Evaluated, ScriptError>) -> Option<Node> {
    evaluated
        .as_ref()
        .ok()
        .filter(|e| e.diagnostics.is_empty())
        .map(|e| e.root.clone())
}

/// What [`Live::relink`] did: evaluated the document, running again the modules it counts, or
/// left it to a run, having given the modules it counts new specifiers.
enum Relinked {
    Done(Box<Evaluated>, usize),
    Not(usize),
}

/// What the evaluations of an [`Evaluator`] have run.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reuse {
    /// Evaluations on a new engine: every module run.
    pub full: u64,
    /// Evaluations on the kept engine.
    pub kept: u64,
    /// Modules run again by the evaluations on the kept engine.
    pub modules_rerun: u64,
    /// Evaluations that failed on the kept engine and were run again on a new one.
    pub retried: u64,
    /// Evaluations on the kept engine that ran only the changed modules, their calls made
    /// again in the tree in place of running the modules importing them.
    pub relinked: u64,
    /// Elements of the evaluated trees read from the engine; an element the JSX runtime kept
    /// from the evaluation before is taken as the reading before read it.
    pub elements_read: u64,
    /// Elements the JSX runtime made, function component calls among them; an element it
    /// kept from the evaluation before is not made again.
    pub elements_made: u64,
    /// Elements the JSX runtime walked to make the calls of the modules run again in the tree
    /// it kept, by the evaluations that relinked it; an element made before every call made
    /// again, or holding none of them, is passed over unwalked.
    pub elements_walked: u64,
    /// Entries of lists of children the JSX runtime looked at to make the calls of the
    /// modules run again in the tree it kept, by the evaluations that relinked it; a long list
    /// is looked at only where its index places an element that may hold one of those calls.
    pub entries_scanned: u64,
    /// Spare engines taken in place of the kept one ([`Evaluator::take_spare`]).
    pub spares: u64,
}

/// A new engine with a document's modules evaluated in it, started away from the edits
/// ([`SpareRequest::start`]), for an evaluator to take in place of its kept engine before that
/// engine's superseded module instances pass their bound ([`Evaluator::take_spare`]).
pub struct Spare {
    live: Live,
}

/// What starting a spare engine reads, taken from an evaluator while its superseded module
/// instances near their bound ([`Evaluator::spare_request`]): the modules of the document as
/// linked now, its entry and the host its data reads go to. It holds no reference into the
/// evaluator, so the long start runs wherever its owner runs long jobs.
pub struct SpareRequest {
    product: &'static dyn ProductModules,
    modules: ModuleSources,
    entry: String,
    host: HostSlot,
}

impl SpareRequest {
    /// The new engine, every module of the request evaluated in it.
    ///
    /// # Errors
    ///
    /// The [`ScriptError`] the evaluation gave; the evaluator then starts anew in an edit, as
    /// it does without a spare.
    pub fn start(self) -> Result<Spare, ScriptError> {
        let (live, _) = Live::start(self.product, self.modules, &self.entry, self.host)?;
        Ok(Spare { live })
    }
}

/// The share of the superseded module instances' bound past which an evaluator asks for a
/// spare engine: a quarter of the bound is left for the spare to start in.
const SPARE_AT: (usize, usize) = (3, 4);

/// Evaluates a document again and again, keeping the engine and the modules an edit does not
/// reach between evaluations. Every evaluation answers what [`evaluate`](crate::evaluate)
/// answers for the same modules.
///
/// Bound: the document's modules loaded once, and module instances no specifier reaches up to
/// the source bytes of the live ones or [`SUPERSEDED_FLOOR`], whichever is larger; past that
/// the next evaluation starts a new engine.
pub struct Evaluator {
    /// The product whose modules are compiled in.
    product: &'static dyn ProductModules,
    live: Option<Live>,
    reuse: Reuse,
    /// The host the next evaluation's data reads go to, shared with the kept engine.
    host: HostSlot,
}

impl Evaluator {
    /// No engine yet: the first evaluation starts one with `product`'s modules compiled in.
    pub fn new(product: &'static dyn ProductModules) -> Self {
        Evaluator {
            product,
            live: None,
            reuse: Reuse::default(),
            host: HostSlot::default(),
        }
    }

    /// Evaluates `entry` among `modules`. `reuse` says the modules write no state another
    /// module's evaluation reads, so the instances of modules the change does not reach can
    /// be kept; without it every module runs on a new engine.
    pub fn evaluate(
        &mut self,
        modules: ModuleSources,
        entry: &str,
        reuse: bool,
    ) -> Result<Evaluated, ScriptError> {
        self.evaluate_again(modules, entry, reuse, &BTreeSet::new())
    }

    /// [`Evaluator::evaluate`], running again on the kept engine also the modules `again`
    /// names, and every module importing one of them, though their sources are unchanged: the
    /// modules whose evaluation read a data file that changed.
    pub fn evaluate_again(
        &mut self,
        modules: ModuleSources,
        entry: &str,
        reuse: bool,
        again: &BTreeSet<String>,
    ) -> Result<Evaluated, ScriptError> {
        self.evaluate_changed(modules, entry, reuse, again, None)
    }

    /// [`Evaluator::evaluate_again`], told the modules whose source changed since the last
    /// evaluation (`changed`, by path, those added and removed included), so it compares no
    /// other module's source; `None` compares every one.
    pub fn evaluate_changed(
        &mut self,
        modules: ModuleSources,
        entry: &str,
        reuse: bool,
        again: &BTreeSet<String>,
        changed: Option<&BTreeSet<String>>,
    ) -> Result<Evaluated, ScriptError> {
        self.evaluate_given(Given::All(modules), entry, reuse, again, changed)
    }

    /// [`Evaluator::evaluate_again`] handed only what changed of the modules the last
    /// evaluation read, each path with its source now or `None` for a module taken out: the
    /// kept engine holds the others as that evaluation read them, so an edit hands the
    /// evaluator the modules it changed alone. `None`, with nothing evaluated, when no engine
    /// is kept: the caller then hands every module ([`Evaluator::evaluate_changed`]).
    pub fn evaluate_edited(
        &mut self,
        changes: ModuleChanges,
        entry: &str,
        reuse: bool,
        again: &BTreeSet<String>,
    ) -> Option<Result<Evaluated, ScriptError>> {
        self.live.as_ref()?;
        let changed: BTreeSet<String> = changes.iter().map(|(path, _)| path.clone()).collect();
        Some(self.evaluate_given(Given::Changes(changes), entry, reuse, again, Some(&changed)))
    }

    /// Whether an engine is kept, holding the modules the last evaluation read
    /// ([`Evaluator::evaluate_edited`]).
    pub fn holds_modules(&self) -> bool {
        self.live.is_some()
    }

    /// Whether the kept engine, evaluating `entry`, holds superseded module instances past
    /// three quarters of their bound: an owner that runs long jobs starts a spare engine
    /// ([`Evaluator::spare_request`]) so no edit starts one itself.
    pub fn wants_spare(&self, entry: &str) -> bool {
        self.live.as_ref().is_some_and(|live| {
            let graph = locked(&live.graph);
            let bound = graph.live().max(SUPERSEDED_FLOOR);
            live.entry == entry && graph.superseded() * SPARE_AT.1 >= bound * SPARE_AT.0
        })
    }

    /// The request to start a spare engine with `modules`, every module of the document as
    /// linked now, whose entry is `entry`; its data reads go to this evaluator's host.
    pub fn spare_request(&self, modules: ModuleSources, entry: &str) -> SpareRequest {
        SpareRequest {
            product: self.product,
            modules,
            entry: entry.to_string(),
            host: Arc::clone(&self.host),
        }
    }

    /// Takes `spare` as the kept engine, the one it replaces let go with every module instance
    /// it set aside. The next evaluation compares every module with the ones the spare
    /// evaluated (it was started from the modules as they were then) and runs again those that
    /// changed since.
    pub fn take_spare(&mut self, spare: Spare) {
        self.reuse.spares += 1;
        self.live = Some(spare.live);
    }

    fn evaluate_given(
        &mut self,
        given: Given,
        entry: &str,
        reuse: bool,
        again: &BTreeSet<String>,
        changed: Option<&BTreeSet<String>>,
    ) -> Result<Evaluated, ScriptError> {
        let live = self.live.take();
        let fits = live.as_ref().is_some_and(|live| {
            reuse && live.entry == entry && {
                let graph = locked(&live.graph);
                graph.superseded() <= graph.live().max(SUPERSEDED_FLOOR)
            }
        });
        // An engine not kept on gives the new one the modules it held, with what changed of
        // them taken in.
        let mut modules = None;
        let mut given = Some(given);
        if !fits {
            match given.take() {
                Some(Given::All(all)) => modules = Some(all),
                Some(changes) => {
                    if let Some(held) = live.as_ref() {
                        let mut graph = locked(&held.graph);
                        graph.take(changes, changed);
                        modules = Some(graph.take_files());
                    }
                }
                None => {}
            }
        }
        if let Some(mut live) = live.filter(|_| fits)
            && let Some(given) = given
        {
            let (read, calls, walked, scanned) = (live.read, live.calls, live.walked, live.scanned);
            let relinked = if again.is_empty() {
                live.relink(given, changed)
            } else {
                locked(&live.graph).take(given, changed);
                Ok(Relinked::Not(0))
            };
            let mut respecified = 0;
            if let Ok(Relinked::Not(n)) = relinked {
                respecified = n;
            }
            if let Ok(Relinked::Done(evaluated, rerun)) = relinked {
                live.ticks_bound += live.ticks.load(Ordering::Relaxed) + 1;
                if live.ticks_bound <= INTERRUPT_BUDGET {
                    self.reuse.elements_read += live.read - read;
                    self.reuse.elements_made += live.calls - calls;
                    self.reuse.elements_walked += live.walked - walked;
                    self.reuse.entries_scanned += live.scanned - scanned;
                    self.reuse.kept += 1;
                    self.reuse.relinked += 1;
                    self.reuse.modules_rerun += rerun as u64;
                    self.live = Some(live);
                    return Ok(*evaluated);
                }
            }
            let (read, calls) = (live.read, live.calls);
            let rerun = locked(&live.graph).update(again) + respecified;
            match live.run() {
                Ok(evaluated) => {
                    self.reuse.elements_read += live.read - read;
                    self.reuse.elements_made += live.calls - calls;
                    live.ticks_bound += live.ticks.load(Ordering::Relaxed) + 1;
                    // A new engine could have been stopped where the kept one was not.
                    if live.ticks_bound <= INTERRUPT_BUDGET {
                        self.reuse.kept += 1;
                        self.reuse.modules_rerun += rerun as u64;
                        self.live = Some(live);
                        return Ok(evaluated);
                    }
                }
                Err(_) => self.reuse.retried += 1,
            }
            modules = Some(locked(&live.graph).take_files());
        }
        self.reuse.full += 1;
        let (live, evaluated) = Live::start(
            self.product,
            modules.unwrap_or_default(),
            entry,
            Arc::clone(&self.host),
        )?;
        self.reuse.elements_read += live.read;
        self.reuse.elements_made += live.calls;
        if reuse {
            self.live = Some(live);
        }
        Ok(evaluated)
    }

    /// Sets the host the evaluations from now on read data files from.
    pub fn set_host(&mut self, host: Option<Arc<dyn Host>>) {
        *locked(&self.host) = host;
    }

    /// What the evaluations so far have run.
    pub fn reuse(&self) -> Reuse {
        self.reuse
    }

    /// The source bytes of the module instances the kept engine holds, live and superseded,
    /// and the bytes it has allocated; zero when no engine is kept.
    pub fn held(&self) -> (usize, i64) {
        self.live.as_ref().map_or((0, 0), |live| {
            let graph = locked(&live.graph);
            (graph.live() + graph.superseded(), live.memory())
        })
    }

    /// The document modules whose imports resolved to the module at `path` when the kept
    /// engine loaded them, read from its record of the loaded modules (not from their
    /// sources); none when no engine is kept.
    pub fn importers(&self, path: &str) -> Option<Vec<String>> {
        self.live
            .as_ref()
            .map(|live| locked(&live.graph).importers_of(path))
    }

    /// The entries the kept engine's record of the loaded modules holds (specifiers, sources
    /// and imports); zero when no engine is kept.
    pub fn entries(&self) -> usize {
        self.live
            .as_ref()
            .map_or(0, |live| locked(&live.graph).entries())
    }

    /// Drops the kept engine: the next evaluation runs every module on a new one.
    pub fn clear(&mut self) {
        self.live = None;
    }
}
