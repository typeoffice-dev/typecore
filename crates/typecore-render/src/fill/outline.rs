//! A line (`a:ln`) as a display list stroke: its paint, width, dashes, caps
//! and corners as PowerPoint draws them.

use slideglance_draw::{Affine, Dash, DrawError, LineCap, LineJoin, Paint, Path, Stroke};
use typecore_model::resolve::DrawingDefaults;

use super::gradient::gradient_paint;
use super::pattern::pattern_paint;
use super::tight_bounds;
use crate::spec::OutlineSpec;
use crate::spec::line::{Cap, DashStyle, Join, LineFill};

/// A preset dash's dash and space lengths, in line widths.
fn dash_lengths(style: DashStyle) -> Option<&'static [u32]> {
    Some(match style {
        DashStyle::Dash => &[4, 3],
        DashStyle::Dot => &[1, 3],
        DashStyle::DashDot => &[4, 3, 1, 3],
        DashStyle::LgDash => &[8, 3],
        DashStyle::LgDashDot => &[8, 3, 1, 3],
        DashStyle::LgDashDotDot => &[8, 3, 1, 3, 1, 3],
        DashStyle::SysDash => &[3, 1],
        DashStyle::SysDot => &[1, 1],
        DashStyle::SysDashDot => &[3, 1, 1, 1],
        DashStyle::SysDashDotDot => &[3, 1, 1, 1, 1, 1],
        DashStyle::Solid => return None,
    })
}

/// The dash lengths drawn for dash and space lengths in pixels.
///
/// A round cap is drawn inside its dash: PowerPoint starts and ends a round
/// dash half a stroke before a flat one starts and ends (`lines` probe deck,
/// slide 16), as long as the flat one, where a stroke's cap adds half the
/// stroke to each end of the stated length. So a round dash loses one drawn
/// stroke width to its caps and the space after it gains it, with a dash
/// shorter than the stroke drawn as its caps alone.
pub fn drawn_dashes(lengths: &[f64], capped: bool, drawn_width: f64) -> Vec<f64> {
    let mut carried = 0.0;
    lengths
        .iter()
        .enumerate()
        .map(|(i, v)| match (capped, i % 2 == 0) {
            (false, _) => *v,
            (true, true) => {
                let kept = (v - drawn_width).max(0.0);
                carried = v - kept;
                kept
            }
            (true, false) => v + carried,
        })
        .collect()
}

/// The stroke `outline` draws along `path`, its width scaled by
/// `stroke_scale` (the inverse of the enclosing groups' scale, since a
/// line's width is absolute in PowerPoint) and drawn `drawn_scale` times as
/// wide (two for an inset line, whose outer half the caller clips away);
/// the dashes keep the stated width's proportions. A patterned line lays its
/// tiles against the slide through `to_page`, the map from the path's space to
/// slide pixels, as a pattern fill does; `None` tiles from the path's own
/// origin. `None` for a line of no width or whose paint draws nothing.
pub fn stroke(
    outline: &OutlineSpec,
    path: &Path,
    stroke_scale: f64,
    drawn_scale: f64,
    to_page: Option<Affine>,
    defaults: &DrawingDefaults,
) -> Result<Option<Stroke>, DrawError> {
    let width_px = outline.width * stroke_scale;
    let drawn_width = width_px * drawn_scale;
    if drawn_width.is_nan() || drawn_width <= 0.0 || !drawn_width.is_finite() {
        return Ok(None);
    }
    let paint = match &outline.fill {
        LineFill::Solid(c) => Paint::Solid(*c),
        LineFill::Gradient(g) => match gradient_paint(g, tight_bounds(path), None)? {
            Some(paint) => paint,
            None => return Ok(None),
        },
        // PowerPoint 16.114 for Mac tiled a patterned outline from the slide's grid: the
        // same 8 pt cells stood at the same slide places under a rectangle at 36 pt and
        // at 400.75 pt (`testing/powerpoint-probes/unprobed-rows`, `effects` slide 15).
        LineFill::Pattern(p) => pattern_paint(p, to_page)?,
    };
    let mut stroke = Stroke::new(paint, drawn_width)?;
    let lengths: Option<Vec<f64>> = match &outline.custom_dash {
        Some(custom) => Some(custom.iter().map(|v| v * width_px).collect()),
        None => {
            dash_lengths(outline.dash).map(|p| p.iter().map(|v| f64::from(*v) * width_px).collect())
        }
    };
    let dashed = lengths.is_some();
    if let Some(lengths) = lengths {
        let round = outline.cap == Some(Cap::Round);
        let drawn = drawn_dashes(&lengths, round, drawn_width);
        // A pattern adding up to nothing draws the line solid, as SVG does.
        if drawn.iter().sum::<f64>() > 0.0 {
            stroke.dash = Some(Dash::new(drawn, 0.0)?);
        }
    }
    stroke.cap = match outline.cap {
        // A square cap does not lengthen PowerPoint's dashes (slide 16):
        // they keep the flat dash's ends.
        Some(Cap::Square) if dashed => LineCap::Butt,
        Some(Cap::Square) => LineCap::Square,
        Some(Cap::Round) => LineCap::Round,
        Some(Cap::Butt) | None => LineCap::Butt,
    };
    Ok(Some(with_join(stroke, outline, defaults)?))
}

/// `stroke` with the corners `outline` states: its join, the product's (`defaults`) where it
/// states none, where SVG's own default is a miter; and a miter's limit where it states one.
pub fn with_join(
    mut stroke: Stroke,
    outline: &OutlineSpec,
    defaults: &DrawingDefaults,
) -> Result<Stroke, DrawError> {
    stroke.join = match outline.join.unwrap_or(Join::of(defaults.line_join)) {
        Join::Miter => LineJoin::Miter,
        Join::Round => LineJoin::Round,
        Join::Bevel => LineJoin::Bevel,
    };
    match outline.miter_limit {
        Some(limit) if stroke.join == LineJoin::Miter => stroke.with_miter_limit(limit),
        _ => Ok(stroke),
    }
}

#[cfg(test)]
mod tests;
