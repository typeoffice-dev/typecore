//! The requests answered from the last build placed in the files as they are now
//! (`docs/design/agent-authoring.md`, language server, features): definition, rename,
//! references, and document and workspace symbols, with the helpers that place a build's positions.

use typecore_author::{Literal, StructureIndex, Value, position};
use typecore_lang::number;
use typecore_registry::{Node, Prop, Source};

use crate::answer::Place;
use crate::place::current;
use crate::snapshot::{Snapshot, children};
use crate::{Documents, LspProduct, unshift};

/// Where the element starting at byte `start` of `path` now started in the build: its
/// source position (line and column from 1) there.
pub fn built_start<P: LspProduct>(
    docs: &Documents<P>,
    snapshot: &Snapshot<P>,
    path: &str,
    start: usize,
) -> Option<(u32, u32)> {
    let built = unshift(&docs.edits_since(path, snapshot.generation), start)?;
    let text = snapshot.text(path)?;
    Some(position(text, built))
}

/// The element's tag name of a node's source, now: where definitions and symbols point.
pub fn tag_place<P: LspProduct>(
    docs: &mut Documents<P>,
    snapshot: &Snapshot<P>,
    source: &Source,
) -> Option<Place> {
    let range = current(docs, snapshot, source)?;
    let index = docs.index(&source.file)?;
    let tag = index
        .element_starting_at(range.start)
        .map_or(range.clone(), |i| {
            index.elements[i].ranges.name_range.clone()
        });
    Some(Place {
        path: source.file.clone(),
        range: tag,
    })
}

/// Every node of the tree `pred` holds for, in tree order.
pub fn nodes<'t>(root: &'t Node, pred: &dyn Fn(&Node) -> bool) -> Vec<&'t Node> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if pred(n) {
            out.push(n);
        }
        let mut kids: Vec<&Node> = children(n).collect();
        kids.reverse();
        stack.extend(kids);
    }
    out
}

pub fn prop_str<'n>(node: &'n Node, name: &str) -> Option<&'n str> {
    match node.props.get(name)? {
        Prop::String(s) => Some(s),
        _ => None,
    }
}

pub fn prop_number(node: &Node, name: &str) -> Option<f64> {
    match node.props.get(name)? {
        Prop::Number(n) => Some(*n),
        Prop::Object(o) => match o.get("idx")? {
            Prop::Number(n) => Some(*n),
            _ => None,
        },
        _ => None,
    }
}

/// The literal of an attribute value holding `offset`, its element, its attribute and the
/// object key it stands under.
pub struct ValueAt {
    pub element: usize,
    pub attribute: String,
    pub key: Option<String>,
    pub literal: Literal,
}

pub fn value_at(index: &StructureIndex, offset: usize) -> Option<ValueAt> {
    fn find(v: &Value, offset: usize, key: Option<String>) -> Option<(Literal, Option<String>)> {
        match v {
            Value::Literal(l) if l.range.start <= offset && offset <= l.range.end => {
                Some((l.value.clone(), key))
            }
            Value::Object { entries, .. } => entries
                .iter()
                .find_map(|(k, v)| find(v, offset, Some(k.clone()))),
            Value::Array { items, .. } => items.iter().find_map(|v| find(v, offset, key.clone())),
            _ => None,
        }
    }
    index.elements.iter().enumerate().find_map(|(i, e)| {
        e.ranges.attributes.iter().find_map(|a| {
            let (literal, key) = find(a.value.as_ref()?, offset, None)?;
            Some(ValueAt {
                element: i,
                attribute: a.name.clone(),
                key,
                literal,
            })
        })
    })
}

pub fn literal_text(l: &Literal) -> Option<String> {
    match l {
        Literal::String(s) => Some(s.clone()),
        Literal::Number(n) => Some(number(*n)),
        _ => None,
    }
}

/// The first node the element of `index` at `element` made.
pub fn node_of<'s, P: LspProduct>(
    docs: &Documents<P>,
    snapshot: &'s Snapshot<P>,
    index: &StructureIndex,
    path: &str,
    element: usize,
) -> Option<&'s Node> {
    let (line, column) = built_start(
        docs,
        snapshot,
        path,
        index.elements[element].ranges.range.start,
    )?;
    snapshot.nodes_at(path, line, column).into_iter().next()
}
