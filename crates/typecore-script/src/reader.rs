//! Reading the elements a document evaluated to out of the engine, as nodes with their paths
//! assigned. The walk through the tree is `parts.rs`'s.

use std::collections::{BTreeMap, HashMap};

use rquickjs::{Object, Value};
use typecore_registry::diagnostic::nearest;
use typecore_registry::{
    Child, Code, Diagnostic, ElementPath, ElementRef, FastBuild, Node, PathStep, Prop, Shared,
    StepName,
};

use crate::parts::Inside;
use crate::positions::Positions;
use crate::{ProductModules, ScriptError};

/// What the readings so far read of the document's elements, by the mark the JSX runtime gives
/// each (`$$tcMemo`), its paths assigned: an element of a mark read before is the one read then,
/// so it reads the same. The runtime tells the marks of the elements it changed or let go, which
/// are taken out; an element with an error in it is not kept, so the error is reported again.
/// Bound: the elements the runtime keeps.
pub(crate) type KeptNodes = HashMap<u64, Shared, FastBuild>;

/// How many components an unknown one is offered as nearest names.
const NEAREST: usize = 3;

pub(crate) fn failed(e: rquickjs::Error) -> ScriptError {
    ScriptError::Export(e.to_string())
}

/// What an object the runtime made is: an element, an error element, or neither.
pub(crate) fn marker(object: &Object<'_>) -> Result<Option<String>, ScriptError> {
    let value: Value = object.get("$$tc").map_err(failed)?;
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    value
        .as_string()
        .map(|s| s.to_string().map_err(failed))
        .transpose()
        .map(|m| m.or(Some(String::new())))
}

/// The mark the runtime gave the element `object`; it gives one to every element it makes, and
/// to nothing else.
pub(crate) fn mark(object: &Object<'_>) -> Result<Option<u64>, ScriptError> {
    let mark: Option<f64> = object.get("$$tcMemo").map_err(failed)?;
    Ok(mark.map(|m| m as u64))
}

/// One reading of a document's tree, collecting the error elements in it (`parts.rs`).
pub(crate) struct Reader<'l> {
    /// The product whose component names an unknown component is offered the nearest of.
    product: &'static dyn ProductModules,
    positions: &'l Positions,
    kept: &'l mut KeptNodes,
    /// The tree the reading before read, for a reading of what changed of it.
    pub(crate) before: Option<&'l Node>,
    /// Elements read, those kept from a reading before left out.
    pub(crate) read: u64,
    pub(crate) diagnostics: Vec<Diagnostic>,
    /// The path of the element whose children are being read.
    pub(crate) path: Vec<PathStep>,
    pub(crate) inside: Vec<Inside>,
    pub(crate) root: Option<Shared>,
    /// The places among the root's children read anew.
    pub(crate) places: Vec<usize>,
}

impl<'l> Reader<'l> {
    /// A reading of the whole tree, or of what changed of `before`.
    pub(crate) fn new(
        product: &'static dyn ProductModules,
        positions: &'l Positions,
        kept: &'l mut KeptNodes,
        before: Option<&'l Node>,
    ) -> Self {
        Reader {
            product,
            positions,
            kept,
            before,
            read: 0,
            diagnostics: Vec::new(),
            path: Vec::new(),
            inside: Vec::new(),
            root: None,
            places: Vec::new(),
        }
    }

    /// The diagnostics of the error element `value`, which stands for the document.
    pub(crate) fn document_error(
        mut self,
        value: &Value<'_>,
    ) -> Result<Vec<Diagnostic>, ScriptError> {
        if let Some(object) = value.as_object() {
            self.error(object, Some(0))?;
        }
        Ok(self.diagnostics)
    }

    /// The path of the element `component` with `key` at `index` among the elements of the one
    /// being read.
    fn path_to(&self, component: &str, key: &Option<String>, index: usize) -> ElementPath {
        let mut steps = Vec::with_capacity(self.path.len() + 1);
        steps.extend_from_slice(&self.path);
        steps.push(PathStep::new(component, key.clone(), index));
        ElementPath(steps)
    }

    /// The node read before of the element marked `mark`, as it stands at `index` among the
    /// elements of the one being read.
    pub(crate) fn taken(&mut self, mark: u64, index: usize) -> Option<Shared> {
        let node = self.kept.get(&mark)?;
        if stands_at(node, &self.path, index) {
            return Some(node.clone());
        }
        let mut node = node.clone();
        let path = self.path_to(&node.component, &node.key, index);
        node.assign_paths_at(path);
        self.kept.insert(mark, node.clone());
        Some(node)
    }

    /// Keeps `node`, read of the element marked `mark`, unless there are errors in it.
    pub(crate) fn keep(&mut self, mark: Option<u64>, node: Node, diagnostics: usize) -> Shared {
        let node = Shared::from(node);
        if let Some(mark) = mark
            && self.diagnostics.len() == diagnostics
        {
            self.kept.insert(mark, node.clone());
        }
        node
    }

    /// The element `object` marked `mark`, standing at `index` among its parent's elements.
    pub(crate) fn node(
        &mut self,
        object: &Object<'_>,
        mark: Option<u64>,
        index: usize,
    ) -> Result<Shared, ScriptError> {
        if let Some(node) = mark.and_then(|m| self.taken(m, index)) {
            return Ok(node);
        }
        let diagnostics = self.diagnostics.len();
        let (mut node, children) = self.element(object, mark, index)?;
        let mut kids = Vec::new();
        let mut count = 0;
        self.path.extend(node.path.0.last().cloned());
        self.children(&children, &mut kids, &mut count)?;
        self.path.pop();
        node.children = kids.into();
        Ok(self.keep(mark, node, diagnostics))
    }

    /// The element `object` marked `mark` at `index` among its parent's elements, with its children
    /// to read.
    pub(crate) fn element<'js>(
        &mut self,
        object: &Object<'js>,
        mark: Option<u64>,
        index: usize,
    ) -> Result<(Node, Value<'js>), ScriptError> {
        if mark.is_none() && marker(object)?.as_deref() != Some("element") {
            return Err(ScriptError::Export(
                "an object that is not an element".into(),
            ));
        }
        self.read += 1;
        let component: String = object.get("type").map_err(failed)?;
        let key = self.key(object.get("key").map_err(failed)?)?;
        let mut source = self
            .positions
            .source(object.get("source").map_err(failed)?)?;
        let calls: Option<Vec<u32>> = object.get("calls").map_err(failed)?;
        let mut call_stack = calls
            .unwrap_or_default()
            .into_iter()
            .map(|call| self.positions.at(call))
            .collect::<Result<Vec<_>, _>>()?;
        let items: Option<Vec<Vec<usize>>> = object.get("items").map_err(failed)?;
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
        let given: Object = object.get("props").map_err(failed)?;
        let mut children = Value::new_undefined(object.ctx().clone());
        let mut props = BTreeMap::new();
        for entry in given.props::<String, Value>() {
            let (name, value) = entry.map_err(failed)?;
            if name == "children" {
                children = value;
            } else if !value.is_undefined() {
                let prop = self.prop(&value, &|| format!("<{component}> {name}"))?;
                props.insert(name, prop);
            }
        }
        let path = self.path_to(&component, &key, index);
        let node = Node {
            component,
            key,
            props,
            children: Vec::new().into(),
            source,
            call_stack,
            path,
            map_items,
        };
        Ok((node, children))
    }

    /// The diagnostic an error element `{ $$tc: "error", code, message, source }` stands for.
    /// One that names the component written (an unknown type) gives the element, with its
    /// path where it stands at `index` among its parent's elements, and the component names
    /// nearest it.
    fn error(&mut self, object: &Object<'_>, index: Option<usize>) -> Result<(), ScriptError> {
        let code: String = object.get("code").map_err(failed)?;
        let message: String = object.get("message").map_err(failed)?;
        let code = code
            .parse::<Code>()
            .map_err(|e| ScriptError::Export(e.to_string()))?;
        let at = self
            .positions
            .source(object.get("source").map_err(failed)?)?;
        let mut diagnostic = Diagnostic::new(code, message).at(at);
        let component: Option<String> = object.get("component").map_err(failed)?;
        if let Some(component) = component {
            let key = self.key(object.get("key").map_err(failed)?)?;
            let path = match index {
                Some(index) => self.path_to(&component, &key, index),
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
                    v.map_err(failed)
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
                let (k, v) = entry.map_err(failed)?;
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
    pub(crate) fn children<'js>(
        &mut self,
        value: &Value<'js>,
        out: &mut Vec<Child>,
        count: &mut usize,
    ) -> Result<(), ScriptError> {
        if value.is_undefined() || value.is_null() || value.as_bool().is_some() {
            return Ok(());
        }
        if let Some(s) = value.as_string() {
            out.push(Child::Text(s.to_string().map_err(failed)?));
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
                self.children(&v.map_err(failed)?, out, count)?;
            }
            return Ok(());
        }
        if let Some(object) = value.as_object() {
            let mark = mark(object)?;
            if mark.is_none() && marker(object)?.as_deref() == Some("error") {
                return self.error(object, Some(*count));
            }
            out.push(Child::Node(self.node(object, mark, *count)?));
            *count += 1;
            return Ok(());
        }
        Err(ScriptError::Export(format!(
            "{} is not a child",
            value.type_name()
        )))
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
