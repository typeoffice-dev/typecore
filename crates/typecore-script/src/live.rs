//! A document evaluated in one engine: every module once, and from then on what an edit reaches.
//!
//! Every evaluation is run in steps and gives its owner the frame back between them, a few
//! modules, a share of the calls made again or a share of the tree a step. Nothing of the engine
//! is held between two steps but the engine, and what is under way is noted in it ([`Doing`]):
//! an evaluation let go between two steps is gone on with by the next.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use rquickjs::{Array, Value};
use typecore_registry::steps::yield_now;

use crate::engine::{Engine, Relinking};
use crate::modules::{Given, Graph, Relinkable};
use crate::positions::Positions;
use crate::reader::{KeptNodes, Reader, marker};
use crate::{Evaluated, HostSlot, ModuleSources, ProductModules, Renewed, ScriptError, locked};

/// The modules one step runs.
const MODULES: usize = 8;

/// The modules one step reads for what they import.
const READ: usize = 16;

/// The modules one step tells the runtime of.
const TOLD: usize = 128;

/// What the evaluations in an engine did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Work {
    /// Elements read from the engine.
    pub(crate) read: u64,
    /// Elements the JSX runtime made, calls among them.
    pub(crate) made: u64,
    /// Entries it looked at to make calls again where they stand.
    pub(crate) walked: u64,
    /// Links between elements it followed to them.
    pub(crate) scanned: u64,
}

/// What an evaluation of an edit ran.
pub(crate) struct Ran {
    pub(crate) evaluated: Evaluated,
    /// The modules run.
    pub(crate) modules: usize,
    /// Whether the changed modules ran alone, those importing them left as they are.
    pub(crate) alone: bool,
}

/// What [`Live::relink`] did: evaluated the document, or left it to a run, having given the
/// modules it counts new specifiers.
enum Relinked {
    Done(Box<Ran>),
    Not(usize),
}

/// What is under way in the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Doing {
    /// Nothing: the document is what the modules loaded export.
    Settled,
    /// Modules were taken that differ from those loaded, and none of them has run.
    Taken,
    /// Modules that are not loaded are to run, and then the document is what the entry exports.
    Running,
    /// The modules named run again, without those importing them.
    Alone(Vec<String>),
    /// The runtime brings the document to what they export now.
    Relinking,
}

/// An engine with the document's modules loaded in it.
pub(crate) struct Live {
    engine: Engine,
    pub(crate) graph: Arc<Mutex<Graph>>,
    pub(crate) entry: String,
    doing: Doing,
    /// A bound on the ticks a new engine would take to evaluate the document as it is now: the
    /// ticks of the evaluation on a new engine and of every one before the last, each with one
    /// more for the asking the engine carries across evaluations. The engine counts the last's.
    ticks_before: u64,
    /// What the readings so far read of the elements the JSX runtime keeps.
    kept: KeptNodes,
    /// The positions the runtime stated so far.
    positions: Positions,
    /// What the last evaluation read, while it reported nothing: a relink reads again only what
    /// changed of it.
    last: Option<Evaluated>,
    work: Work,
}

impl Live {
    /// A new engine for `modules`, whose document is `entry`; none has run ([`Live::first`]).
    pub(crate) fn new(
        product: &'static dyn ProductModules,
        modules: ModuleSources,
        entry: &str,
        host: HostSlot,
    ) -> Result<Live, ScriptError> {
        let graph = Arc::new(Mutex::new(Graph::new(product, modules)));
        Ok(Live {
            engine: Engine::new(Arc::clone(&graph), host)?,
            graph,
            entry: entry.to_string(),
            doing: Doing::Running,
            ticks_before: 0,
            kept: KeptNodes::default(),
            positions: Positions::default(),
            last: None,
            work: Work::default(),
        })
    }

    /// Evaluates the document in the new engine.
    pub(crate) async fn first(&mut self) -> Result<Evaluated, ScriptError> {
        self.run().await
    }

    /// The bound on the ticks a new engine would take to evaluate the document as it is now.
    pub(crate) fn ticks_bound(&self) -> u64 {
        self.ticks_before + self.engine.ticks()
    }

    /// The bytes the engine has allocated.
    pub(crate) fn memory(&self) -> i64 {
        self.engine.memory()
    }

    /// What the evaluations so far did.
    pub(crate) fn work(&self) -> Work {
        self.work
    }

    /// Evaluates the document with the modules `given`: by running those that changed alone, or
    /// with those importing them. The modules `again` names run again, and all that import one,
    /// though their sources are unchanged; `changed` tells the modules whose source changed.
    pub(crate) async fn edit(
        &mut self,
        given: Given,
        again: &BTreeSet<String>,
        changed: Option<&BTreeSet<String>>,
    ) -> Result<Ran, ScriptError> {
        self.ticks_before = self.ticks_bound() + 1;
        self.engine.restart();
        // What an evaluation let go had taken and not run is no change `changed` tells.
        let told = changed.filter(|_| self.doing != Doing::Taken);
        let before = self.go_on().await?;
        locked(&self.graph).take(given, changed);
        let relinked = if again.is_empty() && self.doing == Doing::Settled {
            self.relink(told).await?
        } else {
            Relinked::Not(0)
        };
        Ok(match relinked {
            Relinked::Done(ran) => *ran,
            Relinked::Not(modules) => {
                let modules = before + modules + locked(&self.graph).update(again);
                let unchanged = if modules == 0 && self.doing == Doing::Settled {
                    self.unchanged()
                } else {
                    None
                };
                let evaluated = match unchanged {
                    Some(evaluated) => evaluated,
                    None => self.run().await?,
                };
                Ran {
                    evaluated,
                    modules,
                    alone: false,
                }
            }
        })
    }

    /// Goes on with what an evaluation let go between two of its steps had under way, up to where
    /// the document is settled or left to a run; answers how many modules it gave new specifiers.
    async fn go_on(&mut self) -> Result<usize, ScriptError> {
        match &self.doing {
            Doing::Settled | Doing::Running => Ok(0),
            Doing::Taken => {
                self.doing = Doing::Settled;
                Ok(0)
            }
            Doing::Alone(changed) => {
                let importers = locked(&self.graph).rerun_importers(changed);
                self.doing = Doing::Running;
                Ok(importers)
            }
            Doing::Relinking => {
                // What this relink changes was read by nobody, so the next reading is a whole one.
                self.last = None;
                Ok(self.brought().await?.unwrap_or(0))
            }
        }
    }

    /// The document as the last evaluation read it, where that reported nothing: what an
    /// evaluation that runs no module reads.
    fn unchanged(&mut self) -> Option<Evaluated> {
        let last = self.last.as_mut()?;
        last.renewed = Renewed::within(&last.renewed, Vec::new());
        Some(last.clone())
    }

    /// Runs every module the document reaches that is not loaded, and reads the document the
    /// entry module exports.
    async fn run(&mut self) -> Result<Evaluated, ScriptError> {
        self.doing = Doing::Running;
        self.last = None;
        let entry = locked(&self.graph).entry(&self.entry);
        let Some(entry) = entry else {
            // The engine says what is missing.
            self.engine.step(|asked| asked.import(&self.entry))?;
            return Err(ScriptError::Module(format!(
                "{} is not in the document",
                self.entry
            )));
        };
        self.engine.step(|asked| asked.call::<_, ()>("start", ()))?;
        self.run_modules(std::slice::from_ref(&entry)).await?;
        let specifier = {
            let mut graph = locked(&self.graph);
            graph.let_go_unimported(&entry);
            graph.specifier(&entry)
        };
        yield_now().await;
        self.document(&specifier)?;
        self.doing = Doing::Settled;
        yield_now().await;
        self.read(false).await
    }

    /// Runs those of `starts`, and of the modules they import, that are not loaded.
    async fn run_modules(&mut self, starts: &[String]) -> Result<(), ScriptError> {
        let mut to_run = locked(&self.graph).to_run(starts);
        while locked(&self.graph).read_imports(&mut to_run, READ) {
            yield_now().await;
        }
        for (i, modules) in to_run.ordered().chunks(MODULES).enumerate() {
            if i > 0 {
                yield_now().await;
            }
            let Live {
                engine,
                graph,
                positions,
                ..
            } = self;
            engine.step(|asked| {
                for path in modules {
                    let (specifier, source) = {
                        let mut graph = locked(graph);
                        let specifier = graph.specifier(path);
                        let source = graph.load(&specifier);
                        (specifier, source)
                    };
                    match source {
                        Some(source) => asked.run(&specifier, &source)?,
                        None => asked.import(&specifier)?,
                    }
                }
                positions.take(asked)
            })?;
        }
        Ok(())
    }

    /// Has the runtime take what the entry module loaded as `specifier` exports as the document.
    fn document(&mut self, specifier: &str) -> Result<(), ScriptError> {
        let Live {
            engine,
            graph,
            positions,
            kept,
            entry,
            ..
        } = self;
        let product = locked(graph).product();
        engine.step(|asked| {
            let document: Value = asked.call("document", (specifier,))?;
            let Some(object) = document.as_object() else {
                return Err(ScriptError::Export(format!(
                    "{entry} exports {} by default, not a document",
                    document.type_name()
                )));
            };
            match marker(object)?.as_deref() {
                Some("element") => Ok(()),
                Some("error") => {
                    positions.take(asked)?;
                    let reader = Reader::new(product, positions, kept, None);
                    Err(ScriptError::Runtime(reader.document_error(&document)?))
                }
                _ => Err(ScriptError::Export(
                    "an object that is not an element".into(),
                )),
            }
        })
    }

    /// Runs only the modules whose source changed (`hint` told which), where the modules importing
    /// them use what they export only in elements ([`Graph::relinkable`]), and has the runtime
    /// bring the document to what they export now, in place of running the importers. Where it
    /// cannot, the modules a run has to run again have new specifiers, for [`Live::run`].
    async fn relink(&mut self, hint: Option<&BTreeSet<String>>) -> Result<Relinked, ScriptError> {
        let (relinkable, entry) = {
            let mut graph = locked(&self.graph);
            let entry = graph.entry(&self.entry);
            let relinkable = entry.as_ref().and_then(|e| graph.relinkable(e, hint));
            (relinkable, entry)
        };
        let (Some(Relinkable { changed, held }), Some(entry)) = (relinkable, entry) else {
            return Ok(Relinked::Not(0));
        };
        self.doing = Doing::Taken;
        let was: Vec<String> = {
            let mut graph = locked(&self.graph);
            changed.iter().map(|path| graph.specifier(path)).collect()
        };
        self.engine.step(|asked| asked.call::<_, ()>("start", ()))?;
        let known: Vec<&String> = was.iter().chain(held.iter().flatten()).collect();
        for specifiers in known.chunks(TOLD) {
            yield_now().await;
            self.engine
                .step(|asked| specifiers.iter().try_for_each(|s| asked.know(s)))?;
        }
        yield_now().await;
        let now = locked(&self.graph).respecify(&changed);
        self.doing = Doing::Alone(changed.clone());
        yield_now().await;
        self.run_modules(&changed).await?;
        let ran: Vec<_> = changed.iter().zip(&was).zip(&now).zip(&held).collect();
        for modules in ran.chunks(TOLD) {
            yield_now().await;
            self.engine.step(|asked| {
                modules.iter().try_for_each(|(((name, was), now), held)| {
                    asked.know(now)?;
                    asked.call("ranAgain", (*name, *was, *now, (*held).clone()))
                })
            })?;
        }
        yield_now().await;
        let taken: bool = self.engine.step(|asked| asked.call("relink", ()))?;
        if !taken {
            return Ok(Relinked::Not(changed.len() + self.go_on().await?));
        }
        self.doing = Doing::Relinking;
        yield_now().await;
        if let Some(again) = self.brought().await? {
            return Ok(Relinked::Not(changed.len() + again));
        }
        locked(&self.graph).let_go_unimported(&entry);
        Ok(Relinked::Done(Box::new(Ran {
            evaluated: self.read(true).await?,
            modules: changed.len(),
            alone: true,
        })))
    }

    /// Has the runtime end the relink under way. Where that leaves modules to run, gives them and
    /// those importing them new specifiers, for [`Live::run`], and answers how many they are.
    async fn brought(&mut self) -> Result<Option<usize>, ScriptError> {
        loop {
            match self.engine.step(|asked| asked.relink())? {
                Relinking::More => yield_now().await,
                Relinking::Done => {
                    self.doing = Doing::Settled;
                    return Ok(None);
                }
                Relinking::Unfinished => {
                    let modules = self.engine.step(|asked| asked.unfinished())?;
                    let again = locked(&self.graph).rerun(&modules);
                    self.doing = Doing::Running;
                    return Ok(Some(again));
                }
            }
        }
    }

    /// Reads the document: what the relink just done changed of it (`changed`), where the reading
    /// before reported nothing, or the whole of it.
    async fn read(&mut self, changed: bool) -> Result<Evaluated, ScriptError> {
        let Live {
            engine,
            graph,
            positions,
            kept,
            last,
            work,
            ..
        } = self;
        let product = locked(graph).product();
        let before = last.take();
        let alone = engine.step(|asked| {
            let alone: bool = asked.call("reading", (changed && before.is_some(),))?;
            positions.take(asked)?;
            for mark in asked.call::<_, Vec<f64>>("replaced", ())? {
                kept.remove(&(mark as u64));
            }
            Ok(alone)
        })?;
        let before = before.filter(|_| alone);
        let mut reader = Reader::new(product, positions, kept, before.as_ref().map(|b| &b.root));
        let mut from = 0;
        loop {
            let next = engine.step(|asked| {
                let parts: Array = asked.call("parts", ())?;
                reader.some(&parts, from)
            })?;
            let Some(next) = next else {
                break;
            };
            from = next;
            yield_now().await;
        }
        let tree = reader.tree()?;
        engine.step(|asked| {
            asked.call::<_, ()>("read", ())?;
            let (made, walked, scanned) = asked.work()?;
            *work = Work {
                read: work.read + tree.read,
                made,
                walked,
                scanned,
            };
            Ok(())
        })?;
        let evaluated = Evaluated {
            root: tree.root,
            diagnostics: tree.diagnostics,
            renewed: match before {
                Some(before) => Renewed::within(&before.renewed, tree.places),
                None => Renewed::whole(),
            },
        };
        // A relink reads again only what it changed, so an error the tree holds would go unsaid.
        *last = evaluated.diagnostics.is_empty().then(|| evaluated.clone());
        Ok(evaluated)
    }
}
