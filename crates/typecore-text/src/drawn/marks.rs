//! The room a paragraph's mark takes behind its words.

use typecore_font::TextMeasurer;
use typecore_font::text_model::RunProperties;

use super::DrawRequest;
use super::pieces::{Sizing, text_width};
use crate::text_block::{default_font_size_of, paragraph_mark};

/// How far a space in the font and at the size of each paragraph's mark advances, px: what a
/// column fitted to the words of a table's cells keeps free behind them. PowerPoint 16.114 makes
/// a column of empty cells one such space wide between the cells' margins, and one of words as
/// much wider than they are (measured).
#[must_use]
pub fn mark_spaces(request: &DrawRequest<'_>, measurer: &dyn TextMeasurer) -> Vec<f64> {
    let body = request.body;
    let sizing = Sizing {
        default_font_size: default_font_size_of(&body.paragraphs),
        font_scale: body.body_properties.font_scale * request.correction,
    };
    let unstated = RunProperties::default();
    body.paragraphs
        .iter()
        .map(|para| {
            let mark = paragraph_mark(para).unwrap_or(&unstated);
            text_width(measurer, sizing, " ", mark)
        })
        .collect()
}
