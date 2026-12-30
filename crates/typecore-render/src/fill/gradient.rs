//! Gradient fills as display list paints: linear and circular gradients laid
//! over the painted element's box, and one laid upright in a turned frame.
//!
//! SlideGlance 1 wrote these in SVG's `objectBoundingBox` units. A display
//! list paint is in user space, so the same gradient is stated in the unit
//! square with the map from that square onto the element's box in its
//! `transform` ([`bbox_map`]), which draws exactly what SVG drew.

use std::f64::consts::PI;

use typecore_draw::{
    Affine, DrawError, LinearGradient, Paint, Point, RadialGradient, Rect, Spread, Stops,
};

use super::rect_path::rect_path_pattern;
use super::stops::gradient_stops;
use crate::spec::fill::RelRect;
use crate::spec::{GradientKind, GradientSpec};
use crate::transform::{counter_rotation, covering_box};

/// One point in pixels, the margin PowerPoint keeps between a path
/// gradient's start and its end circle.
pub const POINT_PX: f64 = 4.0 / 3.0;

/// The map from the unit square onto `bbox`, as SVG's `objectBoundingBox`
/// units place a paint.
pub fn bbox_map(bbox: Rect) -> Affine {
    Affine::translate(bbox.x, bbox.y).then(Affine::scale(bbox.width, bbox.height))
}

/// A box by its left and top, its width and its height.
pub type Area = (f64, f64, f64, f64);

/// The radius of a path gradient's end circle over a box `w` by `h`, the
/// gradient starting `dx`, `dy` from the box's centre.
///
/// Measured in PowerPoint (the radial shading its PDF states): the end
/// circle is centred on the box and is a true circle whatever the box's
/// shape. It circumscribes the box, and when the start lies on or beyond
/// that circle it grows to reach one point past the start on each axis, so
/// the start always lies inside it: a square box starting at its corner has
/// `hypot(|dx| + 1pt, |dy| + 1pt)`, and one starting a quarter of the way in
/// has the half diagonal.
pub fn end_radius(w: f64, h: f64, dx: f64, dy: f64, margin: f64) -> f64 {
    libm::hypot(w / 2.0, h / 2.0).max(libm::hypot(dx.abs() + margin, dy.abs() + margin))
}

/// The centre and the radius of the end circle of `fill`'s circular gradient, which ends on a box `w`
/// by `h` at `x`, `y` ([`end_box`]) and starts at `focus`.
///
/// A fill's is centred on the box ([`end_radius`]). An `a:fillOverlay`'s is the circle round the box
/// wherever the gradient starts: from a start outside it, the run through the box's centre is as
/// long as the way to the circle's far side (PowerPoint 16.114,
/// `testing/powerpoint-probes/overlay-blends`). A gradient's start has to lie inside its end circle,
/// so there the circle is the smallest that holds the start and meets that far side.
fn end_circle(
    fill: &GradientSpec,
    (x, y, w, h): Area,
    focus: (f64, f64),
    margin: f64,
) -> ((f64, f64), f64) {
    let middle = (x + w / 2.0, y + h / 2.0);
    let (dx, dy) = (focus.0 - middle.0, focus.1 - middle.1);
    if !fill.overlays {
        return (middle, end_radius(w, h, dx, dy, margin));
    }
    let round = libm::hypot(w, h) / 2.0;
    let off = libm::hypot(dx, dy);
    let radius = f64::midpoint(round, off) + margin;
    if radius <= round {
        return (middle, round);
    }
    let toward = (radius - round) / off;
    ((middle.0 + dx * toward, middle.1 + dy * toward), radius)
}

/// The box a rectangular path gradient runs out from over a box at `x`, `y`, `w` by `h`.
pub(crate) fn start_box(fill: &GradientSpec, (x, y, w, h): Area) -> (f64, f64, f64, f64) {
    if let Some(start) = &fill.start {
        return (
            x + start.left * w,
            y + start.top * h,
            x + (1.0 - start.right) * w,
            y + (1.0 - start.bottom) * h,
        );
    }
    let (cx, cy) = fill.center.unwrap_or((0.5, 0.5));
    let (fx, fy) = (x + cx * w, y + cy * h);
    (fx, fy, fx, fy)
}

/// The box a path gradient over the box at `x`, `y`, `w` by `h` ends on: the tile its `a:tileRect` makes
/// of that box, larger than it where the insets are under nothing. Where the gradient starts is stated of
/// the box itself.
///
/// PowerPoint 16.114 draws a path gradient once, whatever `@flip` says, and past its end the last stop: a
/// circle that starts at a corner of the box, over a tile that holds the box in one quarter, reaches the
/// corner across (`testing/powerpoint-probes/overlay-blends`, `tile-runs`).
pub(crate) fn end_box(fill: &GradientSpec, (x, y, w, h): Area) -> Area {
    let tile = fill.tile_rect.as_deref().copied().unwrap_or_default();
    let (across, down) = (1.0 - tile.left - tile.right, 1.0 - tile.top - tile.bottom);
    if across <= 0.0 || down <= 0.0 {
        return (x, y, w, h);
    }
    (x + tile.left * w, y + tile.top * h, across * w, down * h)
}

/// Where a linear gradient laid over the box at `x`, `y`, `width` by
/// `height` starts and ends: on the line through the box's centre along the
/// gradient's direction, at the box's corner first along it and its corner
/// last along it. PowerPoint lays a shape's gradient and a text line's
/// gradient by this one rule (measured in PowerPoint 16.113 for Mac on
/// shapes at 30, 60 and 135 degrees, scaled and unscaled).
///
/// Unscaled, the direction is the angle on the page. Scaled, the angle is
/// laid in the box's unit square, so the bands of one colour run along the
/// square's lines stretched with the box, and the direction is the one
/// across those bands: the angle's cosine and sine each divided by the
/// box's side along it.
pub fn linear_ends(
    fill: &GradientSpec,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> ((f64, f64), (f64, f64)) {
    let angle = fill.angle * PI / 180.0;
    let (cos, sin) = (libm::cos(angle), libm::sin(angle));
    let (mut dx, mut dy) = (cos, sin);
    if fill.scaled && width > 0.0 && height > 0.0 {
        let (sx, sy) = (cos / width, sin / height);
        let length = libm::hypot(sx, sy);
        if length > 0.0 {
            dx = sx / length;
            dy = sy / length;
        }
    }
    let half = f64::midpoint(width * dx.abs(), height * dy.abs());
    let (cx, cy) = (x + width / 2.0, y + height / 2.0);
    (
        (cx - dx * half, cy - dy * half),
        (cx + dx * half, cy + dy * half),
    )
}

/// [`linear_ends`] stated in the unit square of a `w` by `h` box, as a
/// gradient laid in the element's unit square reads its ends: there the
/// bands lie perpendicular to the gradient in the unit square, before the
/// stretch to the box, so the ends are those of the gradient's rate of
/// change in that square, not the page's ends divided by the box.
pub fn unit_ends(fill: &GradientSpec, w: f64, h: f64) -> ((f64, f64), (f64, f64)) {
    let angle = fill.angle * PI / 180.0;
    let (cos, sin) = (libm::cos(angle), libm::sin(angle));
    // How fast the gradient runs across the unit square, from 0 at its
    // first corner to 1 at its last.
    let (gx, gy) = if fill.scaled {
        let span = cos.abs() + sin.abs();
        (cos / span, sin / span)
    } else {
        let span = w * cos.abs() + h * sin.abs();
        (w * cos / span, h * sin / span)
    };
    let rate = gx * gx + gy * gy;
    let (hx, hy) = (gx / rate / 2.0, gy / rate / 2.0);
    ((0.5 - hx, 0.5 - hy), (0.5 + hx, 0.5 + hy))
}

/// `fraction` rounded to a millionth, as SlideGlance 1 wrote a percentage
/// to the ten-thousandth so a float's last digit did not reach the markup.
fn rounded(fraction: f64) -> f64 {
    (fraction * 1_000_000.0).round() / 1_000_000.0
}

fn point(p: (f64, f64)) -> Point {
    Point::new(p.0, p.1)
}

fn linear(
    start: (f64, f64),
    end: (f64, f64),
    stops: Stops,
    spread: Spread,
    transform: Affine,
) -> Paint {
    Paint::Linear(Box::new(LinearGradient {
        start: point(start),
        end: point(end),
        stops,
        spread,
        transform,
    }))
}

/// `fill`'s gradient laid over the painted element's tight box `bbox`.
/// `size` is the shape's box in pixels where the caller knows it, which a
/// path gradient needs to stay a circle on a box that is not square and
/// which holds an unscaled angle on the page; without it the box is taken
/// as square. `None` where the gradient paints nothing: no stops, or a box
/// with no area, over which SVG drew no gradient.
pub fn gradient_paint(
    fill: &GradientSpec,
    bbox: Rect,
    size: Option<(f64, f64)>,
) -> Result<Option<Paint>, DrawError> {
    let Some(stops) = gradient_stops(fill)? else {
        return Ok(None);
    };
    let known = size.filter(|&(w, h)| w > 0.0 && h > 0.0);
    if let (GradientKind::Rectangle | GradientKind::Shape, Some((w, h))) = (fill.kind, known) {
        let area = (0.0, 0.0, w, h);
        let (end, start) = (end_box(fill, area), start_box(fill, area));
        return rect_path_pattern(&stops, area, end, start, Affine::IDENTITY).map(Some);
    }
    if !bbox.has_area() {
        return Ok(None);
    }
    let unit = bbox_map(bbox);
    if fill.kind.is_path() {
        // Laid in a space whose unit is the box's width on both axes, so the
        // circle stays round, then stretched back to the box by the
        // height's share of the width.
        let (w, h, margin) = match known {
            Some((w, h)) => (w, h, POINT_PX),
            None => (1.0, 1.0, 0.0),
        };
        let aspect = h / w;
        let (fx, fy) = fill.center.unwrap_or((0.5, 0.5));
        let ((cx, cy), r) = end_circle(
            fill,
            end_box(fill, (0.0, 0.0, w, h)),
            (fx * w, fy * h),
            margin,
        );
        let stretch = if (aspect - 1.0).abs() < 1e-12 {
            Affine::IDENTITY
        } else {
            Affine::scale(1.0, 1.0 / aspect)
        };
        let mut g = RadialGradient::new(
            Point::new(cx / w, cy / w),
            r / w,
            Point::new(fx, fy * aspect),
            0.0,
            stops,
        )?;
        g.transform = unit.then(stretch);
        return Ok(Some(Paint::Radial(Box::new(g))));
    }
    let (w, h) = known.unwrap_or((1.0, 1.0));
    let ((x1, y1), (x2, y2)) = unit_ends(fill, w, h);
    Ok(Some(linear(
        (rounded(x1), rounded(y1)),
        (rounded(x2), rounded(y2)),
        stops,
        Spread::Pad,
        unit,
    )))
}

/// A linear gradient with an `a:tileRect`: the gradient runs across the
/// tile and is mirrored back and forth beyond it over the whole box,
/// whatever `@flip` says. PowerPoint 16.113.4 drew a 45 degree red to blue
/// gradient on the top left quarter of a 160 by 100 px box as red at the
/// box's top left corner, blue half way along the diagonal and red again at
/// the bottom right, alike under `@flip` none, x, y and xy
/// (the feature document's `fills/rotation`, the bottom rows).
/// `upright` is the turned frame a `rotWithShape="0"` gradient is laid
/// against.
pub fn reflected_linear(
    fill: &GradientSpec,
    tile: RelRect,
    upright: Option<(f64, f64, f64)>,
    size: Option<(f64, f64)>,
    bbox: Rect,
) -> Result<Option<Paint>, DrawError> {
    let Some(stops) = gradient_stops(fill)? else {
        return Ok(None);
    };
    let span = |near: f64, far: f64| {
        let extent = 1.0 - near - far;
        if extent > 0.0 {
            (near, extent)
        } else {
            (0.0, 1.0)
        }
    };
    let (tx, tw) = span(tile.left, tile.right);
    let (ty, th) = span(tile.top, tile.bottom);
    if let Some((rotation, frame_w, frame_h)) = upright {
        let (x, y, width, height) = covering_box(rotation, frame_w, frame_h);
        let (start, end) = linear_ends(
            fill,
            x + tx * width,
            y + ty * height,
            tw * width,
            th * height,
        );
        return Ok(Some(linear(
            start,
            end,
            stops,
            Spread::Reflect,
            counter_rotation(rotation, frame_w, frame_h),
        )));
    }
    if !bbox.has_area() {
        return Ok(None);
    }
    let (w, h) = size
        .filter(|&(w, h)| w > 0.0 && h > 0.0)
        .unwrap_or((1.0, 1.0));
    // The tile's own unit-square ends, carried into the box's.
    let ((x1, y1), (x2, y2)) = unit_ends(fill, tw * w, th * h);
    Ok(Some(linear(
        (rounded(tx + x1 * tw), rounded(ty + y1 * th)),
        (rounded(tx + x2 * tw), rounded(ty + y2 * th)),
        stops,
        Spread::Reflect,
        bbox_map(bbox),
    )))
}

/// The gradient of a shape that states `rotWithShape="0"`, drawn in the
/// page's orientation inside a frame `w` by `h` turned by `rotation`
/// degrees: laid over the box that covers the turned frame, in the frame's
/// own units, and turned back about the frame's centre.
pub fn upright_gradient(
    fill: &GradientSpec,
    rotation: f64,
    frame_w: f64,
    frame_h: f64,
) -> Result<Option<Paint>, DrawError> {
    let Some(stops) = gradient_stops(fill)? else {
        return Ok(None);
    };
    let (x, y, width, height) = covering_box(rotation, frame_w, frame_h);
    let turn = counter_rotation(rotation, frame_w, frame_h);
    Ok(Some(match fill.kind {
        GradientKind::Rectangle | GradientKind::Shape => {
            let area = (x, y, width, height);
            let (end, start) = (end_box(fill, area), start_box(fill, area));
            rect_path_pattern(&stops, area, end, start, turn)?
        }
        GradientKind::Circle => {
            let (cx, cy) = fill.center.unwrap_or((0.5, 0.5));
            let focus = (x + cx * width, y + cy * height);
            let end = end_box(fill, (x, y, width, height));
            let (centre, r) = end_circle(fill, end, focus, POINT_PX);
            let mut g = RadialGradient::new(
                Point::new(centre.0, centre.1),
                r,
                Point::new(focus.0, focus.1),
                0.0,
                stops,
            )?;
            g.transform = turn;
            Paint::Radial(Box::new(g))
        }
        GradientKind::Linear => {
            let (start, end) = linear_ends(fill, x, y, width, height);
            linear(start, end, stops, Spread::Pad, turn)
        }
    }))
}

#[cfg(test)]
mod tests;
