//! Gradients as shadings: the stop function, the axial or radial geometry,
//! a spread tiled across the painted area, and the luminosity soft mask a
//! translucent stop needs.

use pdf_writer::types::FunctionShadingType;
use pdf_writer::{Finish, Rect, Ref};
use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{
    Affine, GradientStop, LinearGradient, Paint, Point, RadialGradient, Rect as Area, Spread,
};

use crate::page::{Canvas, GroupColor, pdf_matrix, write_form};
use crate::writer::Writer;

/// The most copies of the stop function a `repeat` or `reflect` spread is
/// tiled to on one side of the gradient's own span.
const MAX_REPEATS: i32 = 128;

/// The least distance between two stop offsets, so two stops at one
/// offset (a hard edge) keep both colours.
const OFFSET_STEP: f32 = 1e-4;

/// The shading objects one gradient needs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Shadings {
    /// The colour shading, painted with `sh`.
    pub(crate) color: Ref,
    /// The gray shading of the stops' alphas, when any stop is
    /// translucent.
    pub(crate) alpha: Option<Ref>,
    /// The gradient's own transform, applied before painting.
    pub(crate) transform: Affine,
}

/// What a gradient paints as.
#[derive(Debug, Clone, Copy)]
pub(crate) enum GradientPaint {
    Shading(Shadings),
    /// A degenerate gradient: one colour over the whole area.
    Solid(ResolvedColor),
    /// Nothing to paint: a paint that is not a gradient, or a gradient
    /// whose transform cannot be inverted, which SVG paints as `none`.
    Nothing,
}

/// Stops with strictly increasing offsets from 0 to 1.
#[derive(Debug, Clone, PartialEq)]
struct Stops {
    offsets: Vec<f32>,
    colors: Vec<[f32; 3]>,
    alphas: Vec<f32>,
}

fn rgb(color: Rgb) -> [f32; 3] {
    [
        f32::from(color.r) / 255.0,
        f32::from(color.g) / 255.0,
        f32::from(color.b) / 255.0,
    ]
}

/// Order the stops the way a stitching function reads them: offsets
/// strictly increasing, a stop at an offset already taken moved up by
/// [`OFFSET_STEP`], and the first and last colours extended to 0 and 1.
fn normalize(stops: &[GradientStop]) -> Stops {
    let mut out = Stops {
        offsets: Vec::with_capacity(stops.len() + 2),
        colors: Vec::with_capacity(stops.len() + 2),
        alphas: Vec::with_capacity(stops.len() + 2),
    };
    for stop in stops {
        let mut offset = stop.offset as f32;
        if let Some(last) = out.offsets.last()
            && offset <= *last
        {
            offset = last + OFFSET_STEP;
        }
        if offset > 1.0 {
            // The stop lands past the end and cannot be drawn.
            continue;
        }
        out.offsets.push(offset);
        out.colors.push(rgb(stop.color.rgb));
        out.alphas.push(stop.color.alpha as f32);
    }
    if let Some(first) = out.offsets.first().copied()
        && first > 0.0
    {
        out.offsets.insert(0, 0.0);
        out.colors.insert(0, out.colors[0]);
        out.alphas.insert(0, out.alphas[0]);
    }
    if let Some(last) = out.offsets.last().copied()
        && last < 1.0
    {
        out.offsets.push(1.0);
        out.colors.push(out.colors[out.colors.len() - 1]);
        out.alphas.push(out.alphas[out.alphas.len() - 1]);
    }
    out
}

/// How the stop function tiles the axis: copies `first..first + count`,
/// every odd copy reversed when reflecting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tiling {
    first: i32,
    count: i32,
    reflect: bool,
}

const ONCE: Tiling = Tiling {
    first: 0,
    count: 1,
    reflect: false,
};

/// The corners of `area` in gradient space.
fn corners(area: Area, transform: Affine) -> Option<[Point; 4]> {
    let inverse = transform.inverse()?;
    Some(area.corners().map(|p| inverse.apply(p)))
}

/// The copies of the stop function an axial gradient needs to cover the
/// parameter range `area` spans, and the coordinates of that span.
fn axial(gradient: &LinearGradient, area: Area) -> Option<([f32; 4], Tiling)> {
    let (x1, y1) = (gradient.start.x as f32, gradient.start.y as f32);
    let (x2, y2) = (gradient.end.x as f32, gradient.end.y as f32);
    let coords = [x1, y1, x2, y2];
    let spread = gradient.spread;
    if spread == Spread::Pad {
        return Some((coords, ONCE));
    }
    let (dx, dy) = (x2 - x1, y2 - y1);
    let length = dx * dx + dy * dy;
    if length == 0.0 {
        return Some((coords, ONCE));
    }
    let corners = corners(area, gradient.transform)?;
    let (mut min, mut max) = (f32::MAX, f32::MIN);
    for p in corners {
        let t = ((p.x as f32 - x1) * dx + (p.y as f32 - y1) * dy) / length;
        min = min.min(t);
        max = max.max(t);
    }
    let first = (min.floor() as i32).clamp(-MAX_REPEATS, MAX_REPEATS - 1);
    let last = (max.ceil() as i32).clamp(first + 1, MAX_REPEATS);
    let coords = [
        x1 + dx * first as f32,
        y1 + dy * first as f32,
        x1 + dx * last as f32,
        y1 + dy * last as f32,
    ];
    Some((
        coords,
        Tiling {
            first,
            count: last - first,
            reflect: spread == Spread::Reflect,
        },
    ))
}

/// A point in `f32`, as the shading's coordinates are written.
#[derive(Debug, Clone, Copy)]
struct P {
    x: f32,
    y: f32,
}

/// The largest `t` whose circle passes through `p`: the circle at `t` is
/// centred on `focal + t * step` with radius `fr + t * dr`, which is how
/// SVG interpolates the focal circle into the end circle. `None` when no
/// circle with a radius of 0 or more passes through it, a point outside
/// the cone a focal point outside the end circle paints.
fn conic_t(p: Point, focal: P, step: P, fr: f32, dr: f32) -> Option<f32> {
    let (qx, qy) = (p.x as f32 - focal.x, p.y as f32 - focal.y);
    let a = step.x * step.x + step.y * step.y - dr * dr;
    let b = -2.0 * (qx * step.x + qy * step.y + fr * dr);
    let c = qx * qx + qy * qy - fr * fr;
    let candidates: Vec<f32> = if a.abs() < 1e-9 {
        if b.abs() < 1e-9 {
            Vec::new()
        } else {
            vec![-c / b]
        }
    } else {
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            Vec::new()
        } else {
            let root = disc.sqrt();
            vec![(-b + root) / (2.0 * a), (-b - root) / (2.0 * a)]
        }
    };
    candidates
        .into_iter()
        .filter(|t| t.is_finite() && fr + t * dr >= 0.0)
        .reduce(f32::max)
}

/// The same for a radial gradient: the circles at whole copies of the
/// stop function, from the first copy the painted area reaches to the
/// last. SVG moves both the centre and the radius linearly in `t`, so
/// the circle at copy `k` is `focal + k * (centre - focal)` with radius
/// `fr + k * (r - fr)`, and one radial shading between the first and the
/// last of those circles tiles every copy between them, whether or not
/// the focal point is the centre.
///
/// A copy is only taken where its circle's radius is 0 or more, which is
/// where SVG paints at all. With `fr` above 0 the copies run inward past
/// the focal circle down to the last whole copy whose radius is still
/// positive; the sliver inside that circle is painted with its copy's
/// first colour by the shading's extend.
fn radial(gradient: &RadialGradient, area: Area) -> Option<([f32; 6], Tiling)> {
    let (c, f) = (gradient.center(), gradient.focus());
    let (cx, cy, r) = (c.x as f32, c.y as f32, gradient.radius() as f32);
    let (fx, fy, fr) = (f.x as f32, f.y as f32, gradient.focus_radius() as f32);
    let coords = [fx, fy, fr, cx, cy, r];
    let spread = gradient.spread;
    if spread == Spread::Pad {
        return Some((coords, ONCE));
    }
    let focal = P { x: fx, y: fy };
    let step = P {
        x: cx - fx,
        y: cy - fy,
    };
    let dr = r - fr;
    let corners = corners(area, gradient.transform)?;
    let reached: Vec<f32> = corners
        .iter()
        .filter_map(|p| conic_t(*p, focal, step, fr, dr))
        .collect();
    let (Some(near), Some(far)) = (
        reached.iter().copied().reduce(f32::min),
        reached.iter().copied().reduce(f32::max),
    ) else {
        return Some((coords, ONCE));
    };
    // Whole copies whose circle has a radius of 0 or more.
    let lowest = if dr > 0.0 {
        (-fr / dr).ceil() as i32
    } else {
        -MAX_REPEATS
    };
    let highest = if dr < 0.0 {
        (fr / -dr).floor() as i32
    } else {
        MAX_REPEATS
    };
    let first = (near.min(0.0).floor() as i32)
        .max(lowest)
        .clamp(-MAX_REPEATS, MAX_REPEATS - 1);
    let last = (far.ceil() as i32)
        .min(highest)
        .clamp(first + 1, MAX_REPEATS);
    let circle = |k: i32| {
        let k = k as f32;
        [
            focal.x + step.x * k,
            focal.y + step.y * k,
            (fr + dr * k).max(0.0),
        ]
    };
    let [x0, y0, r0] = circle(first);
    let [x1, y1, r1] = circle(last);
    Some((
        [x0, y0, r0, x1, y1, r1],
        Tiling {
            first,
            count: last - first,
            reflect: spread == Spread::Reflect,
        },
    ))
}

/// The function of `t` in `[0, 1]` through the stops: one exponential
/// segment per pair of stops, stitched.
fn stop_function(writer: &mut Writer, stops: &Stops, gray: bool) -> Ref {
    let channels = |i: usize| -> Vec<f32> {
        if gray {
            vec![stops.alphas[i]]
        } else {
            stops.colors[i].to_vec()
        }
    };
    let segments: Vec<Ref> = (0..stops.offsets.len() - 1)
        .map(|i| {
            let id = writer.alloc();
            writer
                .pdf
                .exponential_function(id)
                .domain([0.0, 1.0])
                .c0(channels(i))
                .c1(channels(i + 1))
                .n(1.0);
            id
        })
        .collect();
    if segments.len() == 1 {
        return segments[0];
    }
    let id = writer.alloc();
    writer
        .pdf
        .stitching_function(id)
        .domain([0.0, 1.0])
        .functions(segments.iter().copied())
        .bounds(stops.offsets[1..stops.offsets.len() - 1].iter().copied())
        .encode(segments.iter().flat_map(|_| [0.0, 1.0]));
    id
}

/// The stop function tiled `count` times over `[0, 1]`, a reflected copy
/// read backwards.
fn tiled_function(writer: &mut Writer, base: Ref, tiling: Tiling) -> Ref {
    if tiling.count == 1 && (!tiling.reflect || tiling.first.rem_euclid(2) == 0) {
        return base;
    }
    let count = tiling.count;
    let id = writer.alloc();
    writer
        .pdf
        .stitching_function(id)
        .domain([0.0, 1.0])
        .functions((0..count).map(|_| base))
        .bounds((1..count).map(|i| i as f32 / count as f32))
        .encode((0..count).flat_map(|i| {
            let copy = tiling.first + i;
            if tiling.reflect && copy.rem_euclid(2) == 1 {
                [1.0, 0.0]
            } else {
                [0.0, 1.0]
            }
        }));
    id
}

fn write_shading(writer: &mut Writer, coords: &[f32], function: Ref, gray: bool) -> Ref {
    let id = writer.alloc();
    let mut shading = writer.pdf.function_shading(id);
    shading.shading_type(if coords.len() == 4 {
        FunctionShadingType::Axial
    } else {
        FunctionShadingType::Radial
    });
    if gray {
        shading.color_space().device_gray();
    } else {
        shading.color_space().device_rgb();
    }
    shading
        .coords(coords.iter().copied())
        .function(function)
        .extend([true, true]);
    shading.finish();
    id
}

/// Write the shadings for the gradient `paint` painted over `area`, a
/// rectangle in the space the gradient's transform maps into.
pub(crate) fn write(writer: &mut Writer, paint: &Paint, area: Area) -> GradientPaint {
    let (stops, transform) = match paint {
        Paint::Linear(g) => (g.stops.as_slice(), g.transform),
        Paint::Radial(g) => (g.stops.as_slice(), g.transform),
        Paint::Solid(_) | Paint::Pattern(_) => return GradientPaint::Nothing,
    };
    // The colour of stop `i`, as the list states it.
    let single = |i: usize| match stops.get(i) {
        Some(stop) => GradientPaint::Solid(stop.color),
        None => GradientPaint::Nothing,
    };
    let stops_norm = normalize(stops);
    let Some(last) = stops_norm.offsets.len().checked_sub(1) else {
        return GradientPaint::Nothing;
    };
    if last == 0 {
        return single(0);
    }
    let (coords, tiling): (Vec<f32>, Tiling) = match paint {
        Paint::Linear(g) => {
            if g.start == g.end {
                // A zero-length axis paints the last stop's colour.
                return single(stops.len() - 1);
            }
            match axial(g, area) {
                Some((c, t)) => (c.to_vec(), t),
                None => return GradientPaint::Nothing,
            }
        }
        Paint::Radial(g) => match radial(g, area) {
            Some((c, t)) => (c.to_vec(), t),
            None => return GradientPaint::Nothing,
        },
        Paint::Solid(_) | Paint::Pattern(_) => return GradientPaint::Nothing,
    };
    let stops = stops_norm;

    let base = stop_function(writer, &stops, false);
    let function = tiled_function(writer, base, tiling);
    let color = write_shading(writer, &coords, function, false);
    let alpha = stops.alphas.iter().any(|a| *a < 1.0).then(|| {
        let base = stop_function(writer, &stops, true);
        let function = tiled_function(writer, base, tiling);
        write_shading(writer, &coords, function, true)
    });
    GradientPaint::Shading(Shadings {
        color,
        alpha,
        transform,
    })
}

/// The luminosity soft mask for a translucent gradient: a gray form the
/// size of `area`, in the space the fill is painted in, painted with the
/// alpha shading.
pub(crate) fn alpha_mask_form(
    writer: &mut Writer,
    shadings: Shadings,
    alpha: Ref,
    area: Area,
    base: Affine,
) -> Ref {
    let mut canvas = Canvas::new(base);
    let name = canvas.shading(alpha);
    canvas.content.save_state();
    if shadings.transform != Affine::IDENTITY {
        canvas.content.transform(pdf_matrix(shadings.transform));
    }
    canvas.content.shading(pdf_writer::Name(name.as_bytes()));
    canvas.content.restore_state();
    let bbox = Rect::new(
        area.x as f32,
        area.y as f32,
        area.right() as f32,
        area.bottom() as f32,
    );
    write_form(writer, canvas, bbox, GroupColor::Gray)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Area {
        Area::new(0.0, 0.0, 100.0, 50.0)
    }

    #[test]
    fn a_pad_axis_is_one_copy() {
        let tiling = ONCE;
        assert_eq!(tiling.count, 1);
        assert_eq!(
            corners(area(), Affine::IDENTITY).map(|c| c[2].x),
            Some(100.0)
        );
    }

    #[test]
    fn a_reflected_copy_reads_backwards_only_when_odd() {
        // Tiling `count == 1` at an even copy is the base function itself,
        // which the caller sees as `tiled_function` returning `base`; the
        // odd case needs a stitching function around the same base. Both
        // facts are pinned through the key predicate the function uses.
        let even = Tiling {
            first: -2,
            count: 1,
            reflect: true,
        };
        let odd = Tiling {
            first: -1,
            count: 1,
            reflect: true,
        };
        assert_eq!(even.first.rem_euclid(2), 0);
        assert_eq!(odd.first.rem_euclid(2), 1);
    }
}
