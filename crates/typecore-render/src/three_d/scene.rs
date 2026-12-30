//! What a shape's 3D scene adds around its face, for a camera that looks straight at the face and
//! for one that moves depth on the page.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Affine, Clip, DrawError, Item, Path, Shade};

use super::bevel::{self, BevelLight, Raised};
use super::budget::{self, Solids};
use super::camera::Projection;
use super::contour::{contour, contour_of};
use super::light::{Lighting, Vec3};
use super::outline::{Cut, Outline};
use super::relief::Relief;
use super::sheen::{self, Face};
use super::sides::{self, Extrusion};
use super::spec::{BevelSpec, ThreeD};
use super::surface::{mirrored, smooth_clip, surface_shade};
use crate::polygons::Polygon;
use crate::spec::FillSpec;

/// What a shape's 3D scene adds, in the order it is painted.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Scene {
    /// Painted before the face, in the shape's own coordinates: the
    /// extrusion's sides.
    pub behind: Vec<Item>,
    /// Painted after the face, in the face's coordinates (inside
    /// [`Scene::face_transform`]): the bevel and the contour.
    pub over: Vec<Item>,
    /// The shade lighting the face (its fill and its line).
    pub face_shade: Option<Shade>,
    /// The map turning the face, its bevel and its text as the camera sees
    /// them, or `None` when the camera shows the face as it is.
    pub face_transform: Option<Affine>,
    /// The visible face (the front, or the back when the camera stands
    /// behind the shape) projected onto the page, in the shape's own
    /// coordinates: what the face is painted as in place of its geometry
    /// inside [`Scene::face_transform`], which no affine map draws exactly
    /// under perspective or from behind. `None` when the map is exact.
    pub face_path: Option<Path>,
    /// The area a projected face's fill covers where it is not
    /// [`Scene::face_path`]: past the edge, under a clear line.
    pub face_fill: Option<Path>,
    /// Painted over the projected face, in the shape's own coordinates:
    /// the face's colour across it where the eye's direction changes from
    /// point to point under perspective; `None` when the face is one
    /// colour.
    pub face_sheen: Option<Item>,
    /// Where the flat face shows when a translucent material's bevel
    /// would otherwise lie over it: the outline inset by the bevel's
    /// width, in the face's coordinates; a projected face takes it mapped
    /// by [`Scene::face_transform`], where the bevel is drawn. `None` when
    /// the bevel covers the face it lies on.
    pub face_clip: Option<Clip>,
    /// Where a projected face shows, in the shape's own coordinates.
    pub projected_clip: Option<Clip>,
}

/// The camera and the lights of a scene as the solid of one shape takes them.
#[derive(Clone, Copy)]
pub(super) struct Stage {
    pub projection: Projection,
    pub lighting: Lighting,
    /// Whether the camera sees the front of the solid.
    pub front: bool,
    /// The depth of the face it sees.
    pub plane: f64,
    /// Whether depth moves a point on the page.
    pub in_depth: bool,
}

impl Stage {
    /// The stage of `three_d` for a shape `width` by `height`.
    pub(super) fn of(three_d: &ThreeD, width: f64, height: f64) -> Self {
        let projection = Projection::of(&three_d.scene, three_d.placing, width, height);
        let lighting = Lighting::new(
            &three_d.scene.rig,
            &three_d.scene.direction,
            &three_d.shape.material,
        )
        .turned(three_d.scene.rig_rotation.as_ref());
        let front = projection.shows_front();
        Self {
            lighting: if three_d.depth() > 0.0 {
                lighting
            } else {
                lighting.without_depth()
            },
            front,
            plane: three_d.plane(front),
            in_depth: projection.turns_depth(),
            projection,
        }
    }

    /// The direction toward the eye from the middle of the face at the depth `plane`. The rig
    /// turns with the shape: a face turned by 30 or 40 degrees kept the colour it has seen
    /// straight on, so every surface is lit by its own direction in the shape's space, and seen
    /// from the eye's direction there, which moves only the specular lobes.
    pub(super) fn view(&self, plane: f64) -> Vec3 {
        self.projection.view_at([0.0, 0.0, plane])
    }

    /// The light on the face the camera sees, at its middle.
    pub(super) fn face_shade(&self) -> Shade {
        surface_shade(&self.lighting, self.front, self.view(self.plane))
    }

    /// The top and the bottom bevel of `three_d` where the camera may show them: both for one
    /// that moves depth, that of the face it sees for another.
    pub(super) fn bevels<'s>(&self, three_d: &'s ThreeD) -> [Option<&'s BevelSpec>; 2] {
        let shape = &three_d.shape;
        [
            shape
                .bevel_top
                .as_ref()
                .filter(|_| self.in_depth || self.front),
            shape
                .bevel_bottom
                .as_ref()
                .filter(|_| self.in_depth || !self.front),
        ]
    }

    /// The bevel `bevel` of the solid of `outline`, at the back when `back`, its inner side at
    /// the depth `inner`, lit.
    pub(super) fn relief<'s>(
        &'s self,
        bevel: &'s BevelSpec,
        outline: &Outline<'_>,
        back: bool,
        inner: f64,
    ) -> Relief<'s> {
        let view = self.view(inner);
        Relief {
            bevel,
            lighting: &self.lighting,
            max_width: outline.widest_bevel(),
            back,
            view: if back { mirrored(view) } else { view },
        }
    }
}

/// The scene `three_d` adds around a face whose geometry is `outline`: the lit face alone where
/// its planes are more than `solids` has left.
pub(crate) fn scene(
    three_d: &ThreeD,
    outline: &Outline<'_>,
    solids: &mut Solids<'_>,
) -> Result<Scene, DrawError> {
    let mut out = Scene::default();
    if outline.paths.is_empty() {
        return Ok(out);
    }
    let (width, height) = (outline.width, outline.height);
    let stage = Stage::of(three_d, width, height);
    let base = fill_colour(outline.fill)
        .unwrap_or_else(|| ResolvedColor::opaque(Rgb::new(0x9E, 0x9E, 0x9E)));
    out.face_shade = Some(stage.face_shade());
    out.face_transform = three_d.face_transform(width, height);
    let bevels = stage.bevels(three_d);
    let bevelled = bevels.iter().any(Option::is_some);
    let Some(cut) = Cut::of(three_d, outline, bevelled, stage.in_depth, solids)? else {
        return Ok(out);
    };
    if !solids.take(budget::planes(
        three_d,
        &cut,
        bevels,
        stage.in_depth,
        outline.line.is_some(),
    )) {
        return Ok(out);
    }
    if stage.in_depth {
        raised(three_d, outline, &stage, base, &cut, &mut out)?;
    } else {
        flat(three_d, outline, &stage, base, &cut, &mut out)?;
    }
    Ok(out)
}

/// The rest of a scene whose camera looks straight at the face: the sides as deep as the
/// extrusion and both bevels, from the face back, and the visible face's bevel flat on it.
fn flat(
    three_d: &ThreeD,
    outline: &Outline<'_>,
    stage: &Stage,
    base: ResolvedColor,
    cut: &Cut,
    out: &mut Scene,
) -> Result<(), DrawError> {
    let polygons = cut.polygons.as_slice();
    let (width, height) = (outline.width, outline.height);
    let shape = &three_d.shape;
    let (projection, lighting) = (&stage.projection, &stage.lighting);
    let (front, plane) = (stage.front, stage.plane);
    let depth = three_d.depth();
    if projection.view_varies() || !front {
        let path = sides::projected_path(polygons, projection, plane, width, height)?;
        let bare = outline.inside_line(polygons, outline.line.map_or(0.0, |l| l.outside));
        out.face_sheen = face_sheen(outline, &bare, projection, lighting, front, plane)?;
        // A legacy perspective camera draws the face where it is: only its
        // colour changes across it, so the geometry stays the face.
        if !projection.is_vanishing() {
            out.face_path = path;
            if let Some(fill) = outline.beneath(polygons) {
                out.face_fill = sides::projected_path(&fill, projection, plane, width, height)?;
            }
        }
    }
    if depth > 0.0 {
        out.behind = sides::extrusion_sides(&Extrusion {
            polygons: &cut.solid,
            projection,
            lighting,
            colour: shape
                .extrusion_color
                .unwrap_or_else(|| outline.side_colour(base)),
            seen_through: outline.shows_through(),
            near: 0.0,
            depth,
            width,
            height,
        })?;
    }
    out.over.extend(contour_of(three_d, outline, cut)?);
    let bevel = if front {
        shape.bevel_top.as_ref()
    } else {
        shape.bevel_bottom.as_ref()
    };
    if let Some(bevel) = bevel {
        let light = BevelLight {
            relief: stage.relief(bevel, outline, !front, plane),
            colour: base,
            line: outline.line.as_ref(),
        };
        let clip = outline.solid_clip(&cut.fine)?;
        if let Some(band) = bevel::bevel(&cut.fine, &light, &clip)? {
            out.over.push(band.item);
            // A clear line lies over the page past the fill, not over the
            // face below it.
            if lighting.translucent() || outline.shows_through() {
                let clip = smooth_clip(band.inner);
                out.projected_clip = Some(match out.face_transform {
                    Some(turn) => smooth_clip(clip.path.transformed(turn)),
                    None => clip.clone(),
                });
                out.face_clip = Some(clip);
            }
        }
    }
    Ok(())
}

/// The rest of a scene whose camera moves depth on the page (turned,
/// perspective, oblique or legacy perspective), built as PowerPoint 16.114
/// builds the solid (probe documents `tbevdepth` and `tbevcams`): a top
/// bevel rises from the outline, as far behind the face as it is high, to
/// the face; the sides run from there as deep as the extrusion; a bottom
/// bevel closes them to the back face. A bevel alone draws no side: a
/// matte square with a 20 pt bevel and no extrusion seen from (0, 45)
/// ended at its outline on the far side, where sides as deep as the
/// bevel drew 10 px past it, and its near edge lay where the bevel's
/// profile bulges at that depth.
fn raised(
    three_d: &ThreeD,
    outline: &Outline<'_>,
    stage: &Stage,
    base: ResolvedColor,
    cut: &Cut,
    out: &mut Scene,
) -> Result<(), DrawError> {
    let polygons = cut.polygons.as_slice();
    let (width, height) = (outline.width, outline.height);
    let shape = &three_d.shape;
    let (projection, lighting) = (&stage.projection, &stage.lighting);
    let (front, plane) = (stage.front, stage.plane);
    let top = shape.bevel_top.as_ref().map_or(0.0, |b| b.height);
    let extrusion = shape.extrusion;
    let mut pieces = Vec::new();
    if extrusion > 0.0 {
        pieces.extend(sides::extrusion_pieces(&Extrusion {
            polygons: &cut.solid,
            projection,
            lighting,
            colour: shape
                .extrusion_color
                .unwrap_or_else(|| outline.side_colour(base)),
            seen_through: outline.shows_through(),
            near: -top,
            depth: extrusion,
            width,
            height,
        })?);
    }
    let mut face_inner = None;
    for (bevel, back, outer, inner) in [
        (shape.bevel_top.as_ref(), false, -top, 0.0),
        (
            shape.bevel_bottom.as_ref(),
            true,
            -top - extrusion,
            -three_d.depth(),
        ),
    ] {
        let Some(bevel) = bevel else { continue };
        let light = BevelLight {
            relief: stage.relief(bevel, outline, back, inner),
            colour: base,
            line: outline.line.as_ref(),
        };
        let at = Raised {
            projection,
            centre: (width / 2.0, height / 2.0),
            outer,
            inner,
        };
        if let Some(band) = bevel::raised_bevel(&cut.fine, &light, &at)? {
            pieces.extend(band.pieces);
            if back != front {
                face_inner = Some((band.inner, band.inner_polygons, light.relief.width()));
            }
        }
    }
    out.behind = sides::painted(pieces);
    let face_polygons = face_inner
        .as_ref()
        .map_or(polygons, |(_, p, _)| p.as_slice());
    if projection.view_varies() || !front {
        // A face with a line is stroked along the shape's own edge and cut
        // to the part inside the bevel, one without is that part.
        let edge = if outline.line.is_some() {
            polygons
        } else {
            face_polygons
        };
        let path = |p: &[Polygon]| sides::projected_path(p, projection, plane, width, height);
        let within = face_inner
            .as_ref()
            .map_or(outline.line.map_or(0.0, |l| l.outside), |(.., width)| {
                *width
            });
        let bare = outline.inside_line(face_polygons, within);
        out.face_sheen = face_sheen(outline, &bare, projection, lighting, front, plane)?;
        // A legacy perspective camera draws the face where it is.
        if !projection.is_vanishing() {
            out.face_path = path(edge)?;
            if let Some(fill) = outline.beneath(polygons) {
                out.face_fill = path(&fill)?;
            }
            if outline.line.is_some() && face_inner.is_some() {
                out.projected_clip = path(face_polygons)?.map(smooth_clip);
            }
        }
    }
    if let Some((inner, ..)) = face_inner {
        out.face_clip = Some(smooth_clip(inner));
    }
    // The contour follows the outline where it lies in depth: in front of
    // the top bevel's edge, or of the back's from behind. PowerPoint drew
    // an oblique contour round the sheared outline, not over the bevel on
    // the face.
    let edge = if front { -top } else { -top - extrusion };
    if let Some(path) = sides::projected_path(&cut.strokes, projection, edge, width, height)? {
        out.behind.extend(contour(three_d, &[&path])?);
    }
    Ok(())
}

/// A solid face's colour across it where the eye's direction changes
/// over it, painted over `polygons`: the flat face inside the shape's line.
fn face_sheen(
    outline: &Outline<'_>,
    polygons: &[Polygon],
    projection: &Projection,
    lighting: &Lighting,
    front: bool,
    plane: f64,
) -> Result<Option<Item>, DrawError> {
    let FillSpec::Solid(colour) = outline.fill else {
        return Ok(None);
    };
    let (width, height) = (outline.width, outline.height);
    let Some(path) = sides::projected_path(polygons, projection, plane, width, height)? else {
        return Ok(None);
    };
    let face = Face {
        polygons,
        projection,
        lighting,
        front,
        plane,
        width: outline.width,
        height: outline.height,
    };
    sheen::face_sheen(&face, *colour, &path)
}

/// The shape's own fill colour, what a bevel is lit from and an
/// extrusion defaults to: a solid fill's colour, a gradient's first stop
/// as stated.
fn fill_colour(fill: &FillSpec) -> Option<ResolvedColor> {
    match fill {
        FillSpec::Solid(colour) => Some(*colour),
        FillSpec::Gradient(gradient) => gradient.stops.first().map(|stop| stop.color),
        _ => None,
    }
}
