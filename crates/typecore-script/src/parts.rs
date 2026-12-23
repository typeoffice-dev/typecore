//! The walk through a document's tree as it is read, a part at a time.
//!
//! The JSX runtime lays out what there is to read as a list, three entries a part: what the part
//! is, the element or value it reads, and a number (`jsx-reading.js` of the product's components
//! package). A long list of elements has a part for each, so the reading gives its owner the
//! frame back between them.

use rquickjs::{Array, Value};
use typecore_registry::{Child, Diagnostic, Node, Shared};

use crate::ScriptError;
use crate::reader::{Reader, failed, mark};

/// A value among the children of the element entered last.
const VALUE: u8 = 0;
/// Enters an element, whose children follow until it is left; the number is the place in the list
/// after that, for a reading that holds the element as it is.
const ENTER: u8 = 1;
/// Leaves what was entered last.
const LEAVE: u8 = 2;
/// Enters the node read before that stands at the number among the children of the one entered
/// last, or the root: the parts up to its leaving name the children of it that changed.
const WITHIN: u8 = 3;
/// An element that stands at the number among the children of the node entered last in place of
/// the one read before.
const AT: u8 = 4;

/// The elements and the parts one step reads, whichever it comes to first.
const ELEMENTS: u64 = 256;
const PARTS: usize = 2048;

/// The error of a list of parts that does not say what it is to.
fn unlaid() -> ScriptError {
    ScriptError::Engine("the JSX runtime laid out no tree to read".into())
}

/// An element entered and not left.
pub(crate) struct Inside {
    /// The element, without its children so far where it is read whole.
    node: Node,
    children: Vec<Child>,
    mark: Option<u64>,
    /// Its place among the children of the node around it, for one read before.
    at: Option<usize>,
    /// The elements among its first children, and how many children those are.
    elements: usize,
    counted: usize,
    /// The diagnostics before it.
    diagnostics: usize,
}

/// What a reading read.
pub(crate) struct Tree {
    pub(crate) root: Node,
    pub(crate) diagnostics: Vec<Diagnostic>,
    /// The places among the root's children read anew, for a reading of what changed.
    pub(crate) places: Vec<usize>,
    /// The elements read, those kept from a reading before left out.
    pub(crate) read: u64,
}

impl Reader<'_> {
    /// Reads one step's share of `parts`, from the place `from` on, and answers the place the
    /// next goes on from, `None` once all are read.
    pub(crate) fn some(
        &mut self,
        parts: &Array<'_>,
        from: usize,
    ) -> Result<Option<usize>, ScriptError> {
        let share = self.read + ELEMENTS;
        let end = parts.len();
        let mut at = from;
        for _ in 0..PARTS {
            if at >= end {
                return Ok(None);
            }
            if self.read >= share {
                break;
            }
            let what: u8 = parts.get(at).map_err(failed)?;
            let value: Value = parts.get(at + 1).map_err(failed)?;
            let number: usize = parts.get(at + 2).map_err(failed)?;
            at = self.part(what, &value, number)?.unwrap_or(at + 3);
        }
        Ok(Some(at))
    }

    /// What the parts read made.
    pub(crate) fn tree(self) -> Result<Tree, ScriptError> {
        let root = self.root.ok_or_else(unlaid)?;
        Ok(Tree {
            root: (*root).clone(),
            diagnostics: self.diagnostics,
            places: self.places,
            read: self.read,
        })
    }

    /// Reads one part; answers where the next stands, where that is not after it.
    fn part(
        &mut self,
        what: u8,
        value: &Value<'_>,
        number: usize,
    ) -> Result<Option<usize>, ScriptError> {
        let element = || {
            value
                .as_object()
                .ok_or_else(|| ScriptError::Export("a changed child is no element".into()))
        };
        match what {
            VALUE => {
                let mut top = self.inside.pop().ok_or_else(unlaid)?;
                self.children(value, &mut top.children, &mut top.elements)?;
                self.inside.push(top);
            }
            ENTER => {
                let object = element()?;
                let index = self.inside.last().map_or(0, |top| top.elements);
                let mark = mark(object)?;
                if let Some(node) = mark.and_then(|m| self.taken(m, index)) {
                    self.put(node, None)?;
                    return Ok(Some(number));
                }
                let diagnostics = self.diagnostics.len();
                let (node, _) = self.element(object, mark, index)?;
                self.enter(node, mark, None, diagnostics);
            }
            LEAVE => {
                let Inside {
                    mut node,
                    children,
                    mark,
                    at,
                    diagnostics,
                    ..
                } = self.inside.pop().ok_or_else(unlaid)?;
                self.path.pop();
                if at.is_none() {
                    node.children = children.into();
                }
                let node = self.keep(mark, node, diagnostics);
                self.put(node, at)?;
            }
            WITHIN => {
                let node = match self.inside.last() {
                    None => self.before.ok_or_else(unlaid)?.clone(),
                    Some(top) => match top.node.children.get(number) {
                        Some(Child::Node(node)) => (**node).clone(),
                        _ => return Err(unlaid()),
                    },
                };
                let mark = mark(element()?)?;
                self.enter(node, mark, Some(number), self.diagnostics.len());
            }
            AT => {
                let index = self.index(number)?;
                let object = element()?;
                let node = self.node(object, mark(object)?, index)?;
                self.put(node, Some(number))?;
            }
            _ => return Err(unlaid()),
        }
        Ok(None)
    }

    fn enter(&mut self, node: Node, mark: Option<u64>, at: Option<usize>, diagnostics: usize) {
        self.path.extend(node.path.0.last().cloned());
        self.inside.push(Inside {
            node,
            children: Vec::new(),
            mark,
            at,
            elements: 0,
            counted: 0,
            diagnostics,
        });
    }

    /// Gives the element entered last the child `node`: the next, or the one at `at` in place of
    /// the node read before.
    fn put(&mut self, node: Shared, at: Option<usize>) -> Result<(), ScriptError> {
        let outermost = self.inside.len() == 1;
        match (self.inside.last_mut(), at) {
            (None, _) => self.root = Some(node),
            (Some(top), None) => {
                top.children.push(Child::Node(node));
                top.elements += 1;
            }
            (Some(top), Some(at)) => {
                let children = &mut top.node.children;
                if !matches!(children.get(at), Some(Child::Node(_))) {
                    return Err(unlaid());
                }
                children[at] = Child::Node(node);
                if outermost {
                    self.places.push(at);
                }
            }
        }
        Ok(())
    }

    /// The index among its elements of the child at `at` of the node entered last. The places are
    /// asked for in order.
    fn index(&mut self, at: usize) -> Result<usize, ScriptError> {
        let top = self.inside.last_mut().ok_or_else(unlaid)?;
        if at < top.counted {
            (top.counted, top.elements) = (0, 0);
        }
        let between = top.node.children.get(top.counted..at).ok_or_else(unlaid)?;
        top.elements += between
            .iter()
            .filter(|c| matches!(c, Child::Node(_)))
            .count();
        top.counted = at;
        Ok(top.elements)
    }
}
