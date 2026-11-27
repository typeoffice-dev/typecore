//! A bevel drawn as PowerPoint lights it: a band inside the outline whose
//! colour across its width follows the preset's profile under the rig.
//!
//! Each edge of the flattened outline gets the strip between the edge
//! and the outline inset by the bevel's width, mitred at the corners as
//! PowerPoint's own bevels are, and a gradient running inward across the
//! strip. The gradient's colours are the lit colour of the bevel's
//! surface at each sampled distance from the edge; the surface leans
//! outward along the edge's own normal by the angle the preset's slope
//! gives there, so the same profile reads light on an edge facing the
//! light and dark on one facing away.

use std::collections::BTreeMap;

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::{
    Affine, Clip, DrawError, Fill, FillRule, GradientStop, Group, Item, LinearGradient, Paint,
    Path, PathBuilder, PathItem, Point, Spread, Stops, Stroke,
};
use typecore_model::schema::a::BevelPresetType;

use super::camera::Projection;
use super::light::{Lighting, Vec3, dot};
use super::spec::BevelSpec;
use super::table::{BEVEL_SAMPLES, bevel_slopes};
use crate::polygons::{Polygon, signed_area2};

/// The longest a corner's mitre may run, as a multiple of the bevel's
/// width: a sharper corner is cut short rather than spiking inward.
const MITRE_LIMIT: f64 = 4.0;

/// The width of the stroke each strip is outlined with in its own paint,
/// which closes the anti-aliased seams between neighbouring strips.
const SEAM: f64 = 0.5;

/// What drawing a bevel needs besides the outline.
pub(crate) struct BevelLight<'a> {
    /// The bevel's preset and size.
    pub bevel: &'a BevelSpec,
    /// The colour the bevel's surface is lit from.
    pub colour: ResolvedColor,
    /// The rig and material.
    pub lighting: &'a Lighting,
    /// The widest the bevel may be: half the shape's shorter side.
    pub max_width: f64,
    /// Whether this is the bottom bevel seen from behind, lit by the
    /// rig's back lights with its normals mirrored through the face.
    pub back: bool,
    /// The direction toward the eye at the face's centre, in the shape's
    /// space (mirrored with the normals for a back bevel).
    pub view: Vec3,
}

/// What a bevel draws: its strips, and the part of the face inside it.
pub(crate) struct Band {
    /// The strips, cut to the face.
    pub item: Item,
    /// The outline inset by the bevel's width: where the flat face shows.
    pub inner: Path,
}

/// The bevel's strips over `polygons`, cut to `clip` (the face), so a
/// strip's seam stroke stays inside the shape; `None` for a bevel of no
/// width. A translucent material's strips are unoutlined, since a seam
/// stroke over a strip's own paint would double its opacity there.
pub(crate) fn bevel(
    polygons: &[Polygon],
    light: &BevelLight<'_>,
    clip: &Clip,
) -> Result<Option<Band>, DrawError> {
    let width = light.bevel.width.min(light.max_width);
    let height = light.bevel.height;
    if width <= 0.0 || polygons.is_empty() {
        return Ok(None);
    }
    let seams = !light.lighting.translucent();
    let mut inner = PathBuilder::new();
    let rise = height / width;
    let slopes = bevel_slopes(&light.bevel.preset);
    // One set of stops per edge direction, shared by every edge facing it,
    // so a curve's many short edges light alike.
    let mut stops: BTreeMap<i32, Stops> = BTreeMap::new();
    let mut strips = Vec::new();
    for poly in polygons {
        let (outward, inset) = inset_of(poly, width);
        let count = poly.len();
        for (k, p) in inset.iter().enumerate() {
            if k == 0 {
                inner.move_to(p.0, p.1);
            } else {
                inner.line_to(p.0, p.1);
            }
        }
        if !inset.is_empty() {
            inner.close();
        }
        for i in 0..count {
            let j = (i + 1) % count;
            let (ox, oy) = outward[i];
            let key = libm::atan2(oy, ox).to_degrees().round() as i32;
            let edge_stops = match stops.get(&key) {
                Some(s) => s.clone(),
                None => {
                    let angle = f64::from(key).to_radians();
                    let made =
                        edge_stops((libm::cos(angle), libm::sin(angle)), slopes, rise, light)?;
                    stops.insert(key, made.clone());
                    made
                }
            };
            let (mx, my) = (
                f64::midpoint(poly[i].0, poly[j].0),
                f64::midpoint(poly[i].1, poly[j].1),
            );
            let paint = Paint::Linear(Box::new(LinearGradient {
                start: Point::new(mx, my),
                end: Point::new(mx - ox * width, my - oy * width),
                stops: edge_stops,
                spread: Spread::Pad,
                transform: Affine::IDENTITY,
            }));
            let mut b = PathBuilder::new();
            b.move_to(poly[i].0, poly[i].1)
                .line_to(poly[j].0, poly[j].1)
                .line_to(inset[j].0, inset[j].1)
                .line_to(inset[i].0, inset[i].1)
                .close();
            let mut strip = PathItem::filled(
                b.finish()?,
                Fill {
                    paint: paint.clone(),
                    rule: FillRule::NonZero,
                },
            );
            if seams {
                strip.stroke = Some(Stroke::new(paint, SEAM)?);
            }
            strips.push(Item::Path(strip));
        }
    }
    let mut group = Group::new(strips);
    group.clip = Some(clip.clone());
    Ok(Some(Band {
        item: Item::Group(group),
        inner: inner.finish()?,
    }))
}

/// The outward unit normal of each edge of `poly` and its corners inset by
/// `width`, mitred and cut short at [`MITRE_LIMIT`].
fn inset_of(poly: &Polygon, width: f64) -> (Vec<(f64, f64)>, Polygon) {
    let sign = if signed_area2(poly) >= 0.0 { 1.0 } else { -1.0 };
    let count = poly.len();
    let outward: Vec<(f64, f64)> = (0..count)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % count]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = libm::hypot(dx, dy).max(f64::EPSILON);
            (sign * dy / len, -sign * dx / len)
        })
        .collect();
    let inset = (0..count)
        .map(|i| {
            let (o1, o2) = (outward[(i + count - 1) % count], outward[i]);
            let (n1, n2) = ((-o1.0, -o1.1), (-o2.0, -o2.1));
            let denom = (1.0 + n1.0 * n2.0 + n1.1 * n2.1).max(1e-6);
            let (mut mx, mut my) = ((n1.0 + n2.0) / denom, (n1.1 + n2.1) / denom);
            let len = libm::hypot(mx, my);
            if len > MITRE_LIMIT {
                mx *= MITRE_LIMIT / len;
                my *= MITRE_LIMIT / len;
            }
            (poly[i].0 + mx * width, poly[i].1 + my * width)
        })
        .collect();
    (outward, inset)
}

/// The stops of an edge facing `outward`: the lit colour at each sampled
/// distance from the edge, `0` at the edge and `1` at the bevel's inner
/// side, at the material's opacity there.
fn edge_stops(
    outward: (f64, f64),
    slopes: &[f64; BEVEL_SAMPLES],
    rise: f64,
    light: &BevelLight<'_>,
) -> Result<Stops, DrawError> {
    let stop = |offset: f64, normal: Vec3| {
        let shade = if light.back {
            light.lighting.shade_back(normal, light.view)
        } else {
            light.lighting.shade_seen(normal, light.view)
        };
        GradientStop {
            offset,
            color: shade.apply(opaque(light.colour)),
        }
    };
    // A quarter circle stands upright at the edge: PowerPoint's domed 3
    // in disc darkened over its last 2 percent of radius to the colour of
    // a side facing the same way, (70, 95, 161) of #4472C4 at its
    // lower-left edge under threePt, where the first sample's colour
    // padded to the edge drew (101, 133, 190).
    let upright = matches!(light.bevel.preset, BevelPresetType::Circle);
    let edge = upright.then(|| stop(0.0, [outward.0, outward.1, 0.0]));
    let stops = edge
        .into_iter()
        .chain(slopes.iter().enumerate().map(|(k, slope)| {
            let s = slope * rise;
            let lean = 1.0 / libm::hypot(s, 1.0);
            stop(
                (k as f64 + 0.5) / BEVEL_SAMPLES as f64,
                [outward.0 * s * lean, outward.1 * s * lean, lean],
            )
        }))
        .collect();
    Stops::new(stops)
}

/// `colour` with its alpha dropped.
pub(crate) fn opaque(colour: ResolvedColor) -> ResolvedColor {
    ResolvedColor::opaque(colour.rgb)
}

/// Where a bevel seen through a turned camera lies in depth: PowerPoint
/// raises a top bevel from the outline, as far behind the face as the
/// bevel is high, to the face, and a bottom bevel from the end of the
/// extrusion to the back face.
pub(crate) struct Raised<'a> {
    pub projection: &'a Projection,
    /// The shape's centre, which the projection turns about.
    pub centre: (f64, f64),
    /// The depth of the outline's edge, `z` toward the viewer.
    pub outer: f64,
    /// The depth of the inset outline, the face's plane.
    pub inner: f64,
}

/// A bevel drawn in depth: its pieces, each with whether it faces the
/// viewer and how near it is, in the shape's coordinates, and the inset
/// outline it ends at, in the face's.
pub(crate) struct RaisedBand {
    pub pieces: Vec<(bool, f64, Item)>,
    pub inner: Path,
    pub inner_polygons: Vec<Polygon>,
}

/// How many pieces a raised strip is cut into across its width, each a
/// plane between two depths of the profile.
const RAISED_PIECES: usize = 10;

/// The share of the bevel's height its profile has risen `f` of its width
/// from the edge, from the preset's slopes; a straight rise where the
/// slopes do not rise overall.
fn rise_at(slopes: &[f64; BEVEL_SAMPLES], f: f64) -> f64 {
    let total: f64 = slopes.iter().sum();
    if total <= 0.1 * BEVEL_SAMPLES as f64 {
        return f;
    }
    let at = f.clamp(0.0, 1.0) * BEVEL_SAMPLES as f64;
    let whole = (at.floor() as usize).min(BEVEL_SAMPLES);
    let mut sum: f64 = slopes[..whole].iter().sum();
    if whole < BEVEL_SAMPLES {
        sum += slopes[whole] * (at - whole as f64);
    }
    sum / total
}

/// The colour of `stops` at `offset`, between its neighbouring stops.
fn colour_at(stops: &Stops, offset: f64) -> ResolvedColor {
    let all = stops.as_slice();
    let first = &all[0];
    if offset <= first.offset {
        return first.color;
    }
    for pair in all.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if offset <= b.offset {
            let t = if b.offset - a.offset <= f64::EPSILON {
                1.0
            } else {
                (offset - a.offset) / (b.offset - a.offset)
            };
            let mix = |x: u8, y: u8| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                {
                    (f64::from(x) + (f64::from(y) - f64::from(x)) * t)
                        .round()
                        .clamp(0.0, 255.0) as u8
                }
            };
            return ResolvedColor::new(
                Rgb::new(
                    mix(a.color.rgb.r, b.color.rgb.r),
                    mix(a.color.rgb.g, b.color.rgb.g),
                    mix(a.color.rgb.b, b.color.rgb.b),
                ),
                a.color.alpha + (b.color.alpha - a.color.alpha) * t,
            );
        }
    }
    all[all.len() - 1].color
}

/// The bevel over `polygons` drawn in depth through `raised`'s camera:
/// each strip cut across its width into planes following the preset's
/// profile, from the outline at `raised.outer` to the inset outline at
/// `raised.inner`, each lit by the colour its stops give across it.
/// `None` for a bevel of no width.
pub(crate) fn raised_bevel(
    polygons: &[Polygon],
    light: &BevelLight<'_>,
    raised: &Raised<'_>,
) -> Result<Option<RaisedBand>, DrawError> {
    let width = light.bevel.width.min(light.max_width);
    let height = light.bevel.height;
    if width <= 0.0 || polygons.is_empty() {
        return Ok(None);
    }
    let seams = !light.lighting.translucent();
    let rise = height / width;
    let slopes = bevel_slopes(&light.bevel.preset);
    let (cx, cy) = raised.centre;
    let at = |p: (f64, f64), f: f64| -> Vec3 {
        let z = raised.outer + (raised.inner - raised.outer) * rise_at(slopes, f);
        [p.0 - cx, p.1 - cy, z]
    };
    let shown = |q: Vec3| {
        let (x, y) = raised.projection.project(q);
        (x + cx, y + cy)
    };
    // The bevel faces away from the face's back: up for a top bevel, down
    // for a bottom one.
    let up = if raised.inner >= raised.outer {
        1.0
    } else {
        -1.0
    };
    let mut stops: BTreeMap<i32, Stops> = BTreeMap::new();
    let mut inner = PathBuilder::new();
    let mut inner_polygons = Vec::new();
    let mut pieces = Vec::new();
    for poly in polygons {
        let (outward, inset) = inset_of(poly, width);
        let count = poly.len();
        for (k, p) in inset.iter().enumerate() {
            if k == 0 {
                inner.move_to(p.0, p.1);
            } else {
                inner.line_to(p.0, p.1);
            }
        }
        if !inset.is_empty() {
            inner.close();
            inner_polygons.push(inset.clone());
        }
        for i in 0..count {
            let j = (i + 1) % count;
            let (ox, oy) = outward[i];
            let key = libm::atan2(oy, ox).to_degrees().round() as i32;
            let edge_stops = match stops.get(&key) {
                Some(s) => s.clone(),
                None => {
                    let angle = f64::from(key).to_radians();
                    let made =
                        edge_stops((libm::cos(angle), libm::sin(angle)), slopes, rise, light)?;
                    stops.insert(key, made.clone());
                    made
                }
            };
            let lerp = |a: (f64, f64), b: (f64, f64), f: f64| {
                (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
            };
            for m in 0..RAISED_PIECES {
                let (f0, f1) = (
                    m as f64 / RAISED_PIECES as f64,
                    (m + 1) as f64 / RAISED_PIECES as f64,
                );
                let corners = [
                    at(lerp(poly[i], inset[i], f0), f0),
                    at(lerp(poly[j], inset[j], f0), f0),
                    at(lerp(poly[j], inset[j], f1), f1),
                    at(lerp(poly[i], inset[i], f1), f1),
                ];
                let along = sub(corners[1], corners[0]);
                let across = sub(corners[3], corners[0]);
                let mut normal = cross(along, across);
                let len = dot(normal, normal).sqrt();
                if len <= 1e-12 {
                    continue;
                }
                normal = normal.map(|v| v / len);
                if normal[0] * ox + normal[1] * oy + normal[2] * up < 0.0 {
                    normal = normal.map(|v| -v);
                }
                let mid = corners.iter().fold([0.0; 3], |s, c| {
                    [s[0] + c[0] / 4.0, s[1] + c[1] / 4.0, s[2] + c[2] / 4.0]
                });
                // Facing the eye along the line to it: an oblique camera's
                // own test reads a side's turn along the shear alone, which
                // a bevel strip facing mostly forward fails.
                let facing = dot(normal, raised.projection.view_at(mid)) > 1e-6;
                if !facing && seams {
                    continue;
                }
                let flat = corners.map(shown);
                let (c0, c1) = (colour_at(&edge_stops, f0), colour_at(&edge_stops, f1));
                let o = shown(at(
                    lerp(midpoint(poly[i], poly[j]), midpoint(inset[i], inset[j]), f0),
                    f0,
                ));
                let o1 = shown(at(
                    lerp(midpoint(poly[i], poly[j]), midpoint(inset[i], inset[j]), f1),
                    f1,
                ));
                let e = (flat[1].0 - flat[0].0, flat[1].1 - flat[0].1);
                let v = (o1.0 - o.0, o1.1 - o.1);
                let paint = if c0 == c1 || (e.0 * v.1 - e.1 * v.0).abs() <= 1e-9 {
                    Paint::Solid(c0)
                } else {
                    Paint::Linear(Box::new(LinearGradient {
                        start: Point::new(0.0, 0.0),
                        end: Point::new(0.0, 1.0),
                        stops: Stops::new(vec![
                            GradientStop {
                                offset: 0.0,
                                color: c0,
                            },
                            GradientStop {
                                offset: 1.0,
                                color: c1,
                            },
                        ])?,
                        spread: Spread::Pad,
                        transform: Affine::new([e.0, e.1, v.0, v.1, o.0, o.1]),
                    }))
                };
                let mut b = PathBuilder::new();
                b.move_to(flat[0].0, flat[0].1)
                    .line_to(flat[1].0, flat[1].1)
                    .line_to(flat[2].0, flat[2].1)
                    .line_to(flat[3].0, flat[3].1)
                    .close();
                let mut piece = PathItem::filled(
                    b.finish()?,
                    Fill {
                        paint: paint.clone(),
                        rule: FillRule::NonZero,
                    },
                );
                if seams {
                    piece.stroke = Some(Stroke::new(paint, SEAM)?);
                }
                pieces.push((facing, raised.projection.nearness(mid), Item::Path(piece)));
            }
        }
    }
    Ok(Some(RaisedBand {
        pieces,
        inner: inner.finish()?,
        inner_polygons,
    }))
}

fn midpoint(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (f64::midpoint(a.0, b.0), f64::midpoint(a.1, b.1))
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
