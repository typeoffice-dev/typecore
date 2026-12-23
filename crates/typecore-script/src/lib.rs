//! The JavaScript host that evaluates a document: QuickJS (rquickjs) on every platform, the
//! WebAssembly build of the same engine in the browser.
//!
//! The host runs ES modules `typecore-author` has already transformed, keyed by their path in
//! the document, and the modules the product compiles in ([`ProductModules`]): its components
//! and library packages, and its design modules as transformed.
//! The context has no `Date`, and `Math.random` throws, so a document cannot read the clock or
//! draw random numbers; memory and running time are bounded. The default export of the
//! entry module, an element or a function returning one, becomes the [`Node`] tree the
//! registry builds the document from.

mod engine;
mod evaluator;
mod live;
mod loader;
mod modules;
mod order;
mod parts;
mod positions;
mod product;
mod reader;
mod renewed;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rquickjs::{CaughtError, Ctx};
use typecore_registry::steps::block_on;
use typecore_registry::{Diagnostic, Node};

pub use evaluator::{Evaluator, Reuse, SUPERSEDED_FLOOR, Spare, SpareRequest};
use live::Live;
pub use product::ProductModules;
pub use renewed::Renewed;

/// What an evaluation asks of the build beyond its modules: the reads of the document's data
/// files (the `data` module of the product's components package). A request and its answer are JSON texts: the answer
/// is `{ "value": … }`, or `{ "error": "…" }`, which the document's call throws.
pub trait Host: Send + Sync {
    fn call(&self, request: &str) -> String;
}

/// Where an engine finds the host of the evaluation it runs now; empty, a data read throws.
pub type HostSlot = Arc<Mutex<Option<Arc<dyn Host>>>>;

/// The value a `Mutex` of the script holds. The engine and its records are used by one thread
/// at a time, so a lock is never contended; one left poisoned by a panic holds a value as good
/// as any other.
pub(crate) fn locked<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The memory a document may use.
pub const MEMORY_LIMIT: usize = 256 * 1024 * 1024;
/// How many times the engine may ask whether to stop before it is stopped: a bound on
/// running time counted in work, not in seconds. The engine asks about every ten
/// thousand operations; on the machine this was sized on, the budget is about two
/// seconds of work, and a document of 288 pages evaluates in 72 ms.
pub const INTERRUPT_BUDGET: u64 = 100_000;

/// A document's evaluated tree and the error elements the JSX runtime put in place of what it
/// could not take, as diagnostics.
///
/// Two evaluations are equal when their trees and diagnostics are, however each was read.
#[derive(Debug, Clone)]
pub struct Evaluated {
    pub root: Node,
    pub diagnostics: Vec<Diagnostic>,
    /// The root's children this evaluation put anew in the tree of the evaluation before.
    /// Whoever changes `root` sets it to [`Renewed::whole`].
    pub renewed: Renewed,
}

impl PartialEq for Evaluated {
    fn eq(&self, other: &Self) -> bool {
        self.root == other.root && self.diagnostics == other.diagnostics
    }
}

/// Why a document could not be evaluated.
#[derive(Debug, Clone, PartialEq)]
pub enum ScriptError {
    /// A module could not be found.
    Module(String),
    /// The document threw, or the engine stopped it: the message and the stack.
    Thrown {
        message: String,
        stack: Option<String>,
    },
    /// The entry module's default export is not a document.
    Export(String),
    /// The engine could not start.
    Engine(String),
    /// The document itself is an error element: there is no tree to build.
    Runtime(Vec<Diagnostic>),
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScriptError::Module(m) => write!(f, "module: {m}"),
            ScriptError::Thrown {
                message,
                stack: Some(stack),
            } => write!(f, "{message}\n{stack}"),
            ScriptError::Thrown {
                message,
                stack: None,
            } => write!(f, "{message}"),
            ScriptError::Export(m) => write!(f, "default export: {m}"),
            ScriptError::Engine(m) => write!(f, "engine: {m}"),
            ScriptError::Runtime(diagnostics) => {
                for (i, d) in diagnostics.iter().enumerate() {
                    if i > 0 {
                        writeln!(f)?;
                    }
                    write!(f, "{d}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ScriptError {}

/// The error `caught` stands for.
pub(crate) fn thrown(_ctx: &Ctx<'_>, caught: CaughtError<'_>) -> ScriptError {
    match caught {
        CaughtError::Exception(ex) => {
            let message = ex.message().unwrap_or_default();
            // The engine raises a module the resolver could not find as an exception.
            if message.starts_with("Error resolving module") {
                return ScriptError::Module(message);
            }
            ScriptError::Thrown {
                message,
                stack: ex.stack().filter(|s| !s.is_empty()),
            }
        }
        CaughtError::Value(v) => ScriptError::Thrown {
            message: format!("{v:?}"),
            stack: None,
        },
        CaughtError::Error(e) => match e {
            rquickjs::Error::Resolving { name, .. } | rquickjs::Error::Loading { name, .. } => {
                ScriptError::Module(format!("{name} is not in the document"))
            }
            other => ScriptError::Thrown {
                message: other.to_string(),
                stack: None,
            },
        },
    }
}

/// A document's transformed ES modules by path, each source shared with the builds that hold it.
pub type ModuleSources = BTreeMap<String, Arc<str>>;

/// What changed of a document's transformed ES modules since an evaluation read them: each
/// path with its source now, or `None` for a module taken out of the document.
pub type ModuleChanges = Vec<(String, Option<Arc<str>>)>;

/// Evaluates a document: `modules` are the document's transformed ES modules by path, `entry` the
/// one whose default export is the document. Every module runs in a new engine; an
/// [`Evaluator`] runs again only the modules an edit reaches and answers the same.
pub fn evaluate(
    product: &'static dyn ProductModules,
    modules: ModuleSources,
    entry: &str,
) -> Result<Evaluated, ScriptError> {
    evaluate_with_host(product, modules, entry, None)
}

/// [`evaluate`], the document's data reads answered by `host`.
pub fn evaluate_with_host(
    product: &'static dyn ProductModules,
    modules: ModuleSources,
    entry: &str,
    host: Option<Arc<dyn Host>>,
) -> Result<Evaluated, ScriptError> {
    let mut live = Live::new(product, modules, entry, Arc::new(Mutex::new(host)))?;
    block_on(live.first())
}
