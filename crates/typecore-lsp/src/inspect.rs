//! What the last build made of the element at a position (`docs/design/agent-authoring.md`,
//! language server, features: hover).

use std::ops::Range;

use typecore_model::language::Language;

use crate::navigate::built_start;
use crate::{Documents, LspProduct};

/// The text shown for an element: Markdown, and the bytes of the tag name it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoverText {
    pub range: Range<usize>,
    pub markdown: String,
}

/// What the build made of the element whose tag holds byte `offset` of the module at `path`.
pub fn hover_at<P: LspProduct>(
    docs: &mut Documents<P>,
    product: &P,
    path: &str,
    offset: usize,
    language: Language,
) -> Option<HoverText> {
    let snapshot = docs.good()?;
    let index = docs.index(path)?;
    let i = index.element_named_at(offset)?;
    let element = &index.elements[i].ranges;
    let (line, column) = built_start(docs, &snapshot, path, element.range.start)?;
    let layout = snapshot.layout.as_ref()?;
    let lines = product.hover(layout, &element.name, path, line, column)?;
    let lines: Vec<String> = lines.iter().map(|l| l.text(language)).collect();
    Some(HoverText {
        range: element.name_range.clone(),
        markdown: lines.join("\n\n"),
    })
}
