//! Strokes as PowerPoint draws its lines (`testing/powerpoint-probes/axis-edges`):
//! a whole number of target pixels wide, at least one, the dashes keeping
//! the lengths of the stated width.
//!
//! - A shape's outline ([`snapped_stroke`]): the geometry fitted to its box
//!   with each of the box's edges moved to `floor(c + 0.5) - floor(n / 2) +
//!   n / 2`, where a band of `n` pixels about an edge at `c` centres, then
//!   anti-aliased: a side on the box is crisp at every phase, a side inside
//!   it lies where the fitted geometry puts it, a fraction of a pixel off
//!   the grid as often as not.
//! - A connector's line ([`anchored_stroke`]): the path moved whole so the
//!   top-left corner of its bounds lands where a band's centre would, then
//!   anti-aliased: its first segment is crisp, a segment a fractional number
//!   of pixels from the corner is not.
//! - A picture's line ([`outside_stroke`]): the line's path fitted to a box
//!   whose every edge is centred on the frame's edge rounded to a whole
//!   pixel and moved out by half the stated width, on a quarter pixel, then
//!   anti-aliased.
//! - A rectangle's inset line ([`inset_stroke`]): each side a band of `n`
//!   pixels centred on `E + floor((n - 1) / 2)` on the left and top and
//!   `E + 1 - floor(n / 2)` on the right and bottom, `E` the edge rounded
//!   to a whole pixel.

use vello_cpu::kurbo::{self, BezPath};

/// How near two target coordinates or scales are to be one.
const SAME: f64 = 1e-6;

/// `path` mapped through `at` onto the target and fitted to `frame`, the
/// box its geometry was laid out in (its bounds when `None`), with each of
/// the box's edges moved to where its band centres, and `style` as the
/// target draws it: its width rounded to whole pixels, at least one, its
/// dashes scaled with the path. `None` when `at` scales the two axes
/// apart, which gives a stroke two widths.
pub(crate) fn snapped_stroke(
    path: &BezPath,
    style: &kurbo::Stroke,
    at: kurbo::Affine,
    frame: Option<kurbo::Rect>,
) -> Option<(BezPath, kurbo::Stroke)> {
    let sx = uniform_scale(at)?;
    let n = whole_width(style, sx);
    let device = at * path.clone();
    let from = device_box(frame, &device, at);
    let to = kurbo::Rect::new(
        band_centre(from.x0, n),
        band_centre(from.y0, n),
        band_centre(from.x1, n),
        band_centre(from.y1, n),
    );
    Some((fit_box(device, from, to), target_style(style, sx, n)))
}

/// `device` mapped on each axis so `from`'s edges land on `to`'s; a box
/// with no extent on an axis is moved along it.
fn fit_box(device: BezPath, from: kurbo::Rect, to: kurbo::Rect) -> BezPath {
    let fit = |lo: f64, hi: f64, a: f64, b: f64| {
        if hi - lo > SAME {
            let k = (b - a) / (hi - lo);
            (k, a - lo * k)
        } else {
            (1.0, a - lo)
        }
    };
    let (kx, ox) = fit(from.x0, from.x1, to.x0, to.x1);
    let (ky, oy) = fit(from.y0, from.y1, to.y0, to.y1);
    kurbo::Affine::new([kx, 0.0, 0.0, ky, ox, oy]) * device
}

/// A rectangle's inset line on the target: `frame` (the path's bounds when
/// `None`) mapped through `at`, each side's band of `n` pixels inside its
/// edge rounded to a whole pixel, traced from the bottom-left corner up the
/// left side as the rectangle's dashes run, and `style` as the target draws
/// it (see [`snapped_stroke`]). `None` when `at` scales the two axes apart.
pub(crate) fn inset_stroke(
    path: &BezPath,
    style: &kurbo::Stroke,
    at: kurbo::Affine,
    frame: Option<kurbo::Rect>,
) -> Option<(BezPath, kurbo::Stroke)> {
    let sx = uniform_scale(at)?;
    let n = whole_width(style, sx);
    let device = at * path.clone();
    let b = device_box(frame, &device, at);
    let low = |e: f64| (e + 0.5).floor() + ((n - 1.0) / 2.0).floor();
    let high = |e: f64| (e + 0.5).floor() + 1.0 - (n / 2.0).floor();
    let (x0, y0, x1, y1) = (low(b.x0), low(b.y0), high(b.x1), high(b.y1));
    let mut line = BezPath::new();
    line.move_to((x0, y1));
    line.line_to((x0, y0));
    line.line_to((x1, y0));
    line.line_to((x1, y1));
    line.close_path();
    Some((line, target_style(style, sx, n)))
}

/// The target box of `frame` mapped through `at`, or of `device`'s bounds
/// when there is no frame.
fn device_box(frame: Option<kurbo::Rect>, device: &BezPath, at: kurbo::Affine) -> kurbo::Rect {
    match frame {
        Some(f) => at.transform_rect_bbox(f),
        None => kurbo::Shape::bounding_box(device),
    }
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

/// `path`, a picture's outline moved out by half the line's width, mapped
/// through `at` onto the target and fitted to the box whose every edge is
/// centred on the frame's edge rounded to a whole pixel and moved out by
/// half the stated width, on a quarter pixel, and `style` as the target
/// draws it (see [`snapped_stroke`]); `None` when `at` scales the two axes
/// apart.
pub(crate) fn outside_stroke(
    path: &BezPath,
    style: &kurbo::Stroke,
    at: kurbo::Affine,
) -> Option<(BezPath, kurbo::Stroke)> {
    let sx = uniform_scale(at)?;
    let n = whole_width(style, sx);
    let half = style.width * sx / 2.0;
    let device = at * path.clone();
    let from = kurbo::Shape::bounding_box(&device);
    // Each edge of the line's box is centred on the frame's edge rounded to
    // a whole pixel and moved out by half the stated width.
    let low = |c: f64| quarter((c + half + 0.5).floor() - half);
    let high = |c: f64| quarter((c - half + 0.5).floor() + half);
    let to = kurbo::Rect::new(low(from.x0), low(from.y0), high(from.x1), high(from.y1));
    Some((fit_box(device, from, to), target_style(style, sx, n)))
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
