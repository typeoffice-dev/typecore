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
use std::sync::Arc;

use typecore_registry::steps::block_on;

use crate::live::{Live, Work};
use crate::modules::Given;
use crate::{
    Evaluated, Host, HostSlot, INTERRUPT_BUDGET, ModuleChanges, ModuleSources, ProductModules,
    ScriptError, locked,
};

/// The source bytes of superseded module instances a kept engine may hold whatever the document's
/// size, so a small document is not started anew every few edits.
pub const SUPERSEDED_FLOOR: usize = 1 << 20;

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
    /// Elements the JSX runtime looked at to make the calls of the modules run again where they
    /// stand in the tree it kept, by the evaluations that relinked it: those a call made again
    /// changed and those that hold one of them.
    pub elements_walked: u64,
    /// Links between elements the JSX runtime followed from those calls to what holds them, by
    /// the evaluations that relinked the tree. A list of children is not looked through.
    pub entries_scanned: u64,
    /// Spare engines taken in place of the kept one ([`Evaluator::take_spare`]).
    pub spares: u64,
}

impl Reuse {
    /// Counts what an engine did between two of its evaluations' ends.
    fn count(&mut self, before: Work, after: Work) {
        self.elements_read += after.read - before.read;
        self.elements_made += after.made - before.made;
        self.elements_walked += after.walked - before.walked;
        self.entries_scanned += after.scanned - before.scanned;
    }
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
        let mut live = Live::new(self.product, self.modules, &self.entry, self.host)?;
        block_on(live.first())?;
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
/// An evaluation is run in steps ([`typecore_registry::steps`]), so its owner has the frame back
/// between them; what one let go before it ended did is not done again by the next.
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
        block_on(self.evaluate_changed_stepping(modules, entry, reuse, again, None))
    }

    /// [`Evaluator::evaluate_again`] in steps, told the modules whose source changed since the last
    /// evaluation (`changed`, by path, those added and removed included), so it compares no
    /// other module's source; `None` compares every one.
    pub async fn evaluate_changed_stepping(
        &mut self,
        modules: ModuleSources,
        entry: &str,
        reuse: bool,
        again: &BTreeSet<String>,
        changed: Option<&BTreeSet<String>>,
    ) -> Result<Evaluated, ScriptError> {
        self.evaluate_given(Given::All(modules), entry, reuse, again, changed)
            .await
    }

    /// [`Evaluator::evaluate_again`] in steps, handed only what changed of the modules the last
    /// evaluation read, each path with its source now or `None` for a module taken out: the
    /// kept engine holds the others as that evaluation read them, so an edit hands the
    /// evaluator the modules it changed alone. `None`, with nothing evaluated, when no engine
    /// is kept: the caller then hands every module ([`Evaluator::evaluate_changed_stepping`]).
    pub async fn evaluate_edited_stepping(
        &mut self,
        changes: ModuleChanges,
        entry: &str,
        reuse: bool,
        again: &BTreeSet<String>,
    ) -> Option<Result<Evaluated, ScriptError>> {
        self.live.as_ref()?;
        let changed: BTreeSet<String> = changes.iter().map(|(path, _)| path.clone()).collect();
        let given = Given::Changes(changes);
        Some(
            self.evaluate_given(given, entry, reuse, again, Some(&changed))
                .await,
        )
    }

    /// Whether an engine is kept, holding the modules the last evaluation read
    /// ([`Evaluator::evaluate_edited_stepping`]).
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

    async fn evaluate_given(
        &mut self,
        given: Given,
        entry: &str,
        reuse: bool,
        again: &BTreeSet<String>,
        changed: Option<&BTreeSet<String>>,
    ) -> Result<Evaluated, ScriptError> {
        let modules = match &mut self.live {
            None => given.alone(),
            Some(live) => {
                let fits = reuse && live.entry == entry && {
                    let graph = locked(&live.graph);
                    graph.superseded() <= graph.live().max(SUPERSEDED_FLOOR)
                };
                if fits {
                    let before = live.work();
                    let ran = live.edit(given, again, changed).await;
                    self.reuse.count(before, live.work());
                    match ran {
                        // A new engine could have been stopped where the kept one was not.
                        Ok(ran) if live.ticks_bound() <= INTERRUPT_BUDGET => {
                            self.reuse.kept += 1;
                            self.reuse.relinked += u64::from(ran.alone);
                            self.reuse.modules_rerun += ran.modules as u64;
                            return Ok(ran.evaluated);
                        }
                        Ok(_) => {}
                        // The new engine gives the error, or evaluates what this one could not.
                        Err(_) => self.reuse.retried += 1,
                    }
                } else {
                    locked(&live.graph).take(given, changed);
                }
                let modules = locked(&live.graph).take_files();
                // The new engine starts once this one is let go of.
                self.live = None;
                modules
            }
        };
        self.reuse.full += 1;
        let mut live = Live::new(self.product, modules, entry, Arc::clone(&self.host))?;
        if !reuse {
            let evaluated = live.first().await;
            self.reuse.count(Work::default(), live.work());
            return evaluated;
        }
        // Kept from its first step on, so an evaluation let go is gone on with.
        let live = self.live.insert(live);
        let evaluated = live.first().await;
        self.reuse.count(Work::default(), live.work());
        if evaluated.is_err() {
            self.live = None;
        }
        evaluated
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
