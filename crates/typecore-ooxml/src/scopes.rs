//! The elements a reader has open: how deep they stand, the types they are read as and the
//! namespaces they declare.
//!
//! What reads, writes, copies, compares, draws or drops a tree goes one call deeper for each
//! element inside another, so what a part may nest is bounded here, where every part's elements
//! are opened, and nothing that walks what was read counts again.

use std::sync::Arc;

use super::{ReadError, ReadFailure, refused};

/// The most elements a part may hold one inside another, those kept as written included:
/// the depth past which XmlLite refuses a document unless it is told otherwise.
pub const MAX_DEPTH: usize = 256;

/// The most elements of one type a part may hold one inside another: groups of shapes, time
/// nodes, arguments of an equation.
pub const MAX_NESTED: usize = 64;

/// The most namespace declarations in scope at once, as many as quick-xml's own namespace
/// reader takes.
pub const MAX_DECLARATIONS: usize = 128;

/// A namespace prefix, empty for the default namespace, and the name it is bound to.
pub(super) type Declaration = (Arc<str>, Arc<str>);

/// The elements a reader has open, innermost last.
#[derive(Default)]
pub(super) struct Scopes {
    /// The declarations in scope, in the order made: one hides those before it that bind
    /// its prefix.
    declarations: Vec<Declaration>,
    /// For each open element, how many declarations were in scope outside it.
    open: Vec<usize>,
    /// The complex types of the open elements read as one.
    types: Vec<&'static str>,
}

impl Scopes {
    /// Opens an element that makes the declarations `own`.
    pub(super) fn open(&mut self, own: Vec<Declaration>) -> Result<(), ReadError> {
        self.holds(1)?;
        self.open.push(self.declarations.len());
        self.declarations.extend(own);
        if self.declarations.len() > MAX_DECLARATIONS {
            return Err(refused(
                ReadFailure::TooLarge,
                format!("more than {MAX_DECLARATIONS} namespace declarations in scope"),
            ));
        }
        Ok(())
    }

    /// Whether `more` elements may stand one inside another in the innermost open one.
    pub(super) fn holds(&self, more: usize) -> Result<(), ReadError> {
        match self.open.len() + more > MAX_DEPTH {
            true => Err(refused(
                ReadFailure::TooDeep,
                format!("elements more than {MAX_DEPTH} deep inside one another"),
            )),
            false => Ok(()),
        }
    }

    /// Closes the innermost open element.
    pub(super) fn close(&mut self) {
        if let Some(outside) = self.open.pop() {
            self.declarations.truncate(outside);
        }
    }

    /// The declarations the innermost open element makes.
    pub(super) fn own(&self) -> &[Declaration] {
        self.open
            .last()
            .and_then(|&outside| self.declarations.get(outside..))
            .unwrap_or_default()
    }

    /// The name `prefix` is bound to by a declaration in scope.
    pub(super) fn bound(&self, prefix: &str) -> Option<&Arc<str>> {
        self.declarations
            .iter()
            .rev()
            .find(|(p, _)| **p == *prefix)
            .map(|(_, uri)| uri)
    }

    /// Enters an element read as the complex type `ct`.
    pub(super) fn enter(&mut self, ct: &'static str) -> Result<(), ReadError> {
        self.types.push(ct);
        let deep = self.types.len() > MAX_NESTED
            && self.types.iter().filter(|open| **open == ct).count() > MAX_NESTED;
        match deep {
            true => Err(refused(
                ReadFailure::TooDeep,
                format!("more than {MAX_NESTED} {ct} inside one another"),
            )),
            false => Ok(()),
        }
    }

    /// Leaves the element entered last.
    pub(super) fn leave(&mut self) {
        self.types.pop();
    }
}
