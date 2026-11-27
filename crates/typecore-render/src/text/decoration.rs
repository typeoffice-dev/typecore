//! A run's underline and strikethrough as filled rectangles, from the
//! geometry `slideglance_font::decoration` gives (SlideGlance 1's
//! `text/decoration.rs`).

use slideglance_color::ResolvedColor;
use slideglance_draw::{DrawError, Fill, FillRule, Item, Paint, Path, PathBuilder, PathItem};
use slideglance_font::decoration::{
    DecorationLine, DecorationMetrics, DecorationPiece, line_pieces, strike_lines, underline_lines,
};
use slideglance_font::text_model::RunProperties;

use super::paint::solid;

/// px per pt at 96 dpi.
const PX_PER_PT: f64 = 96.0 / 72.0;

/// One decoration line of one run, in px: a rectangle, or the polygon of a
/// wave's zigzag (its corners relative to `x`, `y`, which with `w` and `h`
/// then bound it).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DecorationRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// What paints it: a colour, or the gradient its run's glyphs are
    /// painted with, which a line of the text's own fill takes too.
    pub paint: Paint,
    pub outline: Option<Vec<(f64, f64)>>,
}

/// What a run's lines are painted with: the text's own paint, and the
/// underline's colour where it states one.
pub(crate) struct LinePaints {
    pub text: Paint,
    pub underline: Option<ResolvedColor>,
}

/// The rectangles a run of `width` px starting at `x` on the baseline
/// `baseline_y` draws for its underline and its strikethrough. An
/// underline stating its own colour keeps it; every other line takes the
/// text's paint.
#[must_use]
pub(crate) fn decoration_rects(
    (x, baseline_y, width): (f64, f64, f64),
    size_px: f64,
    props: &RunProperties,
    metrics: &DecorationMetrics,
    paints: &LinePaints,
) -> Vec<DecorationRect> {
    if width <= 0.0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let Some(kind) = props.underline.filter(|kind| kind.is_drawn()) {
        let paint = paints
            .underline
            .map_or_else(|| paints.text.clone(), Paint::Solid);
        let thickness = props
            .underline_line
            .as_ref()
            .map(|line| line.width.to_pixels());
        for line in underline_lines(kind, metrics, size_px, thickness) {
            push_line(&mut out, &line, (x, baseline_y, width), &paint);
        }
    }
    if let Some(kind) = props.strike.filter(|kind| kind.is_drawn()) {
        for line in strike_lines(kind, metrics, size_px) {
            push_line(&mut out, &line, (x, baseline_y, width), &paints.text);
        }
    }
    out
}

/// Moves each rectangle's top to the nearest whole point counted down from
/// `grid_top`, the top of the body's text block where its anchor puts it.
///
/// PowerPoint places every underline and strikethrough line that way:
/// measured in PowerPoint 16.113 for Mac on Calibri `HHHH` from 10 to 54 pt,
/// saved as PDF, every line's top lies a whole number of points below the
/// block's top whatever the run's baseline, so a single underline at 18 pt
/// whose face puts it 18.92 pt down is drawn at 19. A line halfway between
/// two points goes to the upper one; the offset is held to the hundredth of
/// a point first, as the baseline's is, so a tie reached through px is
/// still a tie.
pub(crate) fn snap_to_point_grid(rects: &mut [DecorationRect], grid_top: f64) {
    for r in rects {
        let below_pt = (r.y - grid_top) / PX_PER_PT;
        let hundredths = (below_pt * 100.0 + 0.5).floor() / 100.0;
        r.y = grid_top + (hundredths - 0.5).ceil() * PX_PER_PT;
    }
}

/// The pieces of one decoration line under a run of `width` px at `x` on
/// the baseline `baseline_y`.
fn push_line(
    out: &mut Vec<DecorationRect>,
    line: &DecorationLine,
    (x, baseline_y, width): (f64, f64, f64),
    paint: &Paint,
) {
    for piece in line_pieces(line, width) {
        match piece {
            // Two lines that meet, as a small double underline's do, are one
            // band: drawn as two rectangles their shared edge would be
            // anti-aliased twice and show a seam PowerPoint fills solid.
            DecorationPiece::Rect { x: px, y, w, h }
                if out.last().is_some_and(|last| {
                    last.outline.is_none()
                        && last.paint == *paint
                        && (last.x - (x + px)).abs() < 1e-9
                        && (last.w - w).abs() < 1e-9
                        && (last.y + last.h - (baseline_y + y)).abs() < 1e-6
                }) =>
            {
                if let Some(last) = out.last_mut() {
                    last.h += h;
                }
            }
            DecorationPiece::Rect { x: px, y, w, h } => out.push(DecorationRect {
                x: x + px,
                y: baseline_y + y,
                w,
                h,
                paint: paint.clone(),
                outline: None,
            }),
            DecorationPiece::Polygon(points) => {
                let right = points.iter().map(|p| p.0).fold(0.0, f64::max);
                out.push(DecorationRect {
                    x,
                    y: baseline_y + line.top,
                    w: right,
                    h: line.height,
                    paint: paint.clone(),
                    outline: Some(
                        points
                            .into_iter()
                            .map(|(px, py)| (px, py - line.top))
                            .collect(),
                    ),
                });
            }
        }
    }
}

/// `rects` as filled paths.
pub(crate) fn decoration_items(rects: Vec<DecorationRect>) -> Result<Vec<Item>, DrawError> {
    rects
        .into_iter()
        .filter(|r| r.w > 0.0 && r.h > 0.0)
        .map(|r| {
            let path = match &r.outline {
                Some(points) => polygon(r.x, r.y, points)?,
                None => rect(r.x, r.y, r.w, r.h)?,
            };
            Ok(Item::Path(PathItem::filled(
                path,
                Fill {
                    paint: r.paint,
                    rule: FillRule::NonZero,
                },
            )))
        })
        .collect()
}

/// A rectangle as a path.
pub(crate) fn rect(x: f64, y: f64, w: f64, h: f64) -> Result<Path, DrawError> {
    let mut b = PathBuilder::new();
    b.move_to(x, y)
        .line_to(x + w, y)
        .line_to(x + w, y + h)
        .line_to(x, y + h)
        .close();
    b.finish()
}

/// A closed polygon of `points` offset by `x`, `y`.
fn polygon(x: f64, y: f64, points: &[(f64, f64)]) -> Result<Path, DrawError> {
    let mut b = PathBuilder::new();
    for (i, (px, py)) in points.iter().enumerate() {
        if i == 0 {
            b.move_to(x + px, y + py);
        } else {
            b.line_to(x + px, y + py);
        }
    }
    b.close();
    b.finish()
}

/// The rectangle behind a highlighted run of `width` px at `x`, reaching
/// `band` (above, below) about the line's `baseline`, in `color`.
pub(crate) fn highlight(
    (x, baseline, width): (f64, f64, f64),
    band: (f64, f64),
    color: ResolvedColor,
) -> Result<Option<Item>, DrawError> {
    let (above, below) = band;
    if width <= 0.0 || above + below <= 0.0 {
        return Ok(None);
    }
    Ok(Some(Item::Path(PathItem::filled(
        rect(x, baseline - above, width, above + below)?,
        solid(color),
    ))))
}
