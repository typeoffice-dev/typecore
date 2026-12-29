//! A text body's own 3D format (`a:bodyPr/a:scene3d` with `a:sp3d`): each
//! run's glyph outlines drawn as one 3D shape in the body's scene, their
//! extrusion, bevel and contour lit as a shape's are; and a flat text body
//! (`a:bodyPr/a:flatTx`) on a 3D shape, its words drawn flat.
//!
//! Measured in PowerPoint 16.114 (`testing/powerpoint-probes/three-d-placement`,
//! `text`): an extruded or bevelled body drew each glyph as a solid seen
//! through the body's camera, in the run's colour, unless the shape stated
//! a scene of its own; a flat body drew the words unturned on a turned face.

use std::mem;

use typecore_draw::{Affine, DrawError, Group, Item, Paint, Path, PathBuilder, Point, Rect};
use typecore_font::OutlineCommand;
use typecore_model::resolve::AppliedBody;
use typecore_model::schema::a;
use typecore_text::outline::{outline_bounds, run_outline};

use super::budget::Solids;
use super::camera::Placing;
use super::lit_face;
use super::spec::{ShapeSpec, ThreeD, scene_spec, shape_spec};
use crate::error::RenderError;
use crate::spec::{FillSpec, Paints};
use crate::text::Faces;

/// The body's own 3D format, or `None` without an `a:scene3d` in its
/// `a:bodyPr` (a body's `a:sp3d` alone draws flat, as a shape's does).
pub(crate) fn read(
    paints: &Paints<'_>,
    body: &AppliedBody<'_>,
) -> Result<Option<ThreeD>, RenderError> {
    let Some(scene) = body.scene3d.as_ref() else {
        return Ok(None);
    };
    let shape = match body.shape3d.as_ref().map(|s| s.value) {
        Some(a::TextBodyPropertiesChoice2Choice::Sp3d(sp3d)) => shape_spec(paints, sp3d, None)?,
        _ => ShapeSpec::default(),
    };
    // A body's `@z` moves nothing: PowerPoint drew a body lifted by half an
    // inch where it drew the unlifted one, under every camera measured.
    Ok(Some(ThreeD {
        scene: scene_spec(scene.value),
        shape: ShapeSpec { lift: 0.0, ..shape },
        placing: Placing::default(),
    }))
}

/// Whether the body states `a:flatTx`: its words are drawn flat, where a
/// shape without a scene draws them. PowerPoint 16.114 drew them so under
/// `isometricTopUp`, `perspectiveFront` and `obliqueTopRight` for every
/// `@z` from -1 to 2 inches, on a face with and without depth
/// (`three-d-placement`, `flat`).
pub(crate) fn is_flat(body: &AppliedBody<'_>) -> bool {
    matches!(
        body.shape3d.as_ref().map(|s| s.value),
        Some(a::TextBodyPropertiesChoice2Choice::FlatTx(_))
    )
}

fn path_of(commands: &[OutlineCommand]) -> Result<Option<Path>, DrawError> {
    if commands.is_empty() {
        return Ok(None);
    }
    let mut b = PathBuilder::new();
    for command in commands {
        match *command {
            OutlineCommand::MoveTo(x, y) => b.move_to(x, y),
            OutlineCommand::LineTo(x, y) => b.line_to(x, y),
            OutlineCommand::QuadTo(cx, cy, x, y) => b.quad_to(Point::new(cx, cy), Point::new(x, y)),
            OutlineCommand::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                b.cubic_to(Point::new(c1x, c1y), Point::new(c2x, c2y), Point::new(x, y))
            }
            OutlineCommand::Close => b.close(),
        };
    }
    b.finish().map(Some)
}

/// `words`, drawn in a text body, with each glyph run made a solid of
/// `three_d`: the run's outlines are the face, lit from the run's colour.
/// The solids stand in the box the glyphs' outlines cover, which the camera
/// turns about and sizes its perspective by: PowerPoint turned an extruded
/// word under `isometricTopUp` about the middle of its ink, not of its
/// body. A run whose glyphs have no outline, or whose fill is not one
/// colour, is drawn as it is.
pub(crate) fn solid_words(
    faces: &Faces,
    words: Vec<Item>,
    three_d: &ThreeD,
    solids: &mut Solids<'_>,
) -> Result<Vec<Item>, RenderError> {
    let mut ink: Option<Rect> = None;
    for item in &words {
        ink_of(faces, item, Affine::IDENTITY, &mut ink);
    }
    let Some(ink) = ink.filter(|b| b.width > 0.0 && b.height > 0.0) else {
        return Ok(words);
    };
    let to_ink = Affine::translate(-ink.x, -ink.y);
    let size = (ink.width, ink.height);
    let mut out = Vec::new();
    for item in words {
        out.extend(solid_item(faces, item, three_d, size, to_ink, solids)?);
    }
    Ok(out)
}

/// The box `item`'s glyph outlines cover in the body, added to `ink`.
fn ink_of(faces: &Faces, item: &Item, to_body: Affine, ink: &mut Option<Rect>) {
    match item {
        Item::Group(group) => {
            let inner = to_body.then(group.transform);
            for child in &group.items {
                ink_of(faces, child, inner, ink);
            }
        }
        Item::Glyphs(run) => {
            let Some(face) = faces.as_slice().get(run.face().index()) else {
                return;
            };
            if let Some(b) = outline_bounds(&run_outline(run, face)) {
                let b = to_body.covering(b);
                *ink = Some(ink.map_or(b, |i| i.union(b)));
            }
        }
        _ => {}
    }
}

fn solid_item(
    faces: &Faces,
    item: Item,
    three_d: &ThreeD,
    size: (f64, f64),
    to_body: Affine,
    solids: &mut Solids<'_>,
) -> Result<Vec<Item>, RenderError> {
    match item {
        Item::Group(mut group) => {
            let inner = to_body.then(group.transform);
            let items = mem::take(&mut group.items);
            let mut out = Vec::new();
            for child in items {
                out.extend(solid_item(faces, child, three_d, size, inner, solids)?);
            }
            group.items = out;
            Ok(vec![Item::Group(group)])
        }
        Item::Glyphs(run) => {
            let colour = match run.fill.as_ref().map(|f| &f.paint) {
                Some(Paint::Solid(c)) => *c,
                _ => return Ok(vec![Item::Glyphs(run)]),
            };
            let Some(face) = faces.as_slice().get(run.face().index()) else {
                return Ok(vec![Item::Glyphs(run)]);
            };
            let Some(path) = path_of(&run_outline(&run, face))? else {
                return Ok(vec![Item::Glyphs(run)]);
            };
            // The scene stands in the ink's box; the run's own map puts
            // its outlines there and is undone around the solid.
            let Some(back) = to_body.inverse() else {
                return Ok(vec![Item::Glyphs(run)]);
            };
            let fill = FillSpec::Solid(colour);
            let solid = lit_face(
                three_d,
                &path.transformed(to_body),
                &fill,
                size,
                vec![in_body(Item::Glyphs(run), to_body)],
                solids,
            )?;
            let mut group = Group::new(solid);
            group.transform = back;
            Ok(vec![Item::Group(group)])
        }
        other => Ok(vec![other]),
    }
}

/// `item` drawn in the body's box: wrapped in the map that puts it there.
fn in_body(item: Item, to_body: Affine) -> Item {
    if to_body == Affine::IDENTITY {
        return item;
    }
    let mut group = Group::new(vec![item]);
    group.transform = to_body;
    Item::Group(group)
}
