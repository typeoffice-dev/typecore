//! The engine that runs a document's modules, and what the host asks the JSX runtime in it.
//!
//! The JSX runtime is the module `jsx-dev-runtime` of the product's components package. It is
//! loaded before any module of the document and answers the host through one object
//! ([`RUNTIME_GLOBAL`]): the host tells it of each instance of a module that ran by the specifier
//! it was loaded under, so nothing of the engine is held here between two steps of an evaluation.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use rquickjs::context::intrinsic;
use rquickjs::function::IntoArgs;
use rquickjs::{CatchResultExt, Context, Ctx, FromJs, Function, Module, Object, Runtime};

use crate::loader::Modules;
use crate::modules::Graph;
use crate::{HostSlot, INTERRUPT_BUDGET, MEMORY_LIMIT, ScriptError, locked, thrown};

/// The global the components' data module calls the host by.
const HOST_GLOBAL: &str = "__tcHost";
/// The global the JSX runtime answers the host by.
const RUNTIME_GLOBAL: &str = "__tcRuntime";
/// The JSX runtime among the modules of the product's components package.
const RUNTIME_MODULE: &str = "jsx-dev-runtime";

/// The memory in use past which the engine looks through all it holds for what only refers to
/// itself. Whatever nothing refers to is freed at once, by its count, so nearly nothing is left
/// for the search, which reads everything a document holds in one go: it is put off until the
/// memory is wanted.
const COLLECT_AT: usize = MEMORY_LIMIT / 4 * 3;

/// What a step of a relink left to do ([`Asked::relink`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Relinking {
    /// More to do.
    More,
    /// The document is what the modules that ran again export now.
    Done,
    /// It is, but for what some modules made, which are to run again ([`Asked::unfinished`]).
    Unfinished,
}

/// An engine with the product's modules at hand and the JSX runtime loaded.
pub(crate) struct Engine {
    // Dropped before the runtime that owns it.
    context: Context,
    runtime: Runtime,
    /// The times the engine has asked whether to stop, in the evaluation running now.
    ticks: Arc<AtomicU64>,
}

impl Engine {
    /// A new engine that finds the document's modules in `graph`, its data reads answered by
    /// `host`.
    pub(crate) fn new(graph: Arc<Mutex<Graph>>, host: HostSlot) -> Result<Engine, ScriptError> {
        let failed = |e: rquickjs::Error| ScriptError::Engine(e.to_string());
        let runtime = Runtime::new().map_err(failed)?;
        runtime.set_memory_limit(MEMORY_LIMIT);
        runtime.set_gc_threshold(COLLECT_AT);
        // The engine's stack check misjudges the WebAssembly stack; running time is bounded
        // by the interrupt budget there as everywhere.
        #[cfg(target_arch = "wasm32")]
        runtime.set_max_stack_size(0);
        let ticks = Arc::new(AtomicU64::new(0));
        let t = ticks.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || {
            t.fetch_add(1, Ordering::Relaxed) > INTERRUPT_BUDGET
        })));
        let product = locked(&graph).product();
        let loader = Modules(graph);
        runtime.set_loader(loader.clone(), loader);
        // Everything a document needs except Date, so no module can read the clock. The JSX
        // runtime takes the weak references away for itself.
        let context = Context::custom::<(
            intrinsic::Eval,
            intrinsic::RegExpCompiler,
            intrinsic::RegExp,
            intrinsic::Json,
            intrinsic::Proxy,
            intrinsic::MapSet,
            intrinsic::TypedArrays,
            intrinsic::Promise,
            intrinsic::WeakRef,
        )>(&runtime)
        .map_err(failed)?;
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
            .map_err(failed)?;
            ctx.globals().set(HOST_GLOBAL, ask).map_err(failed)?;
            import(&ctx, &format!("{}/{RUNTIME_MODULE}", product.components().package))?;
            Ok(())
        })?;
        Ok(Engine {
            context,
            runtime,
            ticks,
        })
    }

    /// The times the engine has asked whether to stop since [`Engine::restart`].
    pub(crate) fn ticks(&self) -> u64 {
        self.ticks.load(Ordering::Relaxed)
    }

    /// Counts the ticks of the evaluation starting now.
    pub(crate) fn restart(&self) {
        self.ticks.store(0, Ordering::Relaxed);
    }

    /// The bytes the engine has allocated.
    pub(crate) fn memory(&self) -> i64 {
        self.runtime.memory_usage().memory_used_size
    }

    /// Runs one step of an evaluation in the engine.
    pub(crate) fn step<T>(
        &self,
        step: impl for<'js> FnOnce(&Asked<'js>) -> Result<T, ScriptError>,
    ) -> Result<T, ScriptError> {
        self.context.with(|ctx| {
            let runtime = ctx
                .globals()
                .get(RUNTIME_GLOBAL)
                .catch(&ctx)
                .map_err(|e| thrown(&ctx, e))?;
            step(&Asked { ctx, runtime })
        })
    }
}

/// The JSX runtime, asked within one step.
pub(crate) struct Asked<'js> {
    ctx: Ctx<'js>,
    runtime: Object<'js>,
}

impl<'js> Asked<'js> {
    /// Calls the runtime's `name`.
    pub(crate) fn call<A: IntoArgs<'js>, R: FromJs<'js>>(
        &self,
        name: &str,
        args: A,
    ) -> Result<R, ScriptError> {
        self.runtime
            .get::<_, Function>(name)
            .and_then(|f| f.call(args))
            .catch(&self.ctx)
            .map_err(|e| thrown(&self.ctx, e))
    }

    /// Runs the module of the document `specifier` names, whose source is `source`, no import
    /// having loaded it, and tells the runtime of the instance.
    pub(crate) fn run(&self, specifier: &str, source: &str) -> Result<(), ScriptError> {
        let ran = Module::declare(self.ctx.clone(), specifier, source)
            .and_then(Module::eval)
            .and_then(|(module, done)| done.finish::<()>().and_then(|()| module.namespace()));
        let exports = ran.catch(&self.ctx).map_err(|e| thrown(&self.ctx, e))?;
        self.call("ran", (specifier, exports))
    }

    /// Runs the module `specifier` names as an import of it does.
    pub(crate) fn import(&self, specifier: &str) -> Result<(), ScriptError> {
        import(&self.ctx, specifier).map(|_| ())
    }

    /// Tells the runtime of the loaded instance `specifier` names where another module ran it: one
    /// of a cycle's.
    pub(crate) fn know(&self, specifier: &str) -> Result<(), ScriptError> {
        if self.call("knows", (specifier,))? {
            return Ok(());
        }
        let exports = import(&self.ctx, specifier)?;
        self.call("ran", (specifier, exports))
    }

    /// Goes on with the relink under way.
    pub(crate) fn relink(&self) -> Result<Relinking, ScriptError> {
        let step: u8 = self.call("step", ())?;
        Ok(match step {
            0 => Relinking::More,
            1 => Relinking::Done,
            _ => Relinking::Unfinished,
        })
    }

    /// The work of the runtime so far: elements made, entries looked at to make calls again, and
    /// links followed to them.
    pub(crate) fn work(&self) -> Result<(u64, u64, u64), ScriptError> {
        let work: Vec<u64> = self.call("work", ())?;
        match work[..] {
            [made, walked, scanned] => Ok((made, walked, scanned)),
            _ => Err(ScriptError::Engine(
                "the JSX runtime does not say its work".into(),
            )),
        }
    }

    /// The modules to run again after a relink that is not finished by itself.
    pub(crate) fn unfinished(&self) -> Result<Vec<String>, ScriptError> {
        // The document's own function runs again with any module.
        let names: Vec<Option<String>> = self.call("unfinished", ())?;
        Ok(names.into_iter().flatten().collect())
    }
}

/// The exports of the module `specifier` names, run where it has not.
fn import<'js>(ctx: &Ctx<'js>, specifier: &str) -> Result<Object<'js>, ScriptError> {
    Module::import(ctx, specifier)
        .and_then(|promise| promise.finish())
        .catch(ctx)
        .map_err(|e| thrown(ctx, e))
}
