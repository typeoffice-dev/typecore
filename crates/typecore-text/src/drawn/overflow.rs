//! `@vertOverflow="clip"` and `"ellipsis"`: the body cut after the last line
//! that fits whole inside the frame's insets, counted from the block's top
//! whatever the anchor (SlideGlance 1's `cut_to_frame` of
//! `text/body/frame.rs`).

use typecore_font::text_model::{Paragraph, TextBody, TextVerticalType, VerticalOverflow};

use super::frame::LineShift;
use super::layout::BodyLayout;
use crate::text_block::{PlacedLine, word_strips};
use crate::text_wrap::hangs_past_line;

/// The ellipsis `vertOverflow="ellipsis"` ends the last kept line with.
const ELLIPSIS: char = '\u{2026}';

/// A body cut to its frame: what is drawn, and the paragraphs left out
/// whole.
pub(super) struct Cut {
    pub body: TextBody,
    pub off: Vec<CutOff>,
}

/// A paragraph the cut leaves out whole, and where the body uncut puts its
/// first line. PowerPoint 16.114 lays every line out whatever
/// `@vertOverflow` says and only draws fewer: its text ranges stand a cut
/// paragraph's characters on the lines past the frame's edge that the body
/// overflowing would draw (`testing/powerpoint-probes/caret-places`, the
/// `cut_*` boxes), which is where a caret in it stands.
pub(super) struct CutOff {
    pub paragraph: usize,
    /// The paragraph, as laid out.
    pub para: Paragraph,
    /// Its first line's baseline, in px from the last kept line's, or from
    /// the box's top where nothing is kept.
    pub baseline: f64,
    /// Whether `baseline` is from the last kept line's.
    pub after_kept: bool,
    /// Where its first line's words start: their left, or their right in a
    /// right-to-left paragraph.
    pub x: f64,
}

/// `body` cut after the last line whose words end inside the frame's insets
/// on the side the lines advance towards, `top` being the body laid out with
/// its block at the top (the lines kept are the first that fit, whichever
/// side the anchor then stands the kept lines on: PowerPoint 16.114 draws a
/// bottom-anchored body of four lines in a frame of two as its first two,
/// standing at the frame's bottom, `testing/powerpoint-probes/bottom-clip`),
/// and `anchored` the body laid out as it is anchored, which a paragraph
/// cut off with no line kept is placed by, that line ending in an ellipsis
/// for `"ellipsis"`, with the paragraphs it leaves out whole; `None` where
/// nothing is cut: an `overflow` body, a body that fits, a WordArt or
/// stacked body.
///
/// A line is kept when the strip its words stand in (`word_strips`) ends
/// above the layout's bottom inset: the bottom of a horizontal body, the
/// left of a `vert` or `eaVert` one, whose columns run right to left, and
/// the right of a `vert270` or `mongolianVert` one, which a vertical body's
/// mirrored insets all make the layout's bottom (SlideGlance 1's
/// `text-body` probes 11, 12, 20 and 21). A line a second column took is
/// judged where it flowed (`shifts`). The first line that does not fit ends
/// the body.
#[must_use]
pub(super) fn cut_to_frame(
    body: &TextBody,
    layout: &BodyLayout,
    (top, anchored): (&[PlacedLine], &[PlacedLine]),
    shifts: &[LineShift],
) -> Option<Cut> {
    let bp = &body.body_properties;
    let ellipsis = match bp.vertical_overflow {
        VerticalOverflow::Overflow => return None,
        VerticalOverflow::Clip => false,
        VerticalOverflow::Ellipsis => true,
    };
    if bp.prst_tx_warp.is_some() || super::layout::is_stacked(bp.vert) {
        return None;
    }
    let bottom = layout.dims.height - layout.dims.margin_bottom;
    let columns = bp.num_col.max(1) > 1 && bp.vert == TextVerticalType::Horz;
    let strips = word_strips(top);
    let first_cut = strips.iter().enumerate().position(|(i, strip)| {
        let moved = if columns {
            shifts.get(i).map_or(0.0, |s| s.dy)
        } else {
            0.0
        };
        strip.top + strip.height + moved > bottom + 1e-9
    })?;
    let mut cut = body.clone();
    let Some(last) = first_cut.checked_sub(1).and_then(|i| top.get(i)) else {
        cut.paragraphs.clear();
        return Some(Cut {
            body: cut,
            off: cut_off(body, anchored, None, 0),
        });
    };
    let para = cut.paragraphs.get_mut(last.line.paragraph)?;
    // Keep the characters up to the last kept line's end, run by run.
    let mut left = last.line.end;
    let mut keep_runs = 0;
    for run in &mut para.runs {
        let count = run.text.chars().count();
        keep_runs += 1;
        if count >= left {
            if run.properties.math.is_none() {
                run.text = run.text.chars().take(left).collect();
            }
            break;
        }
        left -= count;
    }
    para.runs.truncate(keep_runs);
    if let Some(run) = para.runs.last_mut() {
        run.field_type = None;
        if ellipsis {
            let trimmed = run.text.trim_end_matches(hangs_past_line).len();
            run.text.truncate(trimmed);
            run.text.push(ELLIPSIS);
        }
    }
    cut.paragraphs.truncate(last.line.paragraph + 1);
    Some(Cut {
        body: cut,
        off: cut_off(body, top, Some(last), last.line.paragraph + 1),
    })
}

/// The paragraphs of `body` from `first` on, each where `placed` (the body
/// laid out uncut) puts its first line: its baseline from `last`'s (the
/// last line kept), or from the box's top where none is.
fn cut_off(
    body: &TextBody,
    placed: &[PlacedLine],
    last: Option<&PlacedLine>,
    first: usize,
) -> Vec<CutOff> {
    let mut out: Vec<CutOff> = Vec::new();
    for line in placed {
        let paragraph = line.line.paragraph;
        if paragraph < first || out.last().is_some_and(|o| o.paragraph == paragraph) {
            continue;
        }
        let Some(para) = body.paragraphs.get(paragraph) else {
            continue;
        };
        let width = line.line.width;
        let left = match line.anchor {
            "middle" => line.anchor_x - width / 2.0,
            "end" => line.anchor_x - width,
            _ => line.anchor_x,
        };
        out.push(CutOff {
            paragraph,
            para: para.clone(),
            baseline: last.map_or(line.baseline, |l| line.baseline - l.baseline),
            after_kept: last.is_some(),
            x: if para.properties.rtl {
                left + width
            } else {
                left
            },
        });
    }
    out
}
