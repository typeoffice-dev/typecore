//! A shape's face drawn inside its 3D scene: the extrusion behind it, the
//! face lit (or its projected outline, shaded across it), then the bevel
//! and the contour in the face's turn.

use slideglance_draw::{Clip, DisplayList, EdgeMode, FillRule, Group, Item, Path};
use typecore_model::schema::a::PresetMaterialType;

use super::{Outline, ThreeD, clipped, lit, scene, wire};
use crate::error::RenderError;
use crate::fill::Notes;
use crate::geometry::Drawn;
use crate::shape::face::{Face, is_clipped_picture};
use crate::spec::FillSpec;

/// `face` drawn over `drawn` inside `three_d`'s scene; `fill` is the
/// shape's own fill, which the scene is lit from. `solid`, when given, is
/// the outline the scene extrudes ([`crate::geometry::Geometry::drawn_extruded`]),
/// the rest of `drawn` lying flat on the face. The shape's text goes after
/// these items, under [`ThreeD::face_transform`].
pub fn compose(
    three_d: &ThreeD,
    face: &Face<'_>,
    drawn: &Drawn,
    solid: Option<&Path>,
    fill: &FillSpec,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let (width, height) = face.placement.size.unwrap_or((0.0, 0.0));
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
        fill,
        width,
        height,
    };
    if three_d.shape.material == PresetMaterialType::LegacyWireframe {
        return Ok(wire::wireframe(three_d, &outline)?);
    }
    let scene = scene(three_d, &outline)?;
    if scene.face_shade.is_none() {
        return face.items(drawn, list, notes);
    }
    let mut out = scene.behind;
    // Under perspective, or seen from behind, the face is its projected
    // outline: no affine map draws it where PowerPoint does. A picture
    // fill keeps the nearest map, which is what it can be drawn with.
    let picture = face.background.is_none() && is_clipped_picture(face.fill).is_some();
    let projected = scene.face_path.filter(|_| !picture);
    let mut sheen = scene.face_sheen;
    // A translucent face is one surface over the slide: its colour across
    // it is drawn in place of its fill, not over it, which would cover the
    // slide twice. Its line is drawn over it as before.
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
        let items = flat.items(&Drawn::Single(path.clone()), list, notes)?;
        let shown = shown(items, sheen.take())?;
        // A translucent bevel lies over the slide, not over the face: the
        // projected face stops at the bevel's inner outline, placed by the
        // map the bevel is drawn under. A bevel drawn in depth has already
        // cut the projected face to its inner outline.
        let clip = scene
            .face_clip
            .clone()
            .filter(|_| !scene.raised)
            .map(|clip| match scene.face_transform {
                Some(transform) => Clip {
                    path: clip.path.transformed(transform),
                    ..clip
                },
                None => clip,
            });
        out.extend(clipped(shown, clip));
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
            shown(in_place.items(drawn, list, notes)?, sheen.take())?,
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
                lit(on_face.items(&decals, list, notes)?, scene.face_shade)?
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
