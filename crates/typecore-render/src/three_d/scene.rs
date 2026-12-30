//! What a shape's 3D scene adds to a face the camera looks straight at, or shows alone.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Affine, Clip, DrawError, Item, Path, Shade};

use super::bevel::{self, BevelLight};
use super::budget::{self, Solids};
use super::camera::Projection;
use super::contour::contour_of;
use super::light::{Lighting, Vec3};
use super::outline::{Cut, Outline};
use super::relief::Relief;
use super::sheen::{self, Face};
use super::spec::{BevelSpec, ThreeD};
use super::surface::{mirrored, projected_path, smooth_clip, surface_shade};
use crate::polygons::Polygon;
use crate::spec::FillSpec;

/// What a shape's 3D scene adds, in the order it is painted.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Scene {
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
    /// Painted over the projected face, in the shape's own coordinates:
    /// the face's colour across it where the eye's direction changes from
    /// point to point under perspective; `None` when the face is one
    /// colour.
    pub face_sheen: Option<Item>,
    /// Where the flat face shows when a translucent material's bevel
    /// would otherwise lie over it: the outline inset by the bevel's
    /// width, in the face's coordinates. `None` when the bevel covers the
    /// face it lies on.
    pub face_clip: Option<Clip>,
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

/// The scene `three_d` adds around a face whose geometry is `outline`, for a camera that looks
/// straight at the face, or one that shows no more than the face of a shape the scene does not
/// raise: the lit face alone where its planes are more than `solids` has left.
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
    let (projection, lighting) = (&stage.projection, &stage.lighting);
    let (front, plane) = (stage.front, stage.plane);
    out.face_shade = Some(stage.face_shade());
    out.face_transform = three_d.face_transform(width, height);
    let bevel = three_d.shape.bevel_top.as_ref();
    let Some(cut) = Cut::of(three_d, outline, bevel.is_some(), false, solids)? else {
        return Ok(out);
    };
    if !solids.take(budget::flat(&cut)) {
        return Ok(out);
    }
    if projection.view_varies() || !front {
        out.face_sheen = face_sheen(outline, &cut.polygons, projection, lighting, front, plane)?;
        // A legacy perspective camera draws the face where it is: only its
        // colour changes across it, so the geometry stays the face.
        if !projection.is_vanishing() {
            out.face_path = projected_path(&cut.polygons, projection, plane, width, height)?;
        }
    }
    out.over.extend(contour_of(three_d, outline, &cut)?);
    if let Some(bevel) = bevel {
        let light = BevelLight {
            relief: stage.relief(bevel, outline, false, plane),
            colour: fill_colour(outline.fill)
                .unwrap_or_else(|| ResolvedColor::opaque(Rgb::new(0x9E, 0x9E, 0x9E))),
            line: outline.line.as_ref(),
        };
        let clip = outline.solid_clip(&cut.fine)?;
        if let Some(band) = bevel::bevel(&cut.fine, &light, &clip)? {
            out.over.push(band.item);
            if lighting.translucent() {
                out.face_clip = Some(smooth_clip(band.inner));
            }
        }
    }
    Ok(out)
}

/// A solid face's colour across it where the eye's direction changes
/// over it, painted over `polygons`: the flat face.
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
    let Some(path) = projected_path(polygons, projection, plane, width, height)? else {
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

/// The shape's own fill colour, what a bevel is lit from: a solid fill's
/// colour, a gradient's first stop as stated.
fn fill_colour(fill: &FillSpec) -> Option<ResolvedColor> {
    match fill {
        FillSpec::Solid(colour) => Some(*colour),
        FillSpec::Gradient(gradient) => gradient.stops.first().map(|stop| stop.color),
        _ => None,
    }
}
