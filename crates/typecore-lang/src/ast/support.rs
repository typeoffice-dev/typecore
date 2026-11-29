//! What the tests of the edits and the fixes share: a document of one module and a way to
//! apply source edits to its text.

use typecore_author::offset;
use typecore_doc::Files;
use typecore_registry::SourceEdit;

pub fn files(text: &str) -> Files {
    [("slides/a.tsx".to_string(), text.as_bytes().to_vec())].into()
}

pub fn apply(text: &str, edits: &[SourceEdit]) -> String {
    let mut out = text.to_string();
    let mut ranges: Vec<(usize, usize, &str)> = edits
        .iter()
        .map(|e| {
            let at = |l, c| offset(text, l, c).expect("in the text");
            (
                at(e.line, e.column),
                at(e.end_line, e.end_column),
                e.text.as_str(),
            )
        })
        .collect();
    ranges.sort();
    for (s, e, t) in ranges.into_iter().rev() {
        out.replace_range(s..e, t);
    }
    out
}

pub const TEXT: &str = "export default <Slide>\n  <TextBox key=\"t\" frame={{ x: \"1cm\" }} size={12}>Hi</TextBox>\n  <Shape fill=\"#1F4E79\" />\n</Slide>;\n";
