//! The planes of a solid as its camera shows them: its bevels, cut across their width into planes
//! that follow their profile, the sides of its extrusion, and its face. Each shows the place of
//! the flat drawing that stands over it, straight through the depth of the solid.

use typecore_draw::{
    DrawError, Plane, PlaneOutline, PlanePaint, Point, Rect, Shades, Shading, Sight, Solid,
};

use super::bevel::inset_of;
use super::body::normals;
use super::camera::Projection;
use super::light::{Lighting, Vec3, dot};
use super::relief::{Relief, Slants};
use super::wave::wave;
use crate::polygons::Polygon;

/// How far a bevel's planes may stray from its profile, in px, and the most of them there are
/// across its width.
const PROFILE_TOLERANCE: f64 = 0.1;
const MOST_ACROSS: usize = 24;

/// How far apart, in px, the points are that a plane is laid through.
const APART: f64 = 8.0;

/// How far past the outline of a solid that lies on the page its light reaches, in px: the smooth
/// edge of the drawing ends within it down to a sixth of its size.
pub(super) const SKIRT: f64 = 6.0;

/// How many planes a solid that lies on the page has along each edge of its outline.
pub(super) const LYING: usize = 2;

/// The light on a face, from one place of the flat drawing to another.
pub(super) struct FaceLight {
    pub from: (f64, f64),
    pub to: (f64, f64),
    pub shades: Shades,
}

/// What of a solid that faces away its near side shows.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Behind {
    Nothing,
    /// The sides of its extrusion, in a colour of their own that hides what lies behind them:
    /// PowerPoint 16.114 showed them through a line half clear, lit as they are from outside, and
    /// nothing of the solid through one whose sides are as clear. Any of them shows through what
    /// is clear before it, those facing the viewer too.
    Sides,
    /// All of it, through a material that is translucent.
    All,
}

/// The planes of one solid.
pub(super) struct Planes<'a> {
    projection: &'a Projection,
    /// The middle of the shape's box.
    centre: (f64, f64),
    behind: Behind,
    planes: Vec<Plane>,
    shades: Vec<Shades>,
}

/// A plane to be laid: a place on it over the flat drawing with its depth, and two directions in
/// it, `along` the outline and `across` it.
struct Laid {
    at: (f64, f64),
    z: f64,
    along: Vec3,
    across: Vec3,
}

impl<'a> Planes<'a> {
    /// No planes yet, for a shape of `size` seen by `projection`.
    pub(super) fn new(projection: &'a Projection, size: (f64, f64), behind: Behind) -> Self {
        Self {
            projection,
            centre: (size.0 / 2.0, size.1 / 2.0),
            behind,
            planes: Vec::new(),
            shades: Vec::new(),
        }
    }

    /// The point over `at` of the flat drawing, `z` toward the viewer, as the camera and the
    /// lights take it.
    fn within(&self, (x, y): (f64, f64), z: f64) -> Vec3 {
        [x - self.centre.0, y - self.centre.1, z]
    }

    /// Where the page shows that point.
    fn shown(&self, at: (f64, f64), z: f64) -> Point {
        let (x, y) = self.projection.project(self.within(at, z));
        Point::new(x + self.centre.0, y + self.centre.1)
    }

    fn sight(&self, plane: &Laid) -> Option<Sight> {
        let corner = |by: Vec3| {
            let at = (plane.at.0 + by[0] * APART, plane.at.1 + by[1] * APART);
            let point = self.within(at, plane.z + by[2] * APART);
            self.projection.corner(point, self.centre)
        };
        Sight::through([corner([0.0; 3]), corner(plane.along), corner(plane.across)])
    }

    fn shaded(&mut self, light: FaceLight) -> Shading {
        self.shades.push(light.shades);
        Shading {
            from: Point::new(light.from.0, light.from.1),
            to: Point::new(light.to.0, light.to.1),
            shades: self.shades.len() - 1,
        }
    }

    /// The face within `outlines` at the depth `z`, under `light`.
    pub(super) fn face(&mut self, outlines: &[Polygon], z: f64, light: FaceLight) {
        let laid = Laid {
            at: self.centre,
            z,
            along: [1.0, 0.0, 0.0],
            across: [0.0, 1.0, 0.0],
        };
        let Some(sight) = self.sight(&laid) else {
            return;
        };
        let shown = outlines
            .iter()
            .map(|outline| outline.iter().map(|&at| self.shown(at, z)).collect())
            .collect();
        let shading = self.shaded(light);
        self.planes.push(Plane {
            outline: PlaneOutline::Polygons(shown),
            sight,
            paint: PlanePaint::Drawing,
            shading: Some(shading),
            beneath: false,
        });
    }

    /// The bevel `relief` along `outlines`, from the depth `outer` at them to `inner` at its inner
    /// side, cut across at `cuts`: the outlines it ends at.
    pub(super) fn bevel(
        &mut self,
        outlines: &[Polygon],
        relief: &Relief<'_>,
        (outer, inner): (f64, f64),
        cuts: &[f64],
    ) -> Result<Vec<Polygon>, DrawError> {
        let width = relief.width();
        let up = if inner >= outer { 1.0 } else { -1.0 };
        let depth = |f: f64| outer + (inner - outer) * relief.rise(f);
        let mut slants = Slants::new(relief);
        let mut ends = Vec::with_capacity(outlines.len());
        for outline in outlines {
            let wave = wave(outline, width);
            for ((i, &(ox, oy)), spans) in normals(outline, 1.0).iter().enumerate().zip(&wave.edges)
            {
                if spans.is_empty() {
                    continue;
                }
                let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
                let shading = strip_shading(
                    (a, b),
                    (ox, oy),
                    width,
                    slants.of((ox, oy), &mut self.shades)?,
                );
                let pieces = spans.iter().flat_map(|span| {
                    cuts.windows(2).filter_map(move |cut| {
                        let from = (cut[0] * width).max(span.from);
                        let to = (cut[1] * width).min(span.to);
                        (to - from > 0.0).then_some((span, from, to))
                    })
                });
                for (span, from, to) in pieces {
                    let (f0, f1) = (from / width, to / width);
                    let (z0, z1) = (depth(f0), depth(f1));
                    // Square to the edge the plane runs `run` inward and rises by `rise`: it
                    // faces out of the solid as far as it rises, and in where it falls.
                    let run = (f1 - f0) * width;
                    let rise = (z1 - z0) * up;
                    let length = libm::hypot(run, rise);
                    if length <= f64::EPSILON {
                        continue;
                    }
                    let normal = [ox * rise / length, oy * rise / length, up * run / length];
                    let ((p, q), (t, s)) = (span.at(from), span.at(to));
                    let middle = self.within(
                        between(between(p, q, 0.5), between(s, t, 0.5), 0.5),
                        f64::midpoint(z0, z1),
                    );
                    // Facing the eye along the line to it: an oblique camera's own test reads a
                    // side's turn along the shear alone, which a plane facing mostly forward
                    // fails.
                    let seen = dot(normal, self.projection.view_at(middle)) > SEEN;
                    if !seen && self.behind != Behind::All {
                        continue;
                    }
                    let laid = Laid {
                        at: (a.0 - ox * width * f0, a.1 - oy * width * f0),
                        z: z0,
                        along: [-oy, ox, 0.0],
                        across: [-ox * run / length, -oy * run / length, (z1 - z0) / length],
                    };
                    let Some(sight) = self.sight(&laid) else {
                        continue;
                    };
                    let corners = [
                        self.shown(p, z0),
                        self.shown(q, z0),
                        self.shown(s, z1),
                        self.shown(t, z1),
                    ];
                    self.planes.push(Plane {
                        outline: PlaneOutline::Quad(corners),
                        sight,
                        paint: PlanePaint::Drawing,
                        shading: Some(shading),
                        beneath: !seen,
                    });
                }
            }
            if !wave.inner.is_empty() {
                ends.push(wave.inner);
            }
        }
        Ok(ends)
    }

    /// The sides of an extrusion along `outlines`, from the depth `near` back to `far`, one plane
    /// an edge, each showing `paint`.
    pub(super) fn sides(
        &mut self,
        outlines: &[Polygon],
        (near, far): (f64, f64),
        lighting: &Lighting,
        paint: PlanePaint,
    ) {
        for outline in outlines {
            for (i, &a) in outline.iter().enumerate() {
                let b = outline[(i + 1) % outline.len()];
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let length = libm::hypot(dx, dy);
                if length <= f64::EPSILON {
                    continue;
                }
                let (dx, dy) = (dx / length, dy / length);
                let normal = [dy, -dx, 0.0];
                let middle = self.within(between(a, b, 0.5), f64::midpoint(near, far));
                let seen = self.projection.faces_viewer_at(normal, middle);
                if !seen && self.behind == Behind::Nothing {
                    continue;
                }
                let laid = Laid {
                    at: a,
                    z: near,
                    along: [dx, dy, 0.0],
                    across: [0.0, 0.0, -1.0],
                };
                let Some(sight) = self.sight(&laid) else {
                    continue;
                };
                // One of a translucent material seen from inside is lit as the surface facing the
                // eye.
                let inside = !seen && self.behind == Behind::All;
                let facing = if inside { normal.map(|v| -v) } else { normal };
                let shade = lighting.shade_side(facing, self.projection.view_at(middle));
                let shading = self.shaded(FaceLight {
                    from: a,
                    to: a,
                    shades: Shades::even(shade),
                });
                let corners = [
                    self.shown(a, near),
                    self.shown(b, near),
                    self.shown(b, far),
                    self.shown(a, far),
                ];
                self.planes.push(Plane {
                    outline: PlaneOutline::Quad(corners),
                    sight,
                    paint,
                    shading: Some(shading),
                    beneath: !seen || self.behind == Behind::Sides,
                });
            }
        }
    }

    /// The solid the planes make; `None` for none.
    pub(super) fn solid(self) -> Result<Option<Solid>, DrawError> {
        if self.planes.is_empty() {
            return Ok(None);
        }
        Solid::new(self.planes, self.shades).map(Some)
    }
}

/// How far a plane must turn toward the eye to be seen.
const SEEN: f64 = 1e-6;

/// The light across the strip of a bevel `width` px wide along the edge from `a` to `b`, which
/// faces `outward`.
fn strip_shading(
    (a, b): ((f64, f64), (f64, f64)),
    (ox, oy): (f64, f64),
    width: f64,
    shades: usize,
) -> Shading {
    let (x, y) = between(a, b, 0.5);
    Shading {
        from: Point::new(x, y),
        to: Point::new(x - ox * width, y - oy * width),
        shades,
    }
}

/// The planes of a solid seen straight on, which lie on the page as the flat drawing does: the
/// strips of its bevel `relief` along `outlines`, and the face inside them under `light`. Where
/// two strips lie over a place, as at the end of a narrow arm, the one of the nearer edge is
/// seen.
pub(super) fn lying(
    outlines: &[Polygon],
    relief: &Relief<'_>,
    light: FaceLight,
    area: Rect,
) -> Result<Solid, DrawError> {
    let width = relief.width();
    let mut slants = Slants::new(relief);
    let mut shades = vec![light.shades];
    let face = Shading {
        from: Point::new(light.from.0, light.from.1),
        to: Point::new(light.to.0, light.to.1),
        shades: 0,
    };
    let plane = |outline: PlaneOutline, near: [f64; 3], shading: Shading| Plane {
        outline,
        sight: Sight::lying(near),
        paint: PlanePaint::Drawing,
        shading: Some(shading),
        beneath: false,
    };
    // From the front: the strips by how near their edges are, the face, the light past the
    // edges, and the face again wherever none of them lies.
    let (behind_strips, behind_face) = (-width - 1.0, -width - 2.0);
    let behind_all = behind_face - 4.0 * SKIRT - 1.0;
    let mut planes = Vec::new();
    let mut inner = Vec::with_capacity(outlines.len());
    let at = |(x, y): (f64, f64)| Point::new(x, y);
    for outline in outlines {
        let (outward, inset) = inset_of(outline, 1.0, width);
        for (i, &(ox, oy)) in outward.iter().enumerate() {
            let j = (i + 1) % outline.len();
            let (a, b) = (outline[i], outline[j]);
            let shading = strip_shading((a, b), (ox, oy), width, slants.of((ox, oy), &mut shades)?);
            let start = -(a.0 * ox + a.1 * oy);
            planes.push(plane(
                PlaneOutline::Quad([at(a), at(b), at(inset[j]), at(inset[i])]),
                [ox, oy, start],
                shading,
            ));
            let past = -SKIRT / width;
            planes.push(plane(
                PlaneOutline::Quad([
                    at(between(a, inset[i], past)),
                    at(between(b, inset[j], past)),
                    at(b),
                    at(a),
                ]),
                [-ox, -oy, behind_face - start],
                shading,
            ));
        }
        inner.push(inset.into_iter().map(at).collect());
    }
    planes.push(plane(
        PlaneOutline::Polygons(inner),
        [0.0, 0.0, behind_strips],
        face,
    ));
    planes.push(plane(
        PlaneOutline::Quad(area.corners()),
        [0.0, 0.0, behind_all],
        face,
    ));
    Solid::new(planes, shades)
}

/// Where a bevel is cut across its width, `0` at the outline and `1` at its inner side: near
/// enough together that its planes follow its profile, `height` px high.
pub(super) fn cuts(relief: &Relief<'_>, height: f64) -> Vec<f64> {
    let rise = |f: f64| relief.rise(f) * height;
    // The place between two others where the profile strays the most from the straight line
    // between them, and by how much.
    let strays = |from: f64, to: f64| {
        let (start, end) = (rise(from), rise(to));
        (1..16)
            .map(|k| f64::from(k) / 16.0)
            .map(|share| {
                let at = from + (to - from) * share;
                (at, (rise(at) - start - (end - start) * share).abs())
            })
            .fold(
                (from, 0.0),
                |most, at| if at.1 > most.1 { at } else { most },
            )
    };
    let mut cuts = vec![0.0, 1.0];
    while cuts.len() <= MOST_ACROSS {
        let (at, by) = cuts
            .windows(2)
            .map(|cut| strays(cut[0], cut[1]))
            .fold((0.0, 0.0), |most, at| if at.1 > most.1 { at } else { most });
        if by <= PROFILE_TOLERANCE {
            break;
        }
        let place = cuts.partition_point(|cut| *cut < at);
        cuts.insert(place, at);
    }
    cuts
}

/// The point `f` of the way from `a` to `b`.
fn between(a: (f64, f64), b: (f64, f64), f: f64) -> (f64, f64) {
    (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
}
