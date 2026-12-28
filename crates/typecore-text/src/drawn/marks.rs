//! The room the end of a line takes behind its words.

use typecore_font::TextMeasurer;
use typecore_font::text_model::{Paragraph, RunProperties};

use super::DrawRequest;
use super::pieces::{Sizing, text_width};
use crate::text_block::{default_font_size_of, paragraph_mark};

/// How far a space behind each line of each paragraph advances, px, the lines as line breaks part
/// them: what a column fitted to the words of a table's cells keeps free behind each of them.
///
/// The space is one in the font and at the size of the line's last run, whatever size the
/// paragraph's mark states; a line without words takes the mark's, or its line break's
/// (PowerPoint 16.114, measured: a column of empty cells is one such space wide between the cells'
/// margins, and one of words as much wider than they are).
#[must_use]
pub fn line_end_spaces(request: &DrawRequest<'_>, measurer: &dyn TextMeasurer) -> Vec<Vec<f64>> {
    let body = request.body;
    let sizing = Sizing {
        default_font_size: default_font_size_of(&body.paragraphs),
        font_scale: body.body_properties.font_scale * request.correction,
    };
    let unstated = RunProperties::default();
    let space =
        |of: Option<&RunProperties>| text_width(measurer, sizing, " ", of.unwrap_or(&unstated));
    let lines = |para| line_ends(para).into_iter().map(space).collect();
    body.paragraphs.iter().map(lines).collect()
}

/// The properties of the last run on each of the lines the line breaks of `para` part it in; none
/// for one that states nothing.
fn line_ends(para: &Paragraph) -> Vec<Option<&RunProperties>> {
    let mut ends = Vec::new();
    let mut last = None;
    for run in para.runs.iter().filter(|run| run.properties.math.is_none()) {
        for c in run.text.chars() {
            if matches!(c, '\n' | '\r' | '\u{b}') {
                ends.push(last.take().or(Some(&run.properties)));
            } else {
                last = Some(&run.properties);
            }
        }
    }
    ends.push(last.or_else(|| paragraph_mark(para)));
    ends
}
