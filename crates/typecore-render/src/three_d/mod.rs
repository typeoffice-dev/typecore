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
//! | a picture, a gradient or a pattern | the shape as it is drawn flat, laid over the planes of its solid straight through their depth, each lit by where it faces and seen as the lens shows it ([`laid`]) |
//! | a line with ends | a solid raised from what the line covers, its caps and its heads with it, and one filled from what each stretch of it bounds with its chord ([`open`]) |
//! | `@contourW` | tubes along the edges of the solid: the outlines of its front and its back, and between them the edges where the outline bends and where a curve turns away from the viewer ([`contour`]) |
//! | `@prstMaterial="legacyWireframe"` | the solid's edges alone, in black hairlines, with the contour |
//!
//! A shape with an `a:sp3d` and no `a:scene3d` is drawn flat: that is
//! what PowerPoint drew for a bevel with no scene. The numbers are rows of
//! [`table`].
//!
//! # What it does not do
//!
//! Under a perspective camera the text on a face keeps the nearest affine
//! matrix.

mod backdrop;
mod bevel;
mod body;
mod budget;
pub(crate) mod camera;
pub(crate) mod coats;
mod compose;
mod contour;
mod laid;
mod light;
mod look;
mod open;
mod outline;
mod planes;
mod relief;
mod scene;
mod sheen;
mod slope;
pub mod spec;
mod surface;
mod table;
mod wave;
mod wire;
pub(crate) mod words;

#[cfg(test)]
mod tests;

use typecore_draw::{Affine, DrawError, Group, Item, Path};

use crate::spec::FillSpec;
use camera::{Placing, Projection};
use contour::Contour;
use laid::{raised, sheet};
use look::past_edge;
use scene::{Stage, scene};
use spec::BevelSpec;
use surface::{clipped, lit, smooth_clip};
use table::bevel_heights;

pub(crate) use backdrop::Backdrop;
pub use body::Line;
pub(crate) use body::whole;
pub(crate) use budget::PAGE_PLANES;
pub use budget::Solids;
pub(crate) use compose::{Shown, composed, unraised};
pub use compose::{Solid, compose};
pub(crate) use look::PictureLook;
pub(crate) use open::{Open, bounded, has_ends};
pub(crate) use outline::Outline;
pub use spec::{ThreeD, of_cell, read};

impl ThreeD {
    /// The map turning a face `w` by `h` (and its text) as the camera sees
    /// it: what the shape's text is drawn under, after the scene's own
    /// items. `None` when the camera shows the face as it is.
    pub(crate) fn face_transform(&self, w: f64, h: f64) -> Option<Affine> {
        let projection = self.projection(w, h);
        let front = projection.shows_front();
        let plane = self.plane(front);
        let moved = plane != 0.0 && projection.turns_depth();
        if projection.is_perspective() || !front || moved {
            Some(Affine::new(projection.plane_matrix(w, h, plane)))
        } else {
            projection.face_matrix(w, h).map(Affine::new)
        }
    }

    /// Whether what the camera shows of a shape `w` by `h` depends on where it looks.
    pub(crate) fn has_pivot(&self, w: f64, h: f64) -> bool {
        self.projection(w, h).has_pivot()
    }

    /// The projection its camera gives a shape `w` by `h`. The solid stands as far behind the plane
    /// of the page as its contour reaches past its front: PowerPoint 16.114 moved a box back by
    /// half the width of its contour, less the height of a bevel round its front
    /// (`testing/powerpoint-probes/three-d-kinds`, `edges`).
    fn projection(&self, w: f64, h: f64) -> Projection {
        let as_placed = Projection::of(&self.scene, self.placing, w, h);
        let past = Contour::of(self).map_or(0.0, |contour| contour.radius + self.walls().0);
        if past <= 0.0 || !as_placed.turns_depth() {
            return as_placed;
        }
        let placing = Placing {
            lift: self.placing.lift - past,
            ..self.placing
        };
        Projection {
            placing,
            ..as_placed
        }
    }

    /// The depths the sides of the extrusion run between: from the outline of the top bevel to
    /// that of the bottom one.
    fn walls(&self) -> (f64, f64) {
        let shape = &self.shape;
        let near = -shape.bevel_top.as_ref().map_or(0.0, |bevel| bevel.height);
        (near, near - shape.extrusion)
    }

    /// Has the camera look at the point `x` and `y` px from the middle of the shape's box.
    pub(crate) fn look_at(&mut self, (x, y): (f64, f64)) {
        // The middle of the scene is where the camera looks.
        self.placing.xy[4] -= x;
        self.placing.xy[5] -= y;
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

    /// Whether the camera leaves a face `w` by `h` where it is and shows nothing behind it, and the material
    /// lets nothing through, so that a flat drawing is lit coat by coat ([`coats::coated`]).
    pub(crate) fn looks_straight(&self, w: f64, h: f64) -> bool {
        let stage = Stage::of(self, w, h);
        let turned =
            stage.in_depth || stage.projection.view_varies() || self.face_transform(w, h).is_some();
        stage.front && !turned && !stage.lighting.translucent()
    }

    /// How far the extrusion and both bevels reach behind the highest place of the front.
    fn depth(&self) -> f64 {
        let s = &self.shape;
        s.extrusion
            + s.bevel_top.as_ref().map_or(0.0, |b| b.height)
            + s.bevel_bottom.as_ref().map_or(0.0, |b| b.height)
    }

    /// The plane of the face the camera sees, the front or the back: as far
    /// below the highest place of the bevel around it as that ends.
    fn plane(&self, front: bool) -> f64 {
        let below = |bevel: &Option<BevelSpec>| {
            bevel.as_ref().map_or(0.0, |bevel| {
                let end = bevel_heights(&bevel.preset).last();
                end.map_or(0.0, |(_, height)| height * bevel.height)
            })
        };
        if front {
            below(&self.shape.bevel_top)
        } else {
            -self.depth() - below(&self.shape.bevel_bottom)
        }
    }
}

/// `drawing`, all an element shows flat in its box of `size`, in the scene `three_d`, which raises
/// nothing.
pub(crate) fn on_sheet(
    three_d: &ThreeD,
    drawing: Vec<Item>,
    size: (f64, f64),
) -> Result<Vec<Item>, DrawError> {
    sheet(three_d, &Stage::of(three_d, size.0, size.1), drawing, size)
}

/// `face`, the items painting the flat `path` (its fill in `fill`) in a box `w` by `h` px,
/// drawn inside `three_d`'s scene: over its solid where the camera moves depth on the page, else
/// lit with its bevel over it. For a drawing that is no shape, such as a chart's 3D bubble.
pub(crate) fn lit_face(
    three_d: &ThreeD,
    path: &Path,
    fill: &FillSpec,
    (width, height): (f64, f64),
    face: Vec<Item>,
    solids: &mut Solids<'_>,
) -> Result<Vec<Item>, DrawError> {
    let clip = smooth_clip(path.clone());
    let paths = [path];
    let outline = Outline {
        paths: &paths,
        clip: &clip,
        fill,
        line: None,
        widest: None,
        width,
        height,
    };
    lit_in(three_d, &outline, face, solids)
}

/// `face`, the items painting `outline` flat, drawn inside `three_d`'s scene as [`lit_face`] draws it.
pub(crate) fn lit_in(
    three_d: &ThreeD,
    outline: &Outline<'_>,
    face: Vec<Item>,
    solids: &mut Solids<'_>,
) -> Result<Vec<Item>, DrawError> {
    let size = (outline.width, outline.height);
    let stage = Stage::of(three_d, size.0, size.1);
    if three_d.is_solid() && stage.in_depth {
        let past = past_edge(face.clone())?;
        return match raised(three_d, &stage, outline, past, solids)? {
            Some(items) => Ok(items),
            None => sheet(three_d, &stage, face, size),
        };
    }
    let scene = scene(three_d, outline, solids)?;
    let mut inner = clipped(lit(face, scene.face_shade)?, scene.face_clip);
    inner.extend(scene.over);
    match scene.face_transform {
        Some(transform) if !inner.is_empty() => {
            let mut group = Group::new(inner);
            group.transform = transform;
            Ok(vec![Item::Group(group)])
        }
        _ => Ok(inner),
    }
}
