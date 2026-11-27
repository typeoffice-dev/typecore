//! A module's structure index held with the text it was made from and read by position: the
//! element that starts at a source position, the element it is written as a child of, and
//! the children an element writes, each found without walking the module. An owner that
//! keeps one per module until the module is written (the build does) makes a command that
//! reads one element of a long module cost that element's work, not the module's.

use std::iter::once;
use std::ops::Range;
use std::sync::Arc;

use typecore_registry::{Diagnostic, Source};

use super::{StructureIndex, index};
use crate::find::{ChildPart, ElementRanges, Literal, column_offset};
use crate::library::Product;
use crate::provenance::clean_text;

/// One module's text, its structure index, where its lines start and what each of its
/// elements writes as children.
#[derive(Debug, Clone, PartialEq)]
pub struct IndexedModule {
    /// The module's document path.
    pub file: String,
    pub text: Arc<str>,
    pub index: StructureIndex,
    /// The product the module is read against.
    pub product: Product,
    /// The byte each line starts at, the first line's 0 first.
    lines: Vec<usize>,
    /// For each element of `index`, the children the JSX runtime receives, in source order.
    pub(super) written: Vec<Vec<Range<usize>>>,
}

impl IndexedModule {
    /// The module at document path `file` holding `text`, indexed with one parse. A text that
    /// does not parse answers its `syntax` diagnostics.
    ///
    /// # Errors
    ///
    /// The `syntax` diagnostics of a text that does not parse.
    pub fn new(file: &str, text: Arc<str>, product: Product) -> Result<Self, Vec<Diagnostic>> {
        let index = index(file, &text, product)?;
        let written = index
            .elements
            .iter()
            .map(|e| written_of(&e.ranges))
            .collect();
        Ok(IndexedModule::from_parts(
            file, text, index, written, product,
        ))
    }

    /// The module at `file` holding `text`, from its index and the children each element
    /// writes.
    pub(super) fn from_parts(
        file: &str,
        text: Arc<str>,
        index: StructureIndex,
        written: Vec<Vec<Range<usize>>>,
        product: Product,
    ) -> Self {
        let lines = once(0)
            .chain(text.match_indices('\n').map(|(at, _)| at + 1))
            .collect();
        IndexedModule {
            file: file.to_string(),
            text,
            index,
            product,
            lines,
            written,
        }
    }

    /// Takes `text` as the module's text, its lines read again.
    pub(super) fn set_text(&mut self, text: Arc<str>) {
        self.lines = once(0)
            .chain(text.match_indices('\n').map(|(at, _)| at + 1))
            .collect();
        self.text = text;
    }

    /// The byte offset of `(line, column)`, both from 1, the column in UTF-16 code units, as
    /// [`offset`](crate::offset) answers it for the text.
    pub fn offset(&self, line: u32, column: u32) -> Option<usize> {
        let line = usize::try_from(line.max(1)).ok()? - 1;
        column_offset(&self.text, *self.lines.get(line)?, column)
    }

    /// The element that starts at byte `start`.
    pub fn element_starting(&self, start: usize) -> Option<usize> {
        self.index
            .elements
            .binary_search_by_key(&start, |e| e.ranges.range.start)
            .ok()
    }

    /// The element that starts at `at` (a node's source or a call of its call stack).
    pub fn element_at(&self, at: &Source) -> Option<usize> {
        self.element_starting(self.offset(at.line, at.column)?)
    }

    pub fn ranges(&self, element: usize) -> &ElementRanges {
        &self.index.elements[element].ranges
    }

    /// The children of `element` the JSX runtime receives, by range in source order: its
    /// parts but text of whitespace only around a line break.
    pub fn written_children(&self, element: usize) -> &[Range<usize>] {
        &self.written[element]
    }

    /// The element `element` is written as a child of its own of: not inside an expression
    /// or a fragment, and not as a prop value. None for any other element.
    pub fn written_parent(&self, element: usize) -> Option<usize> {
        let e = &self.index.elements[element];
        let parent = e.parent.filter(|_| !e.in_prop)?;
        let children = &self.written[parent];
        let at = children
            .binary_search_by_key(&e.ranges.range.start, |r| r.start)
            .ok()?;
        (children[at] == e.ranges.range).then_some(parent)
    }
}

/// The children of `element` the JSX runtime receives: what
/// [`written_children`](crate::edit::written_children) answers from a parse.
pub(super) fn written_of(element: &ElementRanges) -> Vec<Range<usize>> {
    element
        .parts
        .iter()
        .filter(|p| is_written(p))
        .map(ChildPart::range)
        .collect()
}

/// Whether the JSX runtime receives `part`: every part but text of whitespace only around a
/// line break.
pub(super) fn is_written(part: &ChildPart) -> bool {
    match part {
        ChildPart::Text(t) => match &t.value {
            Literal::String(raw) => !clean_text(raw).is_empty(),
            _ => true,
        },
        ChildPart::Expression { .. } | ChildPart::Element(_) => true,
    }
}
