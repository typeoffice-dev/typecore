//! A shape's face drawn inside its 3D scene.
//!
//! A shape of one colour with a line of one colour is drawn from the planes of its solid: the
//! extrusion behind it, the face lit (or its projected outline, shaded across it), then the bevel
//! and the contour in the face's turn. Whatever else a shape shows is laid over its solid
//! ([`super::laid`]).

use typecore_draw::{Affine, DisplayList, EdgeMode, Group, Item, Path};
use typecore_model::schema::a::PresetMaterialType;

use super::body::Line;
use super::budget::Solids;
use super::camera::Projection;
use super::laid::laid;
use super::look::{Look, PictureLook, Reach};
use super::open::{Open, has_ends};
use super::outline::Outline;
use super::scene::scene;
use super::spec::ThreeD;
use super::surface::{clipped, lit, smooth_clip};
use super::wire;
use crate::error::RenderError;
use crate::fill::Notes;
use crate::geometry::Drawn;
use crate::polygons::path_of;
use crate::shape::face::Face;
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

/// What a shape shows besides its face, and how it stands before the camera.
#[derive(Clone, Copy, Default)]
pub(crate) struct Shown<'a> {
    /// The picture between its fill and its line.
    pub picture: Option<PictureLook<'a>>,
    /// Its flip in its box.
    pub flip: Affine,
    /// What is raised in place of its outline where its line has ends.
    pub open: Option<&'a Open>,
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
    composed(three_d, face, drawn, body, Shown::default(), list, solids)
}

/// [`compose`] for a shape that shows `shown` besides its face, both `face` and `drawn` in its own
/// box.
pub(crate) fn composed(
    three_d: &ThreeD,
    face: &Face<'_>,
    drawn: &Drawn,
    body: &Solid<'_>,
    shown: Shown<'_>,
    list: &mut DisplayList,
    solids: &mut Solids<'_>,
) -> Result<Vec<Item>, RenderError> {
    let (width, height) = face.placement.size.unwrap_or((0.0, 0.0));
    let over = shown.open.map(|open| open.over(face));
    let look = Look {
        face: over.as_ref().unwrap_or(face),
        drawn,
        picture: shown.picture,
        flip: shown.flip,
    };
    // The camera sees the shape flipped in its box.
    let seen = drawn.clone().transformed(shown.flip);
    let solid = match shown.open {
        Some(open) => Some(open.outline()),
        None => body.outline,
    }
    .map(|path| path.transformed(shown.flip));
    let (paths, strokes): (Vec<&Path>, Vec<&Path>) = match (&solid, &seen) {
        (Some(solid), _) if shown.open.is_some() => (vec![solid], vec![solid]),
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
    let clip = smooth_clip(match &solid {
        Some(solid) if shown.open.is_some() => solid.clone(),
        _ => face.clip.transformed(shown.flip),
    });
    let outline = Outline {
        paths: &paths,
        strokes: &strokes,
        clip: &clip,
        fill: body.fill,
        line: body.line.filter(|_| !shown.open.is_some_and(Open::is_line)),
        widest: shown.open.and_then(Open::widest_bevel),
        width,
        height,
    };
    if three_d.shape.material == PresetMaterialType::LegacyWireframe {
        return match wire::wireframe(three_d, &outline, solids)? {
            Some(wires) => Ok(wires),
            None => look.drawn(&Reach::NONE, list, solids.notes),
        };
    }
    let level = !Projection::of(&three_d.scene, three_d.placing, width, height).turns_depth();
    let colour = shown
        .open
        .filter(|_| level)
        .and_then(|open| open.colour(&look));
    if let (Some(solid), Some(colour)) = (&solid, colour.filter(|colour| colour.alpha >= 1.0)) {
        // A line of one colour seen straight on is a shape filled with it.
        let fill = FillSpec::Solid(colour);
        let face = Face {
            fill: &fill,
            background: None,
            outline: None,
            clip: solid.clone(),
            ..face.clone()
        };
        let outline = Outline {
            fill: &fill,
            ..outline
        };
        let drawn = Drawn::Single(solid.clone());
        return plain(three_d, &face, &drawn, false, &outline, list, solids);
    }
    // A line lying flat in a scene bounds no face to show as the camera projects it.
    let sheet = !three_d.is_solid() && strokes.iter().any(|path| has_ends(path));
    let clear = three_d.is_solid() && look.is_clear();
    if sheet || clear || shown.open.is_some() || !look.is_one_coloured() {
        return laid(three_d, &look, &outline, shown.open, list, solids);
    }
    let face = Face {
        clip: clip.path.clone(),
        ..face.clone()
    };
    plain(
        three_d,
        &face,
        &seen,
        solid.is_some(),
        &outline,
        list,
        solids,
    )
}

/// What a scene raises, lights and turns: `face` over `drawn` and what else is `shown`, all flat, as
/// the camera sees it mirrored in the shape's own box.
pub(crate) fn unraised(
    face: &Face<'_>,
    drawn: &Drawn,
    shown: Shown<'_>,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    Look {
        face,
        drawn,
        picture: shown.picture,
        flip: shown.flip,
    }
    .drawn(&Reach::NONE, list, notes)
}

/// `face`, of one colour with a line of one colour, drawn over `drawn` as the camera of `three_d`
/// sees it, on the solid of `outline`: of the first path of `drawn` alone where it is `extruded`
/// by itself.
fn plain(
    three_d: &ThreeD,
    face: &Face<'_>,
    drawn: &Drawn,
    extruded: bool,
    outline: &Outline<'_>,
    list: &mut DisplayList,
    solids: &mut Solids<'_>,
) -> Result<Vec<Item>, RenderError> {
    let scene = scene(three_d, outline, solids)?;
    let beneath = fill_beneath(outline, drawn, solids)?;
    let drawn = beneath.as_ref().unwrap_or(drawn);
    if scene.face_shade.is_none() {
        return face.items(drawn, list, solids.notes);
    }
    let mut out = scene.behind;
    let mut sheen = scene.face_sheen;
    // A translucent face is one surface over the page: its colour across
    // it is drawn in place of its fill, not over it, which would cover the
    // page twice. Its line is drawn over it as before.
    let translucent = scene.face_shade.is_some_and(|shade| shade.is_translucent());
    let sheen_alone = translucent && sheen.is_some();
    let unfilled = FillSpec::None;
    let face = Face {
        fill: if sheen_alone { &unfilled } else { face.fill },
        ..face.clone()
    };
    let shown = |items: Vec<Item>, sheen: Option<Item>| -> Result<Vec<Item>, RenderError> {
        let lit = lit(items, scene.face_shade)?;
        Ok(if sheen_alone {
            sheen.into_iter().chain(lit).collect()
        } else {
            lit.into_iter().chain(sheen).collect()
        })
    };
    // A face the camera draws elsewhere than in its box has smooth edges.
    let moved = Face {
        crisp: false,
        outline_edges: EdgeMode::Smooth,
        growth: &[],
        sampled_line: false,
        ..face.clone()
    };
    // Under perspective, or seen from behind, the face is its projected
    // outline: no affine map draws it where PowerPoint does.
    let mut inner = if let Some(path) = &scene.face_path {
        let flat = Face {
            clip: path.clone(),
            ..moved.clone()
        };
        let projected = match &scene.face_fill {
            Some(fill) => Drawn::Layers {
                fills: vec![(fill.clone(), None)],
                strokes: vec![path.clone()],
            },
            None => Drawn::Single(path.clone()),
        };
        let items = flat.items(&projected, list, solids.notes)?;
        let shown = shown(items, sheen.take())?;
        // A translucent bevel lies over the page, not over the face: the
        // projected face stops at the bevel's inner outline.
        out.extend(clipped(shown, scene.projected_clip.clone()));
        // The paths left flat on a projected face lie on it under the
        // face's turn, lit as the face is.
        match drawn {
            Drawn::Layers { fills, .. } if extruded && fills.len() > 1 => {
                let decals = Drawn::Layers {
                    fills: fills[1..].to_vec(),
                    strokes: Vec::new(),
                };
                let on_face = Face {
                    outline: None,
                    ..moved
                };
                lit(
                    on_face.items(&decals, list, solids.notes)?,
                    scene.face_shade,
                )?
            }
            _ => Vec::new(),
        }
    } else {
        // A face drawn where it is (a legacy perspective camera) takes its
        // colour across it over the lit face.
        clipped(
            shown(face.items(drawn, list, solids.notes)?, sheen.take())?,
            scene.face_clip.clone(),
        )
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
) -> Result<Option<Drawn>, RenderError> {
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
