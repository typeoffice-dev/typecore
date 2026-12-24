//! The list an element was drawn from: the array the `map` callback around it, or around a
//! component call it was built through, ran over, and how far editing that array reaches
//! (`docs/design/agent-authoring.md`, 「원문 편집 질의」).

use std::ops::Range;

use typecore_author::{Hop, written_array_of};
use typecore_doc::ModuleText;
use typecore_registry::Node;

use crate::source::{Chip, WrittenAt};
use crate::{QueryError, SourceIndex};

/// The array a `map` callback ran over.
#[derive(Debug, Clone, PartialEq)]
pub struct ListSource {
    /// What editing the array changes: `Set` for one written around the `map` itself,
    /// `ThisOnly` for one given at the call of the component that draws it, `ListItem` for one
    /// that is itself an item of a list, `Shared` for one that several places draw.
    pub chip: Chip,
    /// The document file the array is written in.
    pub file: String,
    /// The array from `[` to `]`.
    pub range: Range<usize>,
    /// Its elements' ranges.
    pub items: Vec<Range<usize>>,
    /// The index of the item the element was built from.
    pub index: usize,
}

impl SourceIndex {
    /// The list the innermost `map` callback at site `site` of the element at `element` ran
    /// over: site 0 is the element itself, `n` the call `call_stack[n - 1]` it was built
    /// through. None for a list no array of the document writes: one an expression computes, a
    /// data file gives or a library design holds.
    ///
    /// # Errors
    ///
    /// No element at `element`, no `map` callback at the site, or a source that does not parse.
    pub fn list_source(
        &mut self,
        files: &dyn ModuleText,
        tree: &Node,
        element: &str,
        site: usize,
    ) -> Result<Option<ListSource>, QueryError> {
        let (node, page) =
            self.locate(files, tree, element)
                .ok_or_else(|| QueryError::NoElement {
                    element: element.to_string(),
                })?;
        let node: &Node = &node;
        let library = self.product.author().library;
        let found =
            written_array_of(node, Some(site), |p: &str| files.text(p), library).map_err(|e| {
                QueryError::Edit {
                    message: e.to_string(),
                }
            })?;
        let Some(found) = found.filter(|a| library.design_module(&a.file).is_none()) else {
            return Ok(None);
        };
        let reads = match found.hops.last() {
            Some(Hop::Binding { file, range }) => self.array_uses(files, file, range.start),
            _ => 1,
        };
        // The callbacks around the `map` the list is read by: the innermost at the site is the
        // list's own.
        let around = |frame: usize| {
            let own = usize::from(frame == site);
            node.map_items
                .get(frame)
                .is_some_and(|items| items.len() > own)
        };
        let written = WrittenAt {
            frame: found.frame,
            hops: &found.hops,
            home: site,
            in_callback: around(found.frame),
            reads,
            makes: found.items.len(),
        };
        let chip = self.chip_of(files, tree, node, page, &written);
        Ok(Some(ListSource {
            chip,
            file: found.file,
            range: found.range,
            items: found.items,
            index: found.index.unwrap_or_default(),
        }))
    }
}
