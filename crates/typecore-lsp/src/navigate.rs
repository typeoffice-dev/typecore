//! The requests answered from the last build placed in the files as they are now
//! (`docs/design/agent-authoring.md`, language server, features): definition, rename,
//! references, and document and workspace symbols, with the helpers that place a build's positions.

use std::path::PathBuf;

use lsp_types::Location;
use lsp_types::{Position, Uri};
use typecore_author::{Literal, StructureIndex, Value, position};
use typecore_registry::{Node, Prop, Source};

use super::LspProduct;
use super::convert::current;
use super::worker::{Snapshot, children};
use super::{Deck, Server};
use crate::{LineIndex, unshift};
use typecore_lang::number;

mod references;

pub(crate) use references::references;

/// A document position resolved to its document: the document root, the document path, the text as it
/// is now and the byte offset.
pub struct At {
    pub root: PathBuf,
    pub path: String,
    pub text: String,
    pub lines: LineIndex,
    pub offset: usize,
}

pub fn at<P: LspProduct>(server: &mut Server<'_, P>, uri: &Uri, pos: Position) -> Option<At> {
    let (root, path) = server.locate(uri)?;
    let deck = server.decks.get(&root)?;
    let text = deck.text(&path)?.into_owned();
    let lines = LineIndex::new(&text);
    let offset = lines.offset(&text, pos);
    Some(At {
        root,
        path,
        text,
        lines,
        offset,
    })
}

/// Where the element starting at byte `start` of `path` now started in the build: its
/// source position (line and column from 1) there.
pub fn built_start<P: LspProduct>(
    deck: &Deck<P>,
    snapshot: &Snapshot<P>,
    path: &str,
    start: usize,
) -> Option<(u32, u32)> {
    let built = unshift(&deck.edits_since(path, snapshot.generation), start)?;
    let text = snapshot.text(path)?;
    Some(position(text, built))
}

/// The element's tag range of a node's source, now: where definitions and symbols point.
pub fn tag_location<P: LspProduct>(
    deck: &mut Deck<P>,
    snapshot: &Snapshot<P>,
    source: &Source,
) -> Option<Location> {
    let range = current(deck, snapshot, source)?;
    let index = deck.index(&source.file)?;
    let text = deck.text(&source.file)?;
    let lines = LineIndex::new(&text);
    let tag = index
        .element_starting_at(range.start)
        .map_or(range.clone(), |i| {
            index.elements[i].ranges.name_range.clone()
        });
    Some(Location::new(
        deck.uri(&source.file)?,
        lines.range(&text, tag),
    ))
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
    deck: &Deck<P>,
    snapshot: &'s Snapshot<P>,
    index: &StructureIndex,
    path: &str,
    element: usize,
) -> Option<&'s Node> {
    let (line, column) = built_start(
        deck,
        snapshot,
        path,
        index.elements[element].ranges.range.start,
    )?;
    snapshot.nodes_at(path, line, column).into_iter().next()
}
