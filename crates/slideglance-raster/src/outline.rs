//! Strokes as PowerPoint draws its lines (`testing/powerpoint-probes/axis-edges`):
//! a whole number of target pixels wide, at least one, the dashes keeping
//! the lengths of the stated width.
//!
//! - A shape's outline ([`snapped_stroke`]): each axis-aligned side's band
//!   of `n` pixels starts at `floor(c + 0.5) - floor(n / 2)` for a side whose
//!   centre line is at `c`, the same at every phase. Curves, slanted sides
//!   and joins stay anti-aliased, as a rounded rectangle's arcs are beside
//!   its crisp sides.
//! - A connector's line ([`anchored_stroke`]): the path moved whole so the
//!   top-left corner of its bounds lands where a band's centre would, then
//!   anti-aliased: its first segment is crisp, a segment a fractional number
//!   of pixels from the corner is not.
//! - A picture's line ([`outside_stroke`]): each axis-aligned side centred
//!   on the frame's edge rounded to a whole pixel and moved out by half the
//!   stated width, on a quarter pixel, anti-aliased.

use vello_cpu::kurbo::{self, BezPath, PathEl, Point};

/// How near two target coordinates are to be one: a side's end points and
/// the points of the curves that meet it.
const SAME: f64 = 1e-6;

/// `path` mapped through `at` onto the target with each axis-aligned
/// side's centre line moved to where its band lies, and `style` as the
/// target draws it: its width rounded to whole pixels, at least one, its
/// dashes scaled with the path. `None` when `at` scales the two axes
/// apart, which gives a stroke two widths.
pub(crate) fn snapped_stroke(
    path: &BezPath,
    style: &kurbo::Stroke,
    at: kurbo::Affine,
) -> Option<(BezPath, kurbo::Stroke)> {
    let sx = uniform_scale(at)?;
    let n = whole_width(style, sx);
    let centre = |c: f64| band_centre(c, n);
    let device = at * path.clone();
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    for_each_line(&device, |p, q| {
        if (p.x - q.x).abs() < SAME && (p.y - q.y).abs() >= SAME {
            xs.push((p.x, centre(p.x)));
        } else if (p.y - q.y).abs() < SAME && (p.x - q.x).abs() >= SAME {
            ys.push((p.y, centre(p.y)));
        }
    });
    Some((moved_sides(&device, &xs, &ys), target_style(style, sx, n)))
}

/// `path` mapped through `at` onto the target and moved whole so the
/// top-left corner of its bounds lands on a band's centre, with `style` as
/// the target draws it (see [`snapped_stroke`]); `None` when `at` scales the
/// two axes apart.
pub(crate) fn anchored_stroke(
    path: &BezPath,
    style: &kurbo::Stroke,
    at: kurbo::Affine,
) -> Option<(BezPath, kurbo::Stroke)> {
    let sx = uniform_scale(at)?;
    let n = whole_width(style, sx);
    let device = at * path.clone();
    let corner = kurbo::Shape::bounding_box(&device).origin();
    let shift = kurbo::Vec2::new(
        band_centre(corner.x, n) - corner.x,
        band_centre(corner.y, n) - corner.y,
    );
    Some((
        kurbo::Affine::translate(shift) * device,
        target_style(style, sx, n),
    ))
}

/// `path`, a picture's frame moved out by half the line's width, mapped
/// through `at` onto the target with each axis-aligned side's centre line
/// on the frame's edge rounded to a whole pixel and moved out by half the
/// stated width, on a quarter pixel, and `style` as the target draws it
/// (see [`snapped_stroke`]); `None` when `at` scales the two axes apart.
pub(crate) fn outside_stroke(
    path: &BezPath,
    style: &kurbo::Stroke,
    at: kurbo::Affine,
) -> Option<(BezPath, kurbo::Stroke)> {
    let sx = uniform_scale(at)?;
    let n = whole_width(style, sx);
    let half = style.width * sx / 2.0;
    let device = at * path.clone();
    let bounds = kurbo::Shape::bounding_box(&device);
    let mid = bounds.center();
    // A side below the middle is moved out downwards, one above it upwards.
    let side = |c: f64, middle: f64| {
        let out = if c < middle { -1.0 } else { 1.0 };
        quarter((c - out * half + 0.5).floor() + out * half)
    };
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    for_each_line(&device, |p, q| {
        if (p.x - q.x).abs() < SAME && (p.y - q.y).abs() >= SAME {
            xs.push((p.x, side(p.x, mid.x)));
        } else if (p.y - q.y).abs() < SAME && (p.x - q.x).abs() >= SAME {
            ys.push((p.y, side(p.y, mid.y)));
        }
    });
    Some((moved_sides(&device, &xs, &ys), target_style(style, sx, n)))
}

/// `path` with every point on a vertical side's line at `x` moved to the
/// `to` that `xs` pairs with it, and likewise for horizontal sides and
/// `ys`. Every point on a side's line moves with it, so a curve meeting the
/// side keeps its tangent.
fn moved_sides(path: &BezPath, xs: &[(f64, f64)], ys: &[(f64, f64)]) -> BezPath {
    let moved = |v: f64, sides: &[(f64, f64)]| {
        sides
            .iter()
            .find(|(c, _)| (v - c).abs() < SAME)
            .map_or(v, |&(_, to)| to)
    };
    let snap = |p: Point| Point::new(moved(p.x, xs), moved(p.y, ys));
    path.elements()
        .iter()
        .map(|el| match *el {
            PathEl::MoveTo(p) => PathEl::MoveTo(snap(p)),
            PathEl::LineTo(p) => PathEl::LineTo(snap(p)),
            PathEl::QuadTo(c, p) => PathEl::QuadTo(snap(c), snap(p)),
            PathEl::CurveTo(c1, c2, p) => PathEl::CurveTo(snap(c1), snap(c2), snap(p)),
            PathEl::ClosePath => PathEl::ClosePath,
        })
        .collect()
}

/// The scale `at` maps both axes by; `None` when it scales them apart,
/// which gives a stroke two widths, or not at all.
fn uniform_scale(at: kurbo::Affine) -> Option<f64> {
    let [a, b, c, d, _, _] = at.as_coeffs();
    let (sx, sy) = (libm::hypot(a, b), libm::hypot(c, d));
    if (sx - sy).abs() > SAME * sx.max(sy) || sx <= 0.0 {
        return None;
    }
    Some(sx)
}

/// The stroke's width on the target, rounded to whole pixels, at least one.
fn whole_width(style: &kurbo::Stroke, scale: f64) -> f64 {
    (style.width * scale).round().max(1.0)
}

/// The centre line of a band of `n` pixels about `c`, the band starting at
/// floor(c + 0.5) - floor(n / 2): a pixel's centre for an odd n, a pixel's
/// edge for an even one.
fn band_centre(c: f64, n: f64) -> f64 {
    (c + 0.5).floor() - (n / 2.0).floor() + n / 2.0
}

/// `c` on the nearest quarter pixel, a tie going up.
fn quarter(c: f64) -> f64 {
    (c * 4.0 + 0.5).floor() / 4.0
}

/// `style` on the target: `n` pixels wide, its dashes scaled by `scale`,
/// so they keep the lengths of the stated width.
fn target_style(style: &kurbo::Stroke, scale: f64, n: f64) -> kurbo::Stroke {
    let mut target = style.clone();
    target.width = n;
    target.dash_offset *= scale;
    for length in &mut target.dash_pattern {
        *length *= scale;
    }
    target
}

/// Calls `line` with the end points of each straight segment of `path`,
/// a closing segment included.
fn for_each_line(path: &BezPath, mut line: impl FnMut(Point, Point)) {
    let (mut start, mut at) = (Point::ZERO, Point::ZERO);
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                start = p;
                at = p;
            }
            PathEl::LineTo(p) => {
                line(at, p);
                at = p;
            }
            PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => at = p,
            PathEl::ClosePath => {
                line(at, start);
                at = start;
            }
        }
    }
}
