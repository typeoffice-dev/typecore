//! A stacked (`wordArtVert`) request measured by drawing it: the columns its characters
//! fill are the ones the drawing fills ([`crate::drawn::stacked`]), so the box a layout or
//! an autofit sizes is the box the characters land in.

use typecore_font::text_model::{
    AutoFit, BodyProperties, Paragraph, TextBody, TextVerticalType, VerticalAnchor, WrapMode,
};
use typecore_font::{Kinsoku, TextMeasurer};
use typecore_units::Emu;

use super::{EMU_PER_PX, MeasureConstraint, PlacedBlock, TextRequest};
use crate::drawn::stacked::{StackedColumn, stacked_extent};
use crate::drawn::{DrawRequest, draw_body};
use crate::{BlockLine, LineEnding, PlacedLine};

/// The room, in px, an open side of a stacked request is drawn in: past any slide.
const OPEN_SIDE_PX: f64 = 1.0e7;

/// The block a stacked `request` takes in a box `constraint` states less its insets: as
/// wide as its columns stand side by side and as tall as its longest column, one placed
/// line for each column, its top the column's left edge from the box's left.
///
/// A column is as long as the constraint's height when the request wraps; without a
/// height, or with `wrap="none"`, each paragraph stands in one column.
pub(super) fn place(
    request: &TextRequest,
    constraint: MeasureConstraint,
    kinsoku: &Kinsoku,
    fonts: &dyn TextMeasurer,
) -> PlacedBlock {
    let ins = request.insets;
    let wraps = request.wrap && constraint.height.is_some();
    let emu = |px: f64| Emu::new((px * EMU_PER_PX).round() as i64);
    let scaled = request.font_scale != 1.0 || request.ln_spc_reduction != 0.0;
    let body = TextBody {
        paragraphs: request.paragraphs.clone(),
        body_properties: BodyProperties {
            vert: TextVerticalType::WordArtVert,
            wrap: if wraps {
                WrapMode::Square
            } else {
                WrapMode::None
            },
            margin_left: emu(ins.left),
            margin_right: emu(ins.right),
            margin_top: emu(ins.top),
            margin_bottom: emu(ins.bottom),
            anchor: VerticalAnchor::T,
            auto_fit: if scaled {
                AutoFit::NormAutofit
            } else {
                AutoFit::NoAutofit
            },
            font_scale: request.font_scale,
            ln_spc_reduction: request.ln_spc_reduction,
            compat_ln_spc: request.compat_ln_spc,
            spc_first_last_para: request.spc_first_last_para,
            face_lines: request.face_lines,
            ..BodyProperties::default()
        },
    };
    let none = |_: usize, _: usize| false;
    let drawn = draw_body(
        &DrawRequest {
            body: &body,
            width: constraint.width.unwrap_or(OPEN_SIDE_PX) + ins.left + ins.right,
            height: constraint.height.unwrap_or(OPEN_SIDE_PX) + ins.top + ins.bottom,
            correction: 1.0,
            is_table_cell: request.is_table_cell,
            kinsoku,
            equations: None,
            highlighted: &none,
        },
        fonts,
    );
    let (width, height) = stacked_extent(&drawn.stacked);
    let lines = column_lines(&request.paragraphs, &drawn.stacked, ins.left, ins.top);
    PlacedBlock {
        width,
        height,
        lines,
    }
}

/// One placed line for each of `columns`, in the box less nothing: its top the column's
/// left edge, `left` px of inset before the first; its height the column's width and its
/// width the column's length; its start and end the characters of its paragraph it holds.
fn column_lines(
    paragraphs: &[Paragraph],
    columns: &[StackedColumn],
    left: f64,
    top: f64,
) -> Vec<PlacedLine> {
    let starts: Vec<Vec<usize>> = paragraphs.iter().map(stacked_line_starts).collect();
    let start_of = |column: &StackedColumn| {
        starts
            .get(column.paragraph)
            .and_then(|s| s.get(column.line))
            .copied()
            .unwrap_or(0)
    };
    columns
        .iter()
        .enumerate()
        .map(|(i, column)| {
            let next = columns
                .get(i + 1)
                .filter(|n| n.paragraph == column.paragraph);
            let end = next.map_or_else(|| paragraph_chars(paragraphs, column.paragraph), start_of);
            PlacedLine {
                line: BlockLine {
                    paragraph: column.paragraph,
                    start: start_of(column),
                    end,
                    hyphenated: false,
                    width: column.length,
                    height: column.pitch,
                    advance: column.pitch,
                    gap_before: 0.0,
                    foot: 0.0,
                },
                baseline: left + column.x + column.pitch / 2.0,
                top: left + column.x,
                anchor_x: top,
                anchor: "start",
                ending: if next.is_some() {
                    LineEnding::Wrap
                } else {
                    LineEnding::Paragraph
                },
                glyphs: Vec::new(),
            }
        })
        .collect()
}

/// How many characters paragraph `index` of `paragraphs` holds.
fn paragraph_chars(paragraphs: &[Paragraph], index: usize) -> usize {
    paragraphs
        .get(index)
        .map_or(0, |p| p.runs.iter().map(|r| r.text.chars().count()).sum())
}

/// Where each stacked line of `paragraph` starts in its text, in characters: every
/// character other than a break stands on a line of its own, a break ends a line, and
/// a break with nothing on its line before it (or the paragraph's last character being
/// one) leaves an empty line, as [`crate::drawn::stacked::stacked_body`] lays it out.
fn stacked_line_starts(paragraph: &Paragraph) -> Vec<usize> {
    let mut starts = Vec::new();
    let mut at_line_start = true;
    let mut count = 0;
    for ch in paragraph.runs.iter().flat_map(|r| r.text.chars()) {
        if ch == '\n' {
            if at_line_start {
                starts.push(count);
            }
            at_line_start = true;
        } else {
            starts.push(count);
            at_line_start = false;
        }
        count += 1;
    }
    if at_line_start {
        starts.push(count);
    }
    starts
}
