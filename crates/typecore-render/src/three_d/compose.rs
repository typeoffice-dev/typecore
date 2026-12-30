//! A shape's face drawn inside its 3D scene: the extrusion behind it, the
//! face lit (or its projected outline, shaded across it), then the bevel
//! and the contour in the face's turn.

use typecore_draw::{Clip, DisplayList, DrawError, EdgeMode, FillRule, Group, Item, Path};
use typecore_model::schema::a::PresetMaterialType;

use super::body::Line;
use super::budget::Solids;
use super::outline::Outline;
use super::scene::scene;
use super::spec::ThreeD;
use super::surface::{clipped, lit};
use super::wire;
use crate::error::RenderError;
use crate::geometry::Drawn;
use crate::polygons::path_of;
use crate::shape::face::{Face, is_clipped_picture};
use crate::spec::FillSpec;

/// What a shape's scene is raised and lit from besides its face.
pub struct Solid<'a> {
    /// The outline the scene extrudes, where it is not all the shape draws
    /// ([`crate::geometry::Geometry::drawn_extruded`]): the rest lies flat
    /// on the face.
    pub outline: Option<&'a Path>,
    /// The shape's own fill.
    pub fill: &'a FillSpec,
    /// The shape's line, which the solid is raised with.
    pub line: Option<Line>,
}

/// `face` drawn over `drawn` inside `three_d`'s scene, `body` saying what is
/// raised. The shape's text goes after these items, under
/// [`ThreeD::face_transform`].
pub fn compose(
    three_d: &ThreeD,
    face: &Face<'_>,
    drawn: &Drawn,
    body: &Solid<'_>,
    list: &mut DisplayList,
    solids: &mut Solids<'_>,
) -> Result<Vec<Item>, RenderError> {
    let (width, height) = face.placement.size.unwrap_or((0.0, 0.0));
    let (solid, line) = (body.outline, body.line);
    let (paths, strokes): (Vec<&Path>, Vec<&Path>) = match (solid, drawn) {
        (Some(solid), Drawn::Layers { strokes, .. }) => (vec![solid], strokes.iter().collect()),
        (_, Drawn::Single(path)) => (vec![path], vec![path]),
        (_, Drawn::Layers { fills, strokes }) => (
            fills
                .iter()
                .map(|(path, _)| path)
                .chain(strokes.iter())
                .collect(),
            strokes.iter().collect(),
        ),
    };
    let clip = Clip {
        path: face.clip.clone(),
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    };
    let outline = Outline {
        paths: &paths,
        strokes: &strokes,
        clip: &clip,
        fill: body.fill,
        line,
        width,
        height,
    };
    if three_d.shape.material == PresetMaterialType::LegacyWireframe {
        return match wire::wireframe(three_d, &outline, solids)? {
            Some(wires) => Ok(wires),
            None => face.items(drawn, list, solids.notes),
        };
    }
    let scene = scene(three_d, &outline, solids)?;
    let beneath = fill_beneath(&outline, drawn, solids)?;
    let drawn = beneath.as_ref().unwrap_or(drawn);
    if scene.face_shade.is_none() {
        return face.items(drawn, list, solids.notes);
    }
    let mut out = scene.behind;
    // Under perspective, or seen from behind, the face is its projected
    // outline: no affine map draws it where PowerPoint does. A picture
    // fill keeps the nearest map, which is what it can be drawn with.
    let picture = face.background.is_none() && is_clipped_picture(face.fill).is_some();
    let projected = scene.face_path.filter(|_| !picture);
    let mut sheen = scene.face_sheen;
    // A translucent face is one surface over the page: its colour across
    // it is drawn in place of its fill, not over it, which would cover the
    // page twice. Its line is drawn over it as before.
    let translucent = scene.face_shade.is_some_and(|shade| shade.translucent());
    let sheen_alone = translucent && sheen.is_some() && face.background.is_none();
    let unfilled = FillSpec::None;
    let fill = if sheen_alone { &unfilled } else { face.fill };
    let shown = |items: Vec<Item>, sheen: Option<Item>| -> Result<Vec<Item>, RenderError> {
        let lit = lit(items, scene.face_shade)?;
        Ok(if sheen_alone {
            sheen.into_iter().chain(lit).collect()
        } else {
            lit.into_iter().chain(sheen).collect()
        })
    };
    if let Some(path) = &projected {
        let flat = Face {
            fill,
            background: face.background,
            outline: face.outline,
            placement: face.placement,
            stroke_scale: face.stroke_scale,
            drawing_defaults: face.drawing_defaults,
            crisp: false,
            outline_edges: EdgeMode::Smooth,
            align: face.align,
            clip: path.clone(),
            growth: &[],
            sampled_line: false,
        };
        let drawn = match &scene.face_fill {
            Some(fill) => Drawn::Layers {
                fills: vec![(fill.clone(), None)],
                strokes: vec![path.clone()],
            },
            None => Drawn::Single(path.clone()),
        };
        let items = flat.items(&drawn, list, solids.notes)?;
        let shown = shown(items, sheen.take())?;
        // A translucent bevel lies over the page, not over the face: the
        // projected face stops at the bevel's inner outline.
        out.extend(clipped(shown, scene.projected_clip.clone()));
    }
    let mut inner = if projected.is_none() {
        let in_place = Face {
            fill,
            background: face.background,
            outline: face.outline,
            placement: face.placement,
            stroke_scale: face.stroke_scale,
            drawing_defaults: face.drawing_defaults,
            crisp: face.crisp,
            outline_edges: face.outline_edges,
            align: face.align,
            clip: face.clip.clone(),
            growth: face.growth,
            sampled_line: face.sampled_line,
        };
        // A face drawn where it is (a legacy perspective camera) takes its
        // colour across it over the lit face.
        clipped(
            shown(in_place.items(drawn, list, solids.notes)?, sheen.take())?,
            scene.face_clip.clone(),
        )
    } else {
        // The paths left flat on a projected face lie on it under the
        // face's turn, lit as the face is.
        match (solid, drawn) {
            (Some(_), Drawn::Layers { fills, .. }) if fills.len() > 1 => {
                let decals = Drawn::Layers {
                    fills: fills[1..].to_vec(),
                    strokes: Vec::new(),
                };
                let on_face = Face {
                    fill,
                    background: face.background,
                    outline: None,
                    placement: face.placement,
                    stroke_scale: face.stroke_scale,
                    drawing_defaults: face.drawing_defaults,
                    crisp: false,
                    outline_edges: EdgeMode::Smooth,
                    align: face.align,
                    clip: face.clip.clone(),
                    growth: &[],
                    sampled_line: false,
                };
                lit(
                    on_face.items(&decals, list, solids.notes)?,
                    scene.face_shade,
                )?
            }
            _ => Vec::new(),
        }
    };
    inner.extend(scene.over);
    // A turned camera turns the face, its bevel and its text together:
    // PowerPoint narrowed a 40 pt word on a face turned by 40 degrees to
    // the face's own cos 40.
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

/// `drawn` with its fill reaching as far past the shape's edge as a solid's
/// does under its line, which shows where the line is clear; `None` where
/// nothing shows of it, or `solids` has too few planes left to cut the edge.
fn fill_beneath(
    outline: &Outline<'_>,
    drawn: &Drawn,
    solids: &mut Solids<'_>,
) -> Result<Option<Drawn>, DrawError> {
    let Drawn::Single(edge) = drawn else {
        return Ok(None);
    };
    if !outline.shows_beneath() {
        return Ok(None);
    }
    let Some(mut cutting) = solids.cutting() else {
        return Ok(None);
    };
    let fine = outline.fine(&[edge], &mut cutting)?;
    let Some(fine) = fine.filter(|fine| cutting.look(fine, 1)) else {
        solids.refuse();
        return Ok(None);
    };
    solids.cut(&cutting);
    let Some(fill) = outline.beneath(&fine) else {
        return Ok(None);
    };
    Ok(path_of(&fill)?.map(|fill| Drawn::Layers {
        fills: vec![(fill, None)],
        strokes: vec![edge.clone()],
    }))
}
