//! Gradient fills as display list paints: linear and circular gradients laid
//! over the painted element's box, a tiled gradient's pattern, and one laid
//! upright in a turned frame.
//!
//! SlideGlance 1 wrote these in SVG's `objectBoundingBox` units. A display
//! list paint is in user space, so the same gradient is stated in the unit
//! square with the map from that square onto the element's box in its
//! `transform` ([`bbox_map`]), which draws exactly what SVG drew.

use std::f64::consts::PI;

use slideglance_draw::{
    Affine, DrawError, Fill, FillRule, Group, Item, LinearGradient, Paint, Path, PathItem, Pattern,
    Point, RadialGradient, Rect, Spread, Stops,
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

/// Where a linear gradient laid over the box at `x`, `y`, `width` by
/// `height` starts and ends: on the line through the box's centre along the
/// gradient's direction, at the box's corner first along it and its corner
/// last along it. PowerPoint lays a shape's gradient and a text line's
/// gradient by this one rule (measured in PowerPoint 16.113 for Mac on
/// shapes at 30, 60 and 135 degrees, scaled and unscaled).
///
/// Unscaled, the direction is the angle on the slide. Scaled, the angle is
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
/// change in that square, not the slide's ends divided by the box.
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
/// which holds an unscaled angle on the slide; without it the box is taken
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
        let (cx, cy) = fill.center.unwrap_or((0.5, 0.5));
        let start = (cx * w, cy * h);
        return rect_path_pattern(
            &stops,
            (0.0, 0.0, w, h),
            (start.0, start.1, start.0, start.1),
            Affine::IDENTITY,
        )
        .map(Some);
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
        let r = end_radius(w, h, (fx - 0.5) * w, (fy - 0.5) * h, margin) / w;
        let stretch = if (aspect - 1.0).abs() < 1e-12 {
            Affine::IDENTITY
        } else {
            Affine::scale(1.0, 1.0 / aspect)
        };
        let mut g = RadialGradient::new(
            Point::new(0.5, 0.5 * aspect),
            r,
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
/// (the feature deck's `fills/rotation`, the bottom rows).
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

/// `a:tileRect` on a path gradient: the gradient over one tile of the box,
/// the tile repeated across the box, and under `@flip` each copy mirrored
/// against the one before it.
///
/// The pattern is stated in the box's unit square: it starts at the tile's
/// left and top insets and is one tile wide and high, or two under a flip
/// along that axis, with the mirrored copy beside the first. The gradient
/// is drawn on each copy's rectangle laid over that rectangle's own box,
/// so the mirror turns the gradient with the rectangle. A tile with no
/// width or height is the whole box. `frame` is the turned frame an upright
/// gradient (`rotWithShape="0"`) is laid against, whose counter-turn
/// SlideGlance 1 wrote as the pattern's transform inside the unit square.
pub fn tiled_gradient(
    fill: &GradientSpec,
    frame: Option<(f64, f64, f64)>,
    bbox: Rect,
) -> Result<Option<Paint>, DrawError> {
    let tile = fill.tile_rect.unwrap_or_default();
    let (mut left, mut top) = (tile.left, tile.top);
    let mut width = 1.0 - tile.left - tile.right;
    let mut height = 1.0 - tile.top - tile.bottom;
    if width <= 0.0 || height <= 0.0 {
        left = 0.0;
        top = 0.0;
        width = 1.0;
        height = 1.0;
    }
    if !bbox.has_area() {
        return Ok(None);
    }
    let copy_box = Rect::new(0.0, 0.0, width, height);
    let Some(gradient) = gradient_paint(fill, copy_box, None)? else {
        return Ok(None);
    };
    let (across, down) = (fill.flip.x, fill.flip.y);
    let copy = |transform: Affine| -> Result<Item, DrawError> {
        let rect = Item::Path(PathItem::filled(
            Path::rect(copy_box)?,
            Fill {
                paint: gradient.clone(),
                rule: FillRule::NonZero,
            },
        ));
        Ok(if transform == Affine::IDENTITY {
            rect
        } else {
            let mut group = Group::new(vec![rect]);
            group.transform = transform;
            Item::Group(group)
        })
    };
    let mut copies = vec![copy(Affine::IDENTITY)?];
    if across {
        copies.push(copy(Affine::new([-1.0, 0.0, 0.0, 1.0, 2.0 * width, 0.0]))?);
    }
    if down {
        copies.push(copy(Affine::new([1.0, 0.0, 0.0, -1.0, 0.0, 2.0 * height]))?);
    }
    if across && down {
        copies.push(copy(Affine::new([
            -1.0,
            0.0,
            0.0,
            -1.0,
            2.0 * width,
            2.0 * height,
        ]))?);
    }
    let turn = frame.map_or(Affine::IDENTITY, |(rotation, w, h)| {
        counter_rotation(rotation, w, h)
    });
    let pattern = Pattern::new(
        Rect::new(
            left,
            top,
            if across { 2.0 * width } else { width },
            if down { 2.0 * height } else { height },
        ),
        bbox_map(bbox).then(turn),
        copies,
    )?;
    Ok(Some(Paint::Pattern(Box::new(pattern))))
}

/// The gradient of a shape that states `rotWithShape="0"`, drawn in the
/// slide's orientation inside a frame `w` by `h` turned by `rotation`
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
    let (cx, cy) = fill.center.unwrap_or((0.5, 0.5));
    Ok(Some(match fill.kind {
        GradientKind::Rectangle | GradientKind::Shape => {
            let start = (x + cx * width, y + cy * height);
            rect_path_pattern(
                &stops,
                (x, y, width, height),
                (start.0, start.1, start.0, start.1),
                turn,
            )?
        }
        GradientKind::Circle => {
            let r = end_radius(
                width,
                height,
                (cx - 0.5) * width,
                (cy - 0.5) * height,
                POINT_PX,
            );
            let mut g = RadialGradient::new(
                Point::new(x + width / 2.0, y + height / 2.0),
                r,
                Point::new(x + cx * width, y + cy * height),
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
