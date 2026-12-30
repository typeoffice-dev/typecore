//! `a:scene3d` and `a:sp3d` drawn as `PowerPoint` draws them (TypeSlides
//! 1's `three_d/`).
//!
//! A 3D shape is a face seen through a camera and lit by a rig:
//!
//! | The file says | This draws |
//! | --- | --- |
//! | `a:camera` and its `a:rot` | the face turned by the camera's rotation and, through a perspective lens, drawn as the projected path of its outline; or its depth sheared onto the page by an oblique camera, or drawn toward the eye of a legacy perspective one |
//! | `a:lightRig` and `@prstMaterial` | every surface lit by the measured rig, turned by its direction or by its own `a:rot`: the face, each side and each part of a bevel by the direction it faces in the shape's own space, since the rig turns with the shape |
//! | `@extrusionH` | the sides between the face and its back, the ones facing the viewer, in the extrusion colour lit by the pair's side row as the eye sees each |
//! | `a:bevelT` | a band inside the outline whose colour follows the preset's profile; under any camera but one looking straight at the face, the profile in depth, from the outline as far behind the face as the bevel is high up to the face, the extrusion's sides starting behind it |
//! | a camera behind the shape | its back face, with `a:bevelB` as its band, in place of the front, lit by the rig's back lights |
//! | `a:ln` | paint on the solid, which ends at the line's outer side: bevel, sides and contour start there, and the line is lit by the bevel's slope |
//! | `@contourW` | a stroke around the solid's front |
//! | `@prstMaterial="legacyWireframe"` | the solid's edges alone, in black hairlines, with the contour |
//!
//! A shape with an `a:sp3d` and no `a:scene3d` is drawn flat: that is
//! what PowerPoint drew for a bevel with no scene. The numbers are rows of
//! [`table`].
//!
//! # What it does not do
//!
//! Under a perspective camera the face's text, picture fill and bevel
//! keep the nearest affine matrix, since a display list has no projective
//! one. Straight on a bevel lies flat on its face, the sides run the whole
//! depth, and `a:bevelB` is drawn only when the camera shows the back.

mod backdrop;
mod bevel;
mod body;
mod budget;
pub(crate) mod camera;
mod compose;
mod contour;
mod light;
mod outline;
mod scene;
mod sheen;
mod sides;
mod slope;
pub mod spec;
mod surface;
/// The preset rows; a chart style bar's bevel reads its profile through
/// [`table::bevel_slopes`] and [`table::BEVEL_SAMPLES`].
pub(crate) mod table;
mod wire;
pub(crate) mod words;

#[cfg(test)]
mod tests;

use typecore_draw::{Affine, Clip, DrawError, EdgeMode, FillRule, Group, Item, Path};

use crate::spec::FillSpec;
use camera::Projection;
use outline::Outline;
use scene::scene;
use surface::{clipped, lit};

pub use body::Line;
pub(crate) use body::whole;
pub(crate) use budget::PAGE_PLANES;
pub use budget::Solids;
pub use compose::{Solid, compose};
pub use spec::{ThreeD, of_cell, read};

impl ThreeD {
    /// The map turning a face `w` by `h` (and its text) as the camera sees
    /// it: what the shape's text is drawn under, after the scene's own
    /// items. `None` when the camera shows the face as it is.
    pub(crate) fn face_transform(&self, w: f64, h: f64) -> Option<Affine> {
        let projection = Projection::of(&self.scene, self.placing, w, h);
        let front = projection.shows_front();
        if projection.is_perspective() || !front {
            Some(Affine::new(projection.plane_matrix(
                w,
                h,
                self.plane(front),
            )))
        } else {
            projection.face_matrix(w, h).map(Affine::new)
        }
    }

    /// Whether the shape is a solid: it has a depth, a bevel or a contour,
    /// and not only a camera and lights.
    pub(crate) fn is_solid(&self) -> bool {
        let s = &self.shape;
        s.extrusion > 0.0
            || s.contour_width > 0.0
            || s.bevel_top.is_some()
            || s.bevel_bottom.is_some()
    }

    /// How far the extrusion and both bevels reach behind the face.
    fn depth(&self) -> f64 {
        let s = &self.shape;
        s.extrusion
            + s.bevel_top.as_ref().map_or(0.0, |b| b.height)
            + s.bevel_bottom.as_ref().map_or(0.0, |b| b.height)
    }

    /// The plane of the face the camera sees: the front, or the back as
    /// far back as the extrusion and both bevels reach.
    fn plane(&self, front: bool) -> f64 {
        if front { 0.0 } else { -self.depth() }
    }
}

/// `face`, the items painting the flat `path` (its fill in `fill`) in a box `w` by `h` px,
/// drawn inside `three_d`'s scene: the sides behind it, the face lit, its bevel over it. For
/// a drawing that is no shape, such as a chart's 3D bubble.
pub(crate) fn lit_face(
    three_d: &ThreeD,
    path: &Path,
    fill: &FillSpec,
    (width, height): (f64, f64),
    face: Vec<Item>,
    solids: &mut Solids<'_>,
) -> Result<Vec<Item>, DrawError> {
    let clip = Clip {
        path: path.clone(),
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    };
    let paths = [path];
    let outline = Outline {
        paths: &paths,
        strokes: &paths,
        clip: &clip,
        fill,
        line: None,
        width,
        height,
    };
    let scene = scene(three_d, &outline, solids)?;
    let mut out = scene.behind;
    let mut inner = clipped(lit(face, scene.face_shade)?, scene.face_clip);
    inner.extend(scene.over);
    match scene.face_transform {
        Some(transform) if !inner.is_empty() => {
            let mut group = Group::new(inner);
            group.transform = transform;
            out.push(Item::Group(group));
        }
        _ => out.extend(inner),
    }
    Ok(out)
}
