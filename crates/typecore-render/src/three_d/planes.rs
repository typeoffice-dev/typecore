//! The planes of a solid as its camera shows them: its bevels, cut across their width at the
//! corners of their profile, the sides of its extrusion, its face, and the facets of the tubes its
//! contour is made of. Each shows the place of the flat drawing that stands over it, straight
//! through the depth of the solid, or one colour.

use typecore_color::ResolvedColor;
use typecore_draw::{
    DrawError, Plane, PlaneOutline, PlanePaint, Point, Rect, Shade, Shades, Shading, Sight, Solid,
};

use super::bevel::inset_of;
use super::body::normals;
use super::camera::Projection;
use super::light::{Lighting, Vec3, cross, dot, unit};
use super::relief::{Place, Relief, Slants};
use super::wave::{Span, wave};
use crate::polygons::Polygon;

/// How far apart, in px, the points are that a plane is laid through.
const APART: f64 = 8.0;

/// How long a part of a side the light is taken once for under perspective, in px, and the most
/// parts one has.
const PART: f64 = 16.0;
const MOST_PARTS: f64 = 16.0;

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

/// A bevel of a solid seen in depth.
pub(super) struct Edge<'a> {
    pub relief: Relief<'a>,
    /// The corners of its profile from the outline inward: how far in each lies, and its depth.
    pub profile: Vec<Place>,
    /// `1` for a bevel that rises toward the viewer, `-1` for one at the back.
    pub up: f64,
}

/// The planes of one solid.
pub(super) struct Planes<'a> {
    projection: &'a Projection,
    /// The middle of the shape's box.
    centre: (f64, f64),
    /// What the face and the bevels show.
    paint: PlanePaint,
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
    /// No planes yet, for a shape of `size` seen by `projection` that shows `paint`.
    pub(super) fn new(
        projection: &'a Projection,
        size: (f64, f64),
        paint: PlanePaint,
        behind: Behind,
    ) -> Self {
        Self {
            projection,
            centre: (size.0 / 2.0, size.1 / 2.0),
            paint,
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
            paint: self.paint,
            shading: Some(shading),
            beneath: false,
        });
    }

    /// The bevel `edge` along `outlines`: the outlines it ends at.
    pub(super) fn bevel(
        &mut self,
        outlines: &[Polygon],
        edge: &Edge<'_>,
    ) -> Result<Vec<Polygon>, DrawError> {
        let width = edge.relief.width();
        let mut slants = Slants::new(&edge.relief);
        let mut ends = Vec::with_capacity(outlines.len());
        for outline in outlines {
            let wave = wave(outline, width);
            for ((i, &outward), spans) in normals(outline, 1.0).iter().enumerate().zip(&wave.edges)
            {
                if spans.is_empty() {
                    continue;
                }
                let sides = (outline[i], outline[(i + 1) % outline.len()]);
                let shades = slants.of(outward, &mut self.shades)?;
                let strip = strip_shading(sides, outward, width, shades);
                for corners in edge.profile.windows(2) {
                    let (outer, inner) = (corners[0], corners[1]);
                    let rises = (inner.1 - outer.1) * edge.up > 0.0;
                    let light = if inner.0 > outer.0 {
                        strip
                    } else {
                        // An upright wall faces out of the solid where it rises, and into the
                        // groove it bounds where it falls.
                        let toward = if rises { 1.0 } else { -1.0 };
                        let toward = (outward.0 * toward, outward.1 * toward);
                        Shading {
                            shades: slants.wall(toward, &mut self.shades),
                            ..strip
                        }
                    };
                    let step = Step {
                        from: sides.0,
                        outward,
                        up: edge.up,
                        outer,
                        inner,
                    };
                    for span in spans {
                        self.step(&step, span, light);
                    }
                }
            }
            if !wave.inner.is_empty() {
                ends.push(wave.inner);
            }
        }
        Ok(ends)
    }

    /// The plane of the bevel `step` along the part of its edge `span` holds, where the camera
    /// may show it.
    fn step(&mut self, step: &Step, span: &Span, light: Shading) {
        let ((ox, oy), up) = (step.outward, step.up);
        let ((w0, z0), (w1, z1)) = (step.outer, step.inner);
        // Square to the edge the plane runs `run` inward and rises by `rise`: it faces out of the
        // solid as far as it rises, and in where it falls.
        let (run, rise) = (w1 - w0, (z1 - z0) * up);
        let length = libm::hypot(run, rise);
        if length <= f64::EPSILON {
            return;
        }
        let depth = |at: f64| {
            if run > 0.0 {
                (z1 - z0).mul_add((at - w0) / run, z0)
            } else {
                z0
            }
        };
        let (from, to) = (w0.max(span.from), w1.min(span.to));
        let ((from, z_from), (to, z_to)) = if to > from {
            ((from, depth(from)), (to, depth(to)))
        } else if run <= 0.0 && (span.from..span.to).contains(&w0) {
            (step.outer, step.inner)
        } else {
            return;
        };
        let normal = [ox * rise / length, oy * rise / length, up * run / length];
        let ((p, q), (t, s)) = (span.at(from), span.at(to));
        let middle = self.within(
            between(between(p, q, 0.5), between(s, t, 0.5), 0.5),
            f64::midpoint(z_from, z_to),
        );
        // Facing the eye along the line to it: an oblique camera's own test reads a side's turn
        // along the shear alone, which a plane facing mostly forward fails.
        let seen = dot(normal, self.projection.view_at(middle)) > SEEN;
        if !seen && self.behind != Behind::All {
            return;
        }
        let laid = Laid {
            at: (step.from.0 - ox * w0, step.from.1 - oy * w0),
            z: z0,
            along: [-oy, ox, 0.0],
            across: [-ox * run / length, -oy * run / length, (z1 - z0) / length],
        };
        let Some(sight) = self.sight(&laid) else {
            return;
        };
        let corners = [
            self.shown(p, z_from),
            self.shown(q, z_from),
            self.shown(s, z_to),
            self.shown(t, z_to),
        ];
        self.planes.push(Plane {
            outline: PlaneOutline::Quad(corners),
            sight,
            paint: self.paint,
            shading: Some(light),
            beneath: !seen,
        });
    }

    /// The sides of an extrusion along `outlines`, from the depth `near` back to `far`, one plane
    /// an edge, each showing `paint`.
    pub(super) fn sides(
        &mut self,
        outlines: &[Polygon],
        (near, far): (f64, f64),
        lighting: &Lighting,
        paint: PlanePaint,
    ) -> Result<(), DrawError> {
        for outline in outlines {
            for i in 0..outline.len() {
                let Side {
                    ends: (a, b),
                    along,
                    normal,
                    middle,
                    seen,
                } = self.side(outline, i, (near, far));
                if !seen && self.behind == Behind::Nothing {
                    continue;
                }
                let laid = Laid {
                    at: a,
                    z: near,
                    along,
                    across: [0.0, 0.0, -1.0],
                };
                let Some(sight) = self.sight(&laid) else {
                    continue;
                };
                // One of a translucent material seen from inside is lit as the surface facing the
                // eye.
                let inside = !seen && self.behind == Behind::All;
                let facing = if inside { normal.map(|v| -v) } else { normal };
                let light =
                    self.side_light((a, b), middle[2], |view| lighting.shade_side(facing, view))?;
                let shading = self.shaded(light);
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
        Ok(())
    }

    /// The side of the extrusion between the depths `near` and `far` along the edge of `outline`
    /// that starts at its point `i`.
    fn side(&self, outline: &Polygon, i: usize, (near, far): (f64, f64)) -> Side {
        let ends = (outline[i], outline[(i + 1) % outline.len()]);
        let (dx, dy) = (ends.1.0 - ends.0.0, ends.1.1 - ends.0.1);
        let length = libm::hypot(dx, dy).max(f64::EPSILON);
        let along = [dx / length, dy / length, 0.0];
        let normal = [along[1], -along[0], 0.0];
        let middle = self.within(between(ends.0, ends.1, 0.5), f64::midpoint(near, far));
        Side {
            ends,
            along,
            normal,
            middle,
            seen: self.projection.faces_viewer_at(normal, middle),
        }
    }

    /// Whether the solid turns away from the viewer at the point `i` of `outline`: one of the two
    /// sides that meet there between the depths of `between` faces them and one does not.
    pub(super) fn turns_away(&self, outline: &Polygon, i: usize, between: (f64, f64)) -> bool {
        let before = (i + outline.len() - 1) % outline.len();
        self.side(outline, before, between).seen != self.side(outline, i, between).seen
    }

    /// The flat facet between `corners`, which faces away from `inner`, in one `colour` whatever
    /// the light, where the camera may show it. The solid shows it through what is clear.
    pub(super) fn facet(&mut self, corners: &[Vec3], inner: Vec3, colour: ResolvedColor) {
        let [first, rest @ ..] = corners else {
            return;
        };
        let from = |p: &Vec3, to: &Vec3| [0, 1, 2].map(|k| to[k] - p[k]);
        let mut area = [0.0; 3];
        for pair in rest.windows(2) {
            let part = cross(from(first, &pair[0]), from(first, &pair[1]));
            area = [0, 1, 2].map(|k| area[k] + part[k]);
        }
        let outward = dot(area, from(&inner, first));
        let Some(normal) = unit(area.map(|v| if outward < 0.0 { -v } else { v })) else {
            return;
        };
        let count = corners.len() as f64;
        let middle = [0, 1, 2].map(|k| corners.iter().map(|corner| corner[k]).sum::<f64>() / count);
        let middle = self.within((middle[0], middle[1]), middle[2]);
        if dot(normal, self.projection.view_at(middle)) <= SEEN {
            return;
        }
        // Any two directions in it will do.
        let aside = if normal[0].abs() < 0.8 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let Some(along) = unit(cross(normal, aside)) else {
            return;
        };
        let laid = Laid {
            at: (first[0], first[1]),
            z: first[2],
            along,
            across: cross(normal, along),
        };
        let Some(sight) = self.sight(&laid) else {
            return;
        };
        let shown = corners.iter().map(|&[x, y, z]| self.shown((x, y), z));
        let outline = match <[Point; 4]>::try_from(shown.collect::<Vec<_>>()) {
            Ok(corners) => PlaneOutline::Quad(corners),
            Err(corners) => PlaneOutline::Polygons(vec![corners]),
        };
        self.planes.push(Plane {
            outline,
            sight,
            paint: PlanePaint::Colour(colour),
            shading: None,
            beneath: true,
        });
    }

    /// The light along the side from `a` to `b` at the depth `z`: `shade` seen from where the eye
    /// is of each place, one for all of them to a camera without perspective.
    fn side_light(
        &self,
        (a, b): ((f64, f64), (f64, f64)),
        z: f64,
        shade: impl Fn(Vec3) -> Shade,
    ) -> Result<FaceLight, DrawError> {
        let at = |f: f64| shade(self.projection.view_at(self.within(between(a, b, f), z)));
        let parts = if self.projection.view_varies() {
            (libm::hypot(b.0 - a.0, b.1 - a.1) / PART)
                .ceil()
                .min(MOST_PARTS)
        } else {
            1.0
        };
        let shades = if parts > 1.0 {
            let place = |part: usize| (part as f64 / parts).min(1.0);
            Shades::new(
                (0..=parts as usize)
                    .map(place)
                    .map(|f| (f, at(f)))
                    .collect(),
            )?
        } else {
            Shades::even(at(0.5))
        };
        Ok(FaceLight {
            from: a,
            to: b,
            shades,
        })
    }

    /// The solid the planes make; `None` for none.
    pub(super) fn solid(self) -> Result<Option<Solid>, DrawError> {
        if self.planes.is_empty() {
            return Ok(None);
        }
        Solid::new(self.planes, self.shades).map(Some)
    }
}

/// One side of an extrusion.
struct Side {
    /// The ends of the edge it runs along.
    ends: ((f64, f64), (f64, f64)),
    /// The direction of the edge.
    along: Vec3,
    /// The way it faces.
    normal: Vec3,
    /// Its middle, as the camera takes it.
    middle: Vec3,
    /// Whether the camera shows it from outside.
    seen: bool,
}

/// One plane of a bevel along an edge of the outline.
struct Step {
    /// Where the edge starts.
    from: (f64, f64),
    /// The way out of the solid there, and up its bevel.
    outward: (f64, f64),
    up: f64,
    /// The corners of the profile it runs between.
    outer: Place,
    inner: Place,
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

/// The point `f` of the way from `a` to `b`.
fn between(a: (f64, f64), b: (f64, f64), f: f64) -> (f64, f64) {
    (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
}
