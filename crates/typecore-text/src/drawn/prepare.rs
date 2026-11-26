//! The body a drawing lays out: its displayed equations given their
//! column's width, its sizes snapped under a stored autofit scale, its
//! casing turned into letters and a stacked box stacked (SlideGlance 1's
//! `prepared_body` and `text/autofit.rs` `snap_scaled_sizes`).

use slideglance_font::caps::resolve_caps_in_tracked;
use slideglance_font::text_model::{AutoFit, Paragraph, TextBody, WrapMode};
use slideglance_units::Pt;

use super::layout::{
    is_stacked, lays_out_in_columns, resolve_text_dimensions, stands_east_asian_upright,
};
use super::stacked::stacked_body;
use crate::math_measurer::limit_displayed_equations;
use crate::text_block::default_font_size_of;

/// A body ready to lay out, with the run each of its runs came from.
pub(super) struct Prepared {
    pub body: TextBody,
    /// For each paragraph, the index (as the body states it) of the run
    /// each prepared run came from.
    pub origins: Vec<Vec<usize>>,
}

/// `body` (its fields printed) as it is laid out in a frame `w` by `h` px.
pub(super) fn prepare(body: &TextBody, (w, h): (f64, f64)) -> Prepared {
    let body = limit_equations_to_column(body.clone(), (w, h));
    let mut body = snap_scaled_sizes(body);
    let origins = resolve_caps_in_tracked(&mut body.paragraphs);
    let body = if is_stacked(body.body_properties.vert) {
        stacked_body(&body)
    } else {
        body
    };
    Prepared { body, origins }
}

/// `body` with its displayed equations given the width of the column a
/// line is set in. A body standing its text up has no horizontal line to
/// break at, and one that does not wrap sets its equations as they are.
fn limit_equations_to_column(body: TextBody, (w, h): (f64, f64)) -> TextBody {
    let bp = &body.body_properties;
    if lays_out_in_columns(bp)
        || stands_east_asian_upright(bp.vert)
        || is_stacked(bp.vert)
        || bp.wrap == WrapMode::None
    {
        return body;
    }
    let dims = resolve_text_dimensions(bp, w, h);
    let columns = f64::from(bp.num_col.max(1));
    let full = dims.width - dims.margin_left - dims.margin_right;
    let width = (full - bp.column_spacing.to_pixels() * (columns - 1.0)) / columns;
    limit_equation_widths(body, width)
}

/// `body` with every equation that stands alone in its paragraph given the
/// width of the column it is set in, `width_px`, which it breaks into
/// lines at.
///
/// PowerPoint 16.113 for Mac breaks a displayed equation wider than its
/// text box into lines at its operators (SlideGlance 1's
/// `SlideGlance/slideglance:testing/corpus/probes/math_wrap.py`). The wrap and the block layout
/// measure a run from its properties alone, so the width is set on the
/// run's own `math_wrap_width`, where every measurement and drawing of the
/// run reads it.
#[must_use]
pub fn limit_equation_widths(mut body: TextBody, width_px: f64) -> TextBody {
    limit_displayed_equations(&mut body.paragraphs, width_px);
    body
}

/// `body` with every run's size set so that the body's `fontScale` draws
/// it on a whole point ([`snap_scaled_paragraphs`]).
#[must_use]
pub fn snap_scaled_sizes(mut body: TextBody) -> TextBody {
    if body.body_properties.auto_fit != AutoFit::NormAutofit {
        return body;
    }
    snap_scaled_paragraphs(&mut body.paragraphs, body.body_properties.font_scale);
    body
}

/// Sets every run's size in `paragraphs` so that a scale `k` draws it on a
/// whole point.
///
/// PowerPoint draws a run of size `s` under a stored scale `k` at
/// `round(s * k)` points, never under 1: 24 pt at 60% at 14 pt, at 90% at
/// 22 pt and at 70% at 17 pt (`text-body` probes 3, 4 and 6), and its
/// autofit lays the runs out the same way while it searches for the scale. The scale
/// itself is kept; a run is given the size that, scaled, is the rounded
/// one. A run without a size of its own takes the paragraphs' default
/// first. A scale of 1 (or one that is not a positive number) changes
/// nothing.
pub fn snap_scaled_paragraphs(paragraphs: &mut [Paragraph], k: f64) {
    if k.is_nan() || k <= 0.0 || (k - 1.0).abs() < f64::EPSILON {
        return;
    }
    let default = default_font_size_of(paragraphs);
    let snap = |size: Option<Pt>| -> Option<Pt> {
        let drawn = (size.map_or(default, Pt::raw) * k).round().max(1.0);
        Some(Pt::new(drawn / k))
    };
    for para in paragraphs.iter_mut() {
        for run in &mut para.runs {
            run.properties.font_size = snap(run.properties.font_size);
        }
        if let Some(end) = para.end_para_run_properties.as_mut() {
            end.font_size = snap(end.font_size);
        }
    }
}
