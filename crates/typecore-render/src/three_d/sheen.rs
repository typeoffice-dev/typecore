//! A projected face's colour across it: under perspective the eye's
//! direction changes from point to point and moves the specular light, so
//! the face is drawn with a gradient along the direction its lit colour
//! changes fastest.

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{
    Affine, DrawError, Fill, FillRule, GradientStop, Item, LinearGradient, Paint, Path, PathItem,
    Point, Spread, Stops,
};

use super::camera::Projection;
use super::light::Lighting;
use super::surface_shade;
use crate::polygons::Polygon;

/// What drawing the colour across a projected face needs.
pub(crate) struct Face<'a> {
    pub polygons: &'a [Polygon],
    pub projection: &'a Projection,
    pub lighting: &'a Lighting,
    pub front: bool,
    pub plane: f64,
    pub width: f64,
    pub height: f64,
}

/// How many points across each side of the face's box the colour is
/// sampled at.
const SHEEN_GRID: usize = 9;
/// How many stops the face's gradient has.
const SHEEN_STOPS: usize = 8;

/// A sample: where it lands on the slide, its lit channels and its
/// opacity.
type Sample = ((f64, f64), [f64; 3], f64);

/// The face's lit colour at a grid of points over its box. Empty for a
/// face with no outline.
fn sheen_samples(face: &Face<'_>, colour: ResolvedColor) -> Vec<Sample> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y) in face.polygons.iter().flatten() {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    if x0 > x1 || y0 > y1 {
        return Vec::new();
    }
    let (cx, cy) = (face.width / 2.0, face.height / 2.0);
    let step = |k: usize| k as f64 / (SHEEN_GRID - 1) as f64;
    let mut samples = Vec::new();
    for i in 0..SHEEN_GRID {
        for j in 0..SHEEN_GRID {
            let p = [
                x0 + (x1 - x0) * step(i) - cx,
                y0 + (y1 - y0) * step(j) - cy,
                face.plane,
            ];
            let shade = surface_shade(face.lighting, face.front, face.projection.view_at(p));
            let lit = shade.apply(colour);
            let (sx, sy) = face.projection.project(p);
            samples.push((
                (sx + cx, sy + cy),
                [lit.rgb.r, lit.rgb.g, lit.rgb.b].map(f64::from),
                lit.alpha,
            ));
        }
    }
    samples
}

/// The mean slide point of `samples` and the unit direction their
/// brightness grows fastest along, from a least-squares plane through the
/// channel sums; `None` when they do not change along any direction.
fn steepest(samples: &[Sample]) -> Option<(f64, f64, f64, f64)> {
    let count = samples.len() as f64;
    let (mx, my, mv) = samples.iter().fold((0.0, 0.0, 0.0), |acc, s| {
        (
            acc.0 + s.0.0,
            acc.1 + s.0.1,
            acc.2 + s.1.iter().sum::<f64>(),
        )
    });
    let (mx, my, mv) = (mx / count, my / count, mv / count);
    let (mut sxx, mut sxy, mut syy, mut sxv, mut syv) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for s in samples {
        let (dx, dy, dv) = (s.0.0 - mx, s.0.1 - my, s.1.iter().sum::<f64>() - mv);
        sxx += dx * dx;
        sxy += dx * dy;
        syy += dy * dy;
        sxv += dx * dv;
        syv += dy * dv;
    }
    let det = sxx.mul_add(syy, -(sxy * sxy));
    if det.abs() <= f64::EPSILON {
        return None;
    }
    let (gx, gy) = ((sxv * syy - syv * sxy) / det, (syv * sxx - sxv * sxy) / det);
    let len = libm::hypot(gx, gy);
    if len <= f64::EPSILON {
        return None;
    }
    Some((mx, my, gx / len, gy / len))
}

/// The face in its lit colour point by point, as `path` (the projected
/// face) filled with a linear gradient along the direction the colour
/// changes fastest; `None` when it changes by less than a level. Each
/// stop carries the face's opacity there, so a translucent face drawn as
/// its sheen alone is one surface over the slide.
/// PowerPoint shaded a `perspectiveContrastingLeftFacing` face under
/// `flat` from light at its near corner to its own colour at the far one.
pub(crate) fn face_sheen(
    face: &Face<'_>,
    colour: ResolvedColor,
    path: &Path,
) -> Result<Option<Item>, DrawError> {
    let samples = sheen_samples(face, colour);
    if samples.is_empty() {
        return Ok(None);
    }
    let spread = (0..3)
        .map(|c| {
            let (lo, hi) = samples.iter().fold((f64::MAX, f64::MIN), |(lo, hi), s| {
                (lo.min(s.1[c]), hi.max(s.1[c]))
            });
            hi - lo
        })
        .fold(0.0, f64::max);
    if spread < 1.5 {
        return Ok(None);
    }
    let Some((mx, my, ux, uy)) = steepest(&samples) else {
        return Ok(None);
    };
    let along = |p: (f64, f64)| (p.0 - mx) * ux + (p.1 - my) * uy;
    let (t0, t1) = samples.iter().fold((f64::MAX, f64::MIN), |(lo, hi), s| {
        (lo.min(along(s.0)), hi.max(along(s.0)))
    });
    if t1 - t0 <= f64::EPSILON {
        return Ok(None);
    }
    // Each stop: the mean colour of the samples nearest it along the
    // direction.
    let mut sums = [[0.0_f64; 5]; SHEEN_STOPS];
    for s in &samples {
        let k = (((along(s.0) - t0) / (t1 - t0)) * SHEEN_STOPS as f64)
            .floor()
            .clamp(0.0, (SHEEN_STOPS - 1) as f64) as usize;
        let sum = &mut sums[k];
        for (total, channel) in sum.iter_mut().zip(s.1) {
            *total += channel;
        }
        sum[3] += 1.0;
        sum[4] += s.2;
    }
    let mut stops = Vec::new();
    for (k, sum) in sums.iter().enumerate() {
        if sum[3] == 0.0 {
            continue;
        }
        let channel = |c: usize| (sum[c] / sum[3]).round().clamp(0.0, 255.0) as u8;
        stops.push(GradientStop {
            offset: (k as f64 + 0.5) / SHEEN_STOPS as f64,
            // The fill's own alpha times a translucent material's opacity
            // there: SVG's `fill-opacity` over the gradient.
            color: ResolvedColor::new(
                Rgb::new(channel(0), channel(1), channel(2)),
                (sum[4] / sum[3]).clamp(0.0, 1.0),
            ),
        });
    }
    let paint = Paint::Linear(Box::new(LinearGradient {
        start: Point::new(mx + ux * t0, my + uy * t0),
        end: Point::new(mx + ux * t1, my + uy * t1),
        stops: Stops::new(stops)?,
        spread: Spread::Pad,
        transform: Affine::IDENTITY,
    }));
    Ok(Some(Item::Path(PathItem::filled(
        path.clone(),
        Fill {
            paint,
            rule: FillRule::NonZero,
        },
    ))))
}
