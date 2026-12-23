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

mod evaluator;
mod modules;
mod product;
mod renewed;

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use evaluator::Live;
pub use evaluator::{Evaluator, Reuse, SUPERSEDED_FLOOR, Spare, SpareRequest};
pub use product::ProductModules;
pub use renewed::Renewed;

use rquickjs::{CatchResultExt, CaughtError, Ctx, Function, Object, Value};
use typecore_registry::diagnostic::nearest;
use typecore_registry::{
    Child, Code, Diagnostic, ElementPath, ElementRef, Node, PathStep, Prop, Shared, Source,
    StepName,
};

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

/// The global the components' data module calls the host by.
const HOST_GLOBAL: &str = "__tcHost";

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

fn thrown(ctx: &Ctx<'_>, e: CaughtError<'_>) -> ScriptError {
    let _ = ctx;
    match e {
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

/// What the last reading of a kept engine's document read from each element the JSX runtime kept
/// between evaluations, by the identity the runtime gave it (`$$tcMemo`), with the paths
/// assigned: an element the runtime hands again is the same object, so it reads the same.
/// Bound: the kept elements of the last reading, those inside an element it took left out.
pub(crate) type KeptNodes = HashMap<u64, Shared>;

/// Reads the tree the document evaluated to, collecting the error elements in it.
struct Reader {
    /// The product whose component names an unknown component is offered the nearest of.
    product: &'static dyn ProductModules,
    /// What the reading before read of the elements the runtime kept.
    kept: KeptNodes,
    /// The kept elements this reading took standing where they stood, as they are.
    kept_now: KeptNodes,
    /// The other kept elements this reading read or took, by where they stand: the index of
    /// each node on the way among its parent's children.
    found: Vec<(u64, Vec<usize>)>,
    /// Where the element being read stands, as `found` names it.
    chain: Vec<usize>,
    /// Elements read, those taken from `kept` left out.
    read: u64,
    diagnostics: Vec<Diagnostic>,
    /// The path of the element whose props are being read.
    path: Vec<PathStep>,
}

impl Reader {
    /// A reading of a tree with what the reading before read of the elements the runtime kept.
    fn new(product: &'static dyn ProductModules, kept: KeptNodes) -> Self {
        Reader {
            product,
            kept,
            kept_now: KeptNodes::default(),
            found: Vec::new(),
            chain: Vec::new(),
            read: 0,
            diagnostics: Vec::new(),
            path: Vec::new(),
        }
    }
}

/// How many components an unknown one is offered as nearest names.
const NEAREST: usize = 3;

/// What an object the runtime made is: an element, an error element, or neither.
fn marker(object: &Object<'_>) -> Result<Option<String>, ScriptError> {
    let value: Value = object
        .get("$$tc")
        .map_err(|e| ScriptError::Export(e.to_string()))?;
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    value
        .as_string()
        .map(|s| {
            s.to_string()
                .map_err(|e| ScriptError::Export(e.to_string()))
        })
        .transpose()
        .map(|m| m.or(Some(String::new())))
}

/// A runtime source object, `{ fileName, lineNumber, columnNumber, endLineNumber,
/// endColumnNumber }`; an end it does not state is its start.
fn source(value: Option<Object<'_>>) -> Result<Option<Source>, ScriptError> {
    let err = |e: rquickjs::Error| ScriptError::Export(e.to_string());
    let Some(s) = value else {
        return Ok(None);
    };
    let line: u32 = s.get("lineNumber").map_err(err)?;
    let column: u32 = s.get("columnNumber").map_err(err)?;
    let end_line: Option<u32> = s.get("endLineNumber").map_err(err)?;
    let end_column: Option<u32> = s.get("endColumnNumber").map_err(err)?;
    let (end_line, end_column) = match (end_line, end_column) {
        (Some(l), Some(c)) => (l, c),
        _ => (line, column),
    };
    Ok(Some(Source {
        file: s.get("fileName").map_err(err)?,
        line,
        column,
        end_line,
        end_column,
    }))
}

impl Reader {
    /// The diagnostic an error element `{ $$tc: "error", code, message, source }` stands for.
    /// One that names the component written (an unknown type) gives the element, with its
    /// path where it stands at `index` among its parent's elements, and the component names
    /// nearest it.
    fn error(&mut self, object: &Object<'_>, index: Option<usize>) -> Result<(), ScriptError> {
        let err = |e: rquickjs::Error| ScriptError::Export(e.to_string());
        let code: String = object.get("code").map_err(err)?;
        let message: String = object.get("message").map_err(err)?;
        let code = code
            .parse::<Code>()
            .map_err(|e| ScriptError::Export(e.to_string()))?;
        let at = source(object.get("source").map_err(err)?)?;
        let mut diagnostic = Diagnostic::new(code, message).at(at);
        let component: Option<String> = object.get("component").map_err(err)?;
        if let Some(component) = component {
            let key = self.key(object.get("key").map_err(err)?)?;
            let path = match index {
                Some(index) => {
                    let mut steps = self.path.clone();
                    steps.push(PathStep::new(component.clone(), key.clone(), index));
                    ElementPath(steps)
                }
                None => ElementPath::default(),
            };
            let names = self.product.component_names();
            diagnostic.expected = nearest(&component, names.iter().map(String::as_str), NEAREST);
            diagnostic.element = Some(ElementRef {
                component,
                key,
                path,
            });
        }
        self.diagnostics.push(diagnostic);
        Ok(())
    }

    /// An element's key: a string, or a number as its text.
    fn key(&mut self, value: Option<Value<'_>>) -> Result<Option<String>, ScriptError> {
        Ok(match value {
            Some(k) if k.is_string() || k.is_number() => {
                Some(match self.prop(&k, &|| "key".to_string())? {
                    Prop::String(s) => s,
                    Prop::Number(n) => format!("{n}"),
                    _ => String::new(),
                })
            }
            _ => None,
        })
    }

    /// A prop value, `at` naming where it stands for an error. `null` stays: a library
    /// component's residue deletes with it, and the registry takes out what is left.
    /// `undefined` is absent and never reaches the tree.
    fn prop<'js>(
        &mut self,
        value: &Value<'js>,
        at: &dyn Fn() -> String,
    ) -> Result<Prop, ScriptError> {
        if value.is_undefined() || value.is_null() {
            return Ok(Prop::Null);
        }
        if let Some(b) = value.as_bool() {
            return Ok(Prop::Bool(b));
        }
        if let Some(n) = value.as_number() {
            return Ok(Prop::Number(n));
        }
        if let Some(s) = value.as_string() {
            return s
                .to_string()
                .map(Prop::String)
                .map_err(|e| ScriptError::Export(format!("{}: {e}", at())));
        }
        if let Some(array) = value.as_array() {
            return array
                .iter::<Value>()
                .enumerate()
                .map(|(i, v)| {
                    v.map_err(|e| ScriptError::Export(e.to_string()))
                        .and_then(|v| self.prop(&v, &|| format!("{}[{i}]", at())))
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Prop::List);
        }
        if let Some(object) = value.as_object() {
            match marker(object)?.as_deref() {
                Some("error") => {
                    self.error(object, None)?;
                    return Ok(Prop::Null);
                }
                Some(_) => {
                    return Err(ScriptError::Export(format!(
                        "{}: an element is not a prop value",
                        at()
                    )));
                }
                None => {}
            }
            if value.is_function() {
                return Err(ScriptError::Export(format!(
                    "{}: a function is not a prop value",
                    at()
                )));
            }
            let mut out = BTreeMap::new();
            for entry in object.props::<String, Value>() {
                let (k, v) = entry.map_err(|e| ScriptError::Export(e.to_string()))?;
                if !v.is_undefined() {
                    let p = self.prop(&v, &|| format!("{}.{k}", at()))?;
                    out.insert(k, p);
                }
            }
            return Ok(Prop::Object(out));
        }
        Err(ScriptError::Export(format!(
            "{}: {} is not a prop value",
            at(),
            value.type_name()
        )))
    }

    /// Reads the children `value` holds into `out`, `count` the elements among `out` so far.
    fn children<'js>(
        &mut self,
        value: &Value<'js>,
        out: &mut Vec<Child>,
        count: &mut usize,
    ) -> Result<(), ScriptError> {
        if value.is_undefined() || value.is_null() || value.as_bool().is_some() {
            return Ok(());
        }
        if let Some(s) = value.as_string() {
            out.push(Child::Text(
                s.to_string()
                    .map_err(|e| ScriptError::Export(e.to_string()))?,
            ));
            return Ok(());
        }
        if let Some(n) = value.as_number() {
            out.push(Child::Text(if n.fract() == 0.0 {
                format!("{}", n as i64)
            } else {
                format!("{n}")
            }));
            return Ok(());
        }
        if let Some(array) = value.as_array() {
            for v in array.iter::<Value>() {
                self.children(
                    &v.map_err(|e| ScriptError::Export(e.to_string()))?,
                    out,
                    count,
                )?;
            }
            return Ok(());
        }
        if let Some(object) = value.as_object() {
            if marker(object)?.as_deref() == Some("error") {
                return self.error(object, Some(*count));
            }
            self.chain.push(out.len());
            let node = self.node(object, *count);
            self.chain.pop();
            out.push(Child::Node(node?));
            *count += 1;
            return Ok(());
        }
        Err(ScriptError::Export(format!(
            "{} is not a child",
            value.type_name()
        )))
    }

    /// The element `object`, standing at `index` among its parent's elements.
    fn node(&mut self, object: &Object<'_>, index: usize) -> Result<Shared, ScriptError> {
        let err = |e: rquickjs::Error| ScriptError::Export(e.to_string());
        // An element the runtime kept is the one read before; only the runtime marks one.
        let memo: Option<f64> = object.get("$$tcMemo").map_err(err)?;
        let memo = memo.map(|m| m as u64);
        if let Some(id) = memo
            && let Some(node) = self.kept.get(&id)
        {
            let node = node.clone();
            // Standing where it stood, it keeps its paths and is kept as it is; elsewhere it
            // is kept once its paths are assigned.
            if stands_at(&node, &self.path, index) {
                self.kept_now.insert(id, node.clone());
            } else {
                self.found.push((id, self.chain.clone()));
            }
            return Ok(node);
        }
        if marker(object)?.as_deref() != Some("element") {
            return Err(ScriptError::Export(
                "an object that is not an element".into(),
            ));
        }
        let component: String = object.get("type").map_err(err)?;
        let key = self.key(object.get("key").map_err(err)?)?;
        self.read += 1;
        let diagnostics = self.diagnostics.len();
        let mut source = source(object.get("source").map_err(err)?)?;
        let calls: Option<Vec<Object>> = object.get("calls").map_err(err)?;
        let mut call_stack = Vec::new();
        for call in calls.unwrap_or_default() {
            call_stack.extend(self::source(Some(call))?);
        }
        let items: Option<Vec<Vec<usize>>> = object.get("items").map_err(err)?;
        let mut map_items = items.unwrap_or_default();
        // An element a function component built without a position stands where the
        // innermost call was written, among the callbacks around that call.
        if source.is_none() && !call_stack.is_empty() {
            source = Some(call_stack.remove(0));
            if !map_items.is_empty() {
                map_items.remove(0);
            }
        }
        while map_items.last().is_some_and(Vec::is_empty) {
            map_items.pop();
        }
        let props_object: Object = object.get("props").map_err(err)?;
        let mut props = BTreeMap::new();
        let mut kids = Vec::new();
        let mut count = 0;
        self.path
            .push(PathStep::new(component.clone(), key.clone(), index));
        for entry in props_object.props::<String, Value>() {
            let (k, v) = entry.map_err(err)?;
            if k == "children" {
                self.children(&v, &mut kids, &mut count)?;
            } else if !v.is_undefined() {
                let p = self.prop(&v, &|| format!("<{component}> {k}"))?;
                props.insert(k, p);
            }
        }
        self.path.pop();
        // An element with an error in it is read again, so the error is reported again.
        if let Some(id) = memo
            && self.diagnostics.len() == diagnostics
        {
            self.found.push((id, self.chain.clone()));
        }
        Ok(Node {
            component,
            key,
            props,
            children: kids.into(),
            source,
            call_stack,
            path: ElementPath::default(),
            map_items,
        }
        .into())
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
    Live::start(product, modules, entry, Arc::new(Mutex::new(host))).map(|(_, evaluated)| evaluated)
}

/// Reads the document the entry module's namespace holds: its default export, an element or a
/// function returning one, as the tree it evaluated to.
fn read_document<'js>(
    product: &'static dyn ProductModules,
    ctx: &Ctx<'js>,
    namespace: Object<'js>,
    entry: &str,
    kept: &mut KeptNodes,
    read: &mut u64,
) -> Result<Evaluated, ScriptError> {
    let mut value: Value = namespace
        .get("default")
        .catch(ctx)
        .map_err(|e| thrown(ctx, e))?;
    if let Some(f) = value.as_function() {
        let f: Function = f.clone();
        value = f.call(()).catch(ctx).map_err(|e| thrown(ctx, e))?;
    }
    read_tree(product, value, entry, kept, read)
}

/// Reads the document `value`, the element the entry module's default export gave.
fn read_tree(
    product: &'static dyn ProductModules,
    value: Value<'_>,
    entry: &str,
    kept: &mut KeptNodes,
    read: &mut u64,
) -> Result<Evaluated, ScriptError> {
    let Some(o) = value.as_object() else {
        return Err(ScriptError::Export(format!(
            "{entry} exports {} by default, not a document",
            value.type_name()
        )));
    };
    let mut reader = Reader::new(product, std::mem::take(kept));
    if marker(o)?.as_deref() == Some("error") {
        reader.error(o, Some(0))?;
        return Err(ScriptError::Runtime(reader.diagnostics));
    }
    let mut root = reader.node(o, 0)?.into_inner();
    root.assign_paths_reusing();
    *read += reader.read;
    let mut now = std::mem::take(&mut reader.kept_now);
    for (id, chain) in &reader.found {
        let node = match chain.split_first() {
            None => Some(Shared::from(root.clone())),
            Some(_) => node_at(&root, chain).cloned(),
        };
        if let Some(node) = node {
            now.insert(*id, node);
        }
    }
    *kept = now;
    Ok(Evaluated {
        root,
        diagnostics: reader.diagnostics,
        renewed: Renewed::whole(),
    })
}

impl Reader {
    /// The node `object` stands for, a copy the JSX runtime made of the element `previous` was
    /// read from with some of its children made anew (`$$tcChanges`, each child by its place
    /// among the children read, in order): `previous` with those children read, the others
    /// shared, and the places of the children read.
    fn patched(
        &mut self,
        object: &Object<'_>,
        previous: &Node,
    ) -> Result<(Node, Vec<usize>), ScriptError> {
        let err = |e: rquickjs::Error| ScriptError::Export(e.to_string());
        let changes: Vec<rquickjs::Array> = object.get("$$tcChanges").map_err(err)?;
        let mut node = previous.clone();
        let mut places = Vec::with_capacity(changes.len());
        for change in changes {
            let at: usize = change.get(0).map_err(err)?;
            let child: Object = change.get(1).map_err(err)?;
            let Some(Child::Node(old)) = node.children.get(at).cloned() else {
                return Err(ScriptError::Export("a changed child is no element".into()));
            };
            let index = node.children[..at]
                .iter()
                .filter(|c| matches!(c, Child::Node(_)))
                .count();
            self.chain.push(at);
            let changes: Option<Value> = child.get("$$tcChanges").map_err(err)?;
            let new = if changes.is_some_and(|c| !c.is_undefined()) {
                Shared::from(self.patched(&child, &old)?.0)
            } else {
                self.path = node.path.0.clone();
                let mut fresh = self.node(&child, index)?;
                let step = PathStep::new(fresh.component.clone(), fresh.key.clone(), index);
                fresh.assign_paths_at(node.path.child(step));
                fresh
            };
            self.chain.pop();
            node.children[at] = Child::Node(new);
            places.push(at);
        }
        let memo: Option<f64> = object.get("$$tcMemo").map_err(err)?;
        if let Some(id) = memo {
            self.kept_now.insert(id as u64, Shared::from(node.clone()));
        }
        Ok((node, places))
    }
}

/// Reads the document `tree`, a copy the JSX runtime made of the tree `previous` was read from
/// with some of its elements made anew, sharing every other node with `previous`
/// ([`Reader::patched`]).
fn read_patched(
    product: &'static dyn ProductModules,
    tree: &Object<'_>,
    previous: &Evaluated,
    kept: &mut KeptNodes,
    read: &mut u64,
) -> Result<Evaluated, ScriptError> {
    let err = |e: rquickjs::Error| ScriptError::Export(e.to_string());
    let replaced: Vec<f64> = tree.get("$$tcReplaced").map_err(err)?;
    let mut reader = Reader::new(product, std::mem::take(kept));
    let (root, places) = reader.patched(tree, &previous.root)?;
    *read += reader.read;
    let mut now = std::mem::take(&mut reader.kept);
    for id in replaced {
        now.remove(&(id as u64));
    }
    now.extend(reader.kept_now.drain());
    for (id, chain) in &reader.found {
        if let Some(node) = node_at(&root, chain) {
            now.insert(*id, node.clone());
        }
    }
    *kept = now;
    Ok(Evaluated {
        root,
        diagnostics: reader.diagnostics,
        renewed: Renewed::within(&previous.renewed, places),
    })
}

/// The node `chain` leads to from `root`, by the index of each node on the way among its
/// parent's children.
fn node_at<'n>(root: &'n Node, chain: &[usize]) -> Option<&'n Shared> {
    let (last, before) = chain.split_last()?;
    let mut node = root;
    for i in before {
        node = match node.children.get(*i)? {
            Child::Node(n) => n,
            Child::Text(_) => return None,
        };
    }
    match node.children.get(*last)? {
        Child::Node(n) => Some(n),
        Child::Text(_) => None,
    }
}

/// Whether `node` stands at the path the element at `index` among the elements of the
/// element at `parent` takes.
fn stands_at(node: &Node, parent: &[PathStep], index: usize) -> bool {
    let Some((last, before)) = node.path.0.split_last() else {
        return false;
    };
    before == parent
        && last.component == node.component
        && match (&last.name, &node.key) {
            (StepName::Key(k), Some(key)) => k == key,
            (StepName::Index(i), None) => *i == index,
            _ => false,
        }
}
