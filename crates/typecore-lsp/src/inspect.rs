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

/// The element a hover is about: its tag name in the module as it is now, and where its tag
/// starts in the last build that built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoverPlace {
    pub range: Range<usize>,
    pub name: String,
    /// The module, with the line and the column (from 1) in the text the build read.
    pub file: String,
    pub line: u32,
    pub column: u32,
}

impl HoverPlace {
    /// What `layout`, the layout report of the build the place is in, says of the element. The
    /// report may leave out the parts that do not hold it.
    pub fn text<P: LspProduct>(
        &self,
        product: &P,
        layout: &P::Layout,
        language: Language,
    ) -> Option<HoverText> {
        let lines = product.hover(layout, &self.name, &self.file, self.line, self.column)?;
        let lines: Vec<String> = lines.iter().map(|l| l.text(language)).collect();
        Some(HoverText {
            range: self.range.clone(),
            markdown: lines.join("\n\n"),
        })
    }
}

/// The element whose tag holds byte `offset` of the module at `path`, where the last build that
/// built holds it.
pub fn hover_place<P: LspProduct>(
    docs: &mut Documents<P>,
    path: &str,
    offset: usize,
) -> Option<HoverPlace> {
    let snapshot = docs.good()?;
    let index = docs.index(path)?;
    let element = &index.elements[index.element_named_at(offset)?].ranges;
    let (line, column) = built_start(docs, &snapshot, path, element.range.start)?;
    Some(HoverPlace {
        range: element.name_range.clone(),
        name: element.name.clone(),
        file: path.to_string(),
        line,
        column,
    })
}

/// What the build made of the element whose tag holds byte `offset` of the module at `path`.
pub fn hover_at<P: LspProduct>(
    docs: &mut Documents<P>,
    product: &P,
    path: &str,
    offset: usize,
    language: Language,
) -> Option<HoverText> {
    let place = hover_place(docs, path, offset)?;
    let snapshot = docs.good()?;
    place.text(product, snapshot.layout.as_ref()?, language)
}
