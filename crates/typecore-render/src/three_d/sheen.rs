//! A projected face's colour across it: under perspective the eye's
//! direction changes from point to point and moves the specular light, so
//! the face is drawn with a gradient along the direction its lit colour
//! changes fastest.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, DrawError, Fill, FillRule, GradientStop, Item, LinearGradient, Paint, Path, PathItem,
    Point, Shade, Shades, Spread, Stops,
};

use super::camera::Projection;
use super::light::{Lighting, Vec3};
use super::planes::FaceLight;
use super::scene::Stage;
use super::surface::surface_shade;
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

/// How far, in 8-bit levels, a channel must change over a face for the face to be shaded across.
const SHEEN_LEAST: f64 = 1.5;

/// A point of the face: where it is drawn, its lit channels, and what is averaged into the
/// gradient's stops.
struct Sample<const N: usize> {
    at: (f64, f64),
    lit: [f64; 3],
    values: [f64; N],
}

/// What a face is shaded in from one point to another: at each share of the way the values of the
/// samples nearest it.
type Shaded<const N: usize> = ((f64, f64), (f64, f64), Vec<(f64, [f64; N])>);

/// A grid of points over the box of `polygons`, relative to the middle of a shape `width` by
/// `height`, at the depth `plane`.
fn grid(polygons: &[Polygon], (width, height): (f64, f64), plane: f64) -> Vec<Vec3> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for &(x, y) in polygons.iter().flatten() {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
    }
    if x0 > x1 || y0 > y1 {
        return Vec::new();
    }
    let step = |k: usize| k as f64 / (SHEEN_GRID - 1) as f64;
    (0..SHEEN_GRID)
        .flat_map(|i| (0..SHEEN_GRID).map(move |j| (i, j)))
        .map(|(i, j)| {
            [
                x0 + (x1 - x0) * step(i) - width / 2.0,
                y0 + (y1 - y0) * step(j) - height / 2.0,
                plane,
            ]
        })
        .collect()
}

/// The mean point of `samples` and the unit direction their
/// brightness grows fastest along, from a least-squares plane through the
/// channel sums; `None` when they do not change along any direction.
fn steepest<const N: usize>(samples: &[Sample<N>]) -> Option<(f64, f64, f64, f64)> {
    let count = samples.len() as f64;
    let (mx, my, mv) = samples.iter().fold((0.0, 0.0, 0.0), |acc, s| {
        (
            acc.0 + s.at.0,
            acc.1 + s.at.1,
            acc.2 + s.lit.iter().sum::<f64>(),
        )
    });
    let (mx, my, mv) = (mx / count, my / count, mv / count);
    let (mut sxx, mut sxy, mut syy, mut sxv, mut syv) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for s in samples {
        let (dx, dy, dv) = (s.at.0 - mx, s.at.1 - my, s.lit.iter().sum::<f64>() - mv);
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

/// `samples` along the direction their brightness changes fastest; `None` where it changes by
/// less than a level.
fn shaded<const N: usize>(samples: &[Sample<N>]) -> Option<Shaded<N>> {
    let spread = (0..3)
        .map(|c| {
            let (lo, hi) = samples.iter().fold((f64::MAX, f64::MIN), |(lo, hi), s| {
                (lo.min(s.lit[c]), hi.max(s.lit[c]))
            });
            hi - lo
        })
        .fold(0.0, f64::max);
    if samples.is_empty() || spread < SHEEN_LEAST {
        return None;
    }
    let (mx, my, ux, uy) = steepest(samples)?;
    let along = |p: (f64, f64)| (p.0 - mx) * ux + (p.1 - my) * uy;
    let (t0, t1) = samples.iter().fold((f64::MAX, f64::MIN), |(lo, hi), s| {
        (lo.min(along(s.at)), hi.max(along(s.at)))
    });
    if t1 - t0 <= f64::EPSILON {
        return None;
    }
    // Each stop: the mean of the samples nearest it along the direction.
    let mut sums = [([0.0_f64; N], 0.0_f64); SHEEN_STOPS];
    for s in samples {
        let k = (((along(s.at) - t0) / (t1 - t0)) * SHEEN_STOPS as f64)
            .floor()
            .clamp(0.0, (SHEEN_STOPS - 1) as f64) as usize;
        let (sum, count) = &mut sums[k];
        for (total, value) in sum.iter_mut().zip(s.values) {
            *total += value;
        }
        *count += 1.0;
    }
    let stops = sums
        .iter()
        .enumerate()
        .filter(|(_, (_, count))| *count > 0.0)
        .map(|(k, (sum, count))| {
            (
                (k as f64 + 0.5) / SHEEN_STOPS as f64,
                sum.map(|total| total / count),
            )
        })
        .collect();
    Some((
        (mx + ux * t0, my + uy * t0),
        (mx + ux * t1, my + uy * t1),
        stops,
    ))
}

/// The face in its lit colour point by point, as `path` (the projected
/// face) filled with a linear gradient along the direction the colour
/// changes fastest; `None` when it changes by less than a level. Each
/// stop carries the face's opacity there, so a translucent face drawn as
/// its sheen alone is one surface over the page.
/// PowerPoint shaded a `perspectiveContrastingLeftFacing` face under
/// `flat` from light at its near corner to its own colour at the far one.
pub(crate) fn face_sheen(
    face: &Face<'_>,
    colour: ResolvedColor,
    path: &Path,
) -> Result<Option<Item>, DrawError> {
    let (cx, cy) = (face.width / 2.0, face.height / 2.0);
    let samples: Vec<Sample<4>> = grid(face.polygons, (face.width, face.height), face.plane)
        .into_iter()
        .map(|p| {
            let shade = surface_shade(face.lighting, face.front, face.projection.view_at(p));
            let lit = shade.apply(colour);
            let (x, y) = face.projection.project(p);
            let [r, g, b] = [lit.rgb.r, lit.rgb.g, lit.rgb.b].map(f64::from);
            Sample {
                at: (x + cx, y + cy),
                lit: [r, g, b],
                values: [r, g, b, lit.alpha],
            }
        })
        .collect();
    let Some((from, to, shaded)) = shaded(&samples) else {
        return Ok(None);
    };
    let stops = shaded
        .into_iter()
        .map(|(offset, [r, g, b, alpha])| {
            let channel = |v: f64| v.round().clamp(0.0, 255.0) as u8;
            GradientStop {
                offset,
                // The fill's own alpha times a translucent material's opacity
                // there: SVG's `fill-opacity` over the gradient.
                color: ResolvedColor::new(
                    Rgb::new(channel(r), channel(g), channel(b)),
                    alpha.clamp(0.0, 1.0),
                ),
            }
        })
        .collect();
    let paint = Paint::Linear(Box::new(LinearGradient {
        start: Point::new(from.0, from.1),
        end: Point::new(to.0, to.1),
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

/// The light on the face `stage`'s camera sees, `polygons` of a shape of `size`, over the flat
/// face: one shade, or shades along the direction a middling grey changes fastest where the eye's
/// direction changes from point to point.
pub(super) fn face_light(
    stage: &Stage,
    polygons: &[Polygon],
    size: (f64, f64),
) -> Result<FaceLight, DrawError> {
    let even = FaceLight {
        from: (0.0, 0.0),
        to: (0.0, 0.0),
        shades: Shades::even(stage.face_shade()),
    };
    if !stage.projection.view_varies() {
        return Ok(even);
    }
    let samples: Vec<Sample<7>> = grid(polygons, size, stage.plane)
        .into_iter()
        .map(|p| {
            let shade = surface_shade(&stage.lighting, stage.front, stage.projection.view_at(p));
            let ([gr, gg, gb], [ar, ag, ab]) = (shade.gain, shade.added);
            Sample {
                at: (p[0] + size.0 / 2.0, p[1] + size.1 / 2.0),
                lit: [0, 1, 2].map(|c| 128.0f64.mul_add(shade.gain[c], shade.added[c])),
                values: [gr, gg, gb, ar, ag, ab, shade.alpha],
            }
        })
        .collect();
    let Some((from, to, shades)) = shaded(&samples) else {
        return Ok(even);
    };
    let shades = shades
        .into_iter()
        .map(|(at, [gr, gg, gb, ar, ag, ab, alpha])| {
            let shade = Shade {
                gain: [gr, gg, gb],
                added: [ar, ag, ab],
                alpha: alpha.clamp(0.0, 1.0),
            };
            (at, shade)
        })
        .collect();
    Ok(FaceLight {
        from,
        to,
        shades: Shades::new(shades)?,
    })
}
