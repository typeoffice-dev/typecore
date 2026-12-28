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

use typecore_color::ResolvedColor;
use typecore_draw::{
    Affine, Clip, DrawError, Fill, FillRule, GradientStop, Group, Item, LinearGradient, Paint,
    Path, PathBuilder, PathItem, Point, Spread, Stops, Stroke,
};

use super::body::{Line, facing, normals};
use super::camera::Projection;
use super::light::{Lighting, Vec3, dot};
use super::slope::{Shades, rise_at};
use super::spec::BevelSpec;
use super::table::bevel_slopes;
use crate::polygons::{Polygon, path_of};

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
    /// The shape's line, painted on the surface from the outline inward.
    pub line: Option<&'a Line>,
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

impl BevelLight<'_> {
    /// How wide the bevel is drawn.
    pub(crate) fn width(&self) -> f64 {
        self.bevel.width.min(self.max_width)
    }

    /// The share of the bevel's own width that is drawn. A bevel wider than
    /// the solid has room for keeps its slope and ends at the ridge where it
    /// meets the one opposite (PowerPoint 16.114, a circle of 60 pt by 15 pt
    /// on a rectangle 80 pt high).
    pub(crate) fn share(&self) -> f64 {
        (self.width() / self.bevel.width).clamp(0.0, 1.0)
    }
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
/// stroke over a strip's own paint would double its opacity there; nor is
/// the part of a strip under a clear line.
pub(crate) fn bevel(
    polygons: &[Polygon],
    light: &BevelLight<'_>,
    clip: &Clip,
) -> Result<Option<Band>, DrawError> {
    let width = light.width();
    if width <= 0.0 || polygons.is_empty() {
        return Ok(None);
    }
    let seams = !light.lighting.translucent();
    let mut shades = Shades::new(light, width);
    let spans = shades.spans();
    let mut inner = Vec::new();
    let mut strips = Vec::new();
    for (index, poly) in polygons.iter().enumerate() {
        let (outward, inset) = inset_of(poly, facing(polygons, index), width);
        let count = poly.len();
        for i in 0..count {
            let j = (i + 1) % count;
            let (ox, oy) = outward[i];
            let shades = shades.of((ox, oy))?;
            let (mx, my) = (
                f64::midpoint(poly[i].0, poly[j].0),
                f64::midpoint(poly[i].1, poly[j].1),
            );
            for span in &spans {
                let paint = Paint::Linear(Box::new(LinearGradient {
                    start: Point::new(mx, my),
                    end: Point::new(mx - ox * width, my - oy * width),
                    stops: shades.across(span)?,
                    spread: Spread::Pad,
                    transform: Affine::IDENTITY,
                }));
                let quad = [
                    lerp(poly[i], inset[i], span.from),
                    lerp(poly[j], inset[j], span.from),
                    lerp(poly[j], inset[j], span.to),
                    lerp(poly[i], inset[i], span.to),
                ];
                let mut b = PathBuilder::new();
                b.move_to(quad[0].0, quad[0].1);
                for corner in &quad[1..] {
                    b.line_to(corner.0, corner.1);
                }
                b.close();
                let mut strip = PathItem::filled(
                    b.finish()?,
                    Fill {
                        paint: paint.clone(),
                        rule: FillRule::NonZero,
                    },
                );
                if seams && span.opaque {
                    strip.stroke = Some(Stroke::new(paint, SEAM)?);
                }
                strips.push(Item::Path(strip));
            }
        }
        inner.push(inset);
    }
    let Some(inner) = path_of(&inner)? else {
        return Ok(None);
    };
    let mut group = Group::new(strips);
    group.clip = Some(clip.clone());
    Ok(Some(Band {
        item: Item::Group(group),
        inner,
    }))
}

/// The unit normal of each edge of `poly` out of the solid, `sign` as
/// [`facing`] gives it, and its corners moved into the solid by `width`,
/// mitred and cut short at [`MITRE_LIMIT`].
pub(crate) fn inset_of(poly: &Polygon, sign: f64, width: f64) -> (Vec<(f64, f64)>, Polygon) {
    let count = poly.len();
    let outward = normals(poly, sign);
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
pub(super) const RAISED_PIECES: usize = 10;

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
    let width = light.width();
    if width <= 0.0 || polygons.is_empty() {
        return Ok(None);
    }
    let seams = !light.lighting.translucent();
    let mut shades = Shades::new(light, width);
    let cuts = shades.cuts(RAISED_PIECES);
    let slopes = bevel_slopes(&light.bevel.preset);
    let share = light.share();
    let (cx, cy) = raised.centre;
    let at = |p: (f64, f64), f: f64| -> Vec3 {
        let z = raised.outer + (raised.inner - raised.outer) * rise_at(slopes, f * share);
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
    let mut inner_polygons = Vec::new();
    let mut pieces = Vec::new();
    for (index, poly) in polygons.iter().enumerate() {
        let (outward, inset) = inset_of(poly, facing(polygons, index), width);
        let count = poly.len();
        for i in 0..count {
            let j = (i + 1) % count;
            let (ox, oy) = outward[i];
            let shades = shades.of((ox, oy))?;
            for cut in cuts.windows(2) {
                let (f0, f1) = (cut[0], cut[1]);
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
                let seen = dot(normal, raised.projection.view_at(mid)) > 1e-6;
                if !seen && seams {
                    continue;
                }
                let flat = corners.map(shown);
                let (c0, c1) = shades.between(f0, f1);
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
                if seams && c0.alpha >= 1.0 {
                    piece.stroke = Some(Stroke::new(paint, SEAM)?);
                }
                pieces.push((seen, raised.projection.nearness(mid), Item::Path(piece)));
            }
        }
        inner_polygons.push(inset);
    }
    let Some(inner) = path_of(&inner_polygons)? else {
        return Ok(None);
    };
    Ok(Some(RaisedBand {
        pieces,
        inner,
        inner_polygons,
    }))
}

/// The point `f` of the way from `a` to `b`.
fn lerp(a: (f64, f64), b: (f64, f64), f: f64) -> (f64, f64) {
    (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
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
