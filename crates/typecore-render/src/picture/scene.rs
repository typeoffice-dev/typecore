//! A picture in a 3D scene. PowerPoint 16.114 draws one a scene raises as it draws a shape filled
//! with the picture, its line about the edge of the solid, and one that states a scene alone as the
//! flat picture seen by the camera, its line whole outside it
//! (`testing/powerpoint-probes/three-d-kinds`, `pictures` and `flats`).

use typecore_draw::{Affine, DrawError, Group, Item, Path, Rect};

use super::body::{Body, body, clip_of, cut_of, picture_items};
use crate::effects;
use crate::error::RenderError;
use crate::fill::Notes;
use crate::geometry::Geometry;
use crate::renderer::Renderer;
use crate::shape::{self, BodyInput};
use crate::spec::{FillSpec, OutlineSpec};
use crate::three_d::{self, PictureLook, ThreeD};
use crate::transform::Frame;

/// How far short of the edges of its box a picture over a fill stops on a solid, in px: over a box
/// of 200 by 140 px the fill showed round it 0.8 px wide at its sides and 0.6 px at its top and its
/// bottom, and coloured the sides of the solid.
const SHORT: f64 = 0.7;

/// A picture in its scene.
pub(super) struct Seen<'s> {
    pub three_d: &'s ThreeD,
    /// Its frame as the camera sees it mirrored in its box.
    pub frame: Frame,
    /// Whether its box lands axis-aligned on the page.
    pub axis_aligned: bool,
    /// Whether its effects cast anything from what it shows flat.
    pub casts: bool,
}

/// The items of the picture `input` as its scene shows it, and what it shows there flat where its
/// effects cast that.
pub(super) fn body_in_scene(
    r: &mut Renderer<'_>,
    seen: &Seen<'_>,
    input: &Body<'_>,
    notes: &mut Notes,
) -> Result<(Vec<Item>, effects::Body), RenderError> {
    let size = (input.frame.w, input.frame.h);
    let flip = seen.frame.flip();
    if !seen.three_d.is_solid() {
        let outside = input.outline.map(|outline| OutlineSpec {
            inset: false,
            ..outline.clone()
        });
        let mut drawn = |on_axis: bool, notes: &mut Notes| {
            let flat = Body {
                outline: outside.as_ref(),
                on_axis,
                to_page: input.to_page.then(flip),
                ..*input
            };
            body(&flat, &mut r.list, notes).map(|items| moved(items, flip))
        };
        let flat = match seen.casts {
            true => drawn(false, &mut Notes::new())?,
            false => Vec::new(),
        };
        let turned = seen.three_d.face_transform(size.0, size.1).is_some();
        let sheet = drawn(input.on_axis && !turned, notes)?;
        let items = three_d::on_sheet(seen.three_d, sheet, size)?;
        return Ok((items, effects::Body::faced(flat)));
    }
    // The picture is laid out as the fill of a solid is, past the edge under its line.
    let by = input
        .outline
        .and_then(|outline| three_d::Line::of(outline, input.stroke_scale, true))
        .map_or(0.0, |line| line.laid_past());
    let back = Affine::translate(-by, -by);
    let larger = Body {
        frame: Frame {
            w: size.0 + 2.0 * by,
            h: size.1 + 2.0 * by,
            ..input.frame
        },
        to_page: input.to_page.then(flip).then(back),
        ..*input
    };
    let mut picture = match input.spec {
        FillSpec::Picture(pic) => moved(picture_items(pic, &larger, &mut r.list, notes)?, back),
        _ => Vec::new(),
    };
    if !matches!(input.behind, FillSpec::None) {
        let past = by - SHORT;
        let (w, h) = (size.0 + 2.0 * past, size.1 + 2.0 * past);
        picture = kept_within(picture, Rect::new(-past, -past, w, h))?;
    }
    let fallback = Geometry::of(None);
    let look = PictureLook {
        items: &picture,
        cut: cut_of(input, &picture)?.is_some(),
    };
    let solid = BodyInput {
        frame: seen.frame,
        geometry: input.geometry.unwrap_or(&fallback),
        fill: input.behind,
        background: None,
        use_background: false,
        outline: input.outline,
        to_page: Some(input.to_page),
        stroke_scale: input.stroke_scale,
        axis_aligned: seen.axis_aligned,
        three_d: Some(seen.three_d),
        flat: false,
        picture: Some(look),
        connector: false,
    };
    let flat = match seen.casts {
        true => shape::flat_body(r, &solid)?,
        false => Vec::new(),
    };
    let items = shape::body(r, &solid, notes)?;
    Ok((items, effects::Body::faced(flat)))
}

/// What `items` draw within `area`; all of it where that has none.
fn kept_within(items: Vec<Item>, area: Rect) -> Result<Vec<Item>, DrawError> {
    if items.is_empty() || !area.has_area() {
        return Ok(items);
    }
    let mut group = Group::new(items);
    group.clip = Some(clip_of(Path::rect(area)?));
    Ok(vec![Item::Group(group)])
}

/// `items` moved by `at`.
fn moved(items: Vec<Item>, at: Affine) -> Vec<Item> {
    if items.is_empty() || at == Affine::IDENTITY {
        return items;
    }
    let mut group = Group::new(items);
    group.transform = at;
    vec![Item::Group(group)]
}
