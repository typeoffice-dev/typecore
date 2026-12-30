//! `p:sp`: a shape's geometry filled and outlined in its box, as one keyed
//! group (SlideGlance 1's `shape.rs`).
//!
//! The shape's text is drawn over its face, inside the same group
//! (`crate::text`).

mod body;
pub mod face;
mod growth;
pub(crate) mod inset;
mod painted;
mod past;
mod staging;

use typecore_draw::{Group, Item, NodeKey, Rect};
use typecore_model::element::{ElementKind, ElementText, ElementView};
use typecore_model::geometry::ShapeSketch;
use typecore_model::resolve::{AppliedShape, Fill, SchemaColor, Source, group_fill};
use typecore_model::schema::a;

use crate::boxes::edit::{FilledPicture, Record, Walk};
use crate::effects;
use crate::error::RenderError;
use crate::fill::Notes;
use crate::geometry::{self, Geometry, UNDRAWN_GEOMETRY};
use crate::picture::{self, crop_of_fill, cut_off};
use crate::renderer::{ChartPart, GraphicPartBox, Part, Place, Renderer, background_key};
use crate::spec::fill::RelRect;
use crate::spec::{FillSpec, Paints};
use crate::text::{self, ShapeText};
use crate::three_d::{self, Solids};
use crate::transform::Frame;

pub(crate) use body::{BodyInput, body, flat_body};
pub(crate) use staging::Staged;

/// Whether `body` holds anything a reader would see: a run, a field, a
/// line break or an equation.
pub fn has_text(body: Option<&a::TextBody>) -> bool {
    body.is_some_and(|b| b.p.iter().any(|para| !para.choice.is_empty()))
}

/// The fill the properties `applied` give an element of `part` at `place`: its group's where they
/// state that one.
pub(crate) fn stated_fill<'a>(
    paints: &Paints<'_>,
    part: &Part<'a>,
    place: &Place<'a>,
    applied: &AppliedShape<'a>,
) -> Result<FillSpec, RenderError> {
    Ok(match &applied.fill {
        Some(f) if f.value.value == Fill::Group => match group_fill(&place.ancestors) {
            Some(g) => paints.fill(g.value.value, None)?,
            None => FillSpec::None,
        },
        Some(f) => paints.found_in(part.rels_of(f.source)).fill(
            f.value.value,
            f.value.placeholder_color.map(SchemaColor::from),
        )?,
        None => FillSpec::None,
    })
}

/// The shape `view` of `part`, drawn; `None` for a shape with no box, which draws nothing.
/// `walk` walks the shape's content kept as written, for its edit record.
pub fn draw<'a>(
    r: &mut Renderer<'a>,
    part: &Part<'a>,
    place: &Place<'a>,
    view: &ElementView<'a>,
    walk: Walk<'_>,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let inheritance = part.inheritance();
    let Some(xfrm) = inheritance.frame(view)? else {
        return Ok(None);
    };
    let mut frame = Frame::of(xfrm.value);
    // A shape the build fits to its text takes the height its words drawn with edits not
    // built yet need, as the build writes it once they are built.
    if let Some(edits) = r.refitting(key)
        && let Some(height) = text::composed_height(r, &*inheritance, view, frame.w, edits)?
    {
        frame.h = height;
    }
    let applied = inheritance.shape(view)?;
    let own_geometry = r.geometry(key, applied.geometry.as_ref().map(|g| g.value));
    let paints = r.paints(part);
    let mut fill = stated_fill(&paints, part, place, &applied)?;
    // A picture of a group's fill is the group's: the shape is not cropped by it.
    let picture_fill = matches!(
        applied.fill.as_ref().map(|f| f.value.value),
        Some(Fill::Picture(_))
    );
    let laid = (picture_fill && r.records_elements).then(|| match &fill {
        FillSpec::Picture(pic) => crop_of_fill(pic),
        // A picture that is not read has no part to show.
        _ => (FilledPicture::Fixed, None),
    });
    // The record keeps the document's crop and frame: what is shown before the build is its
    // owner's to hold.
    let stated = frame;
    let shown = r.crop_shown(key).filter(|_| picture_fill);
    if let (Some(shown), FillSpec::Picture(pic)) = (shown, &mut fill) {
        pic.tile = None;
        pic.src_rect = Some(shown.src.rel());
        pic.stretch = Some(RelRect::default());
        pic.rotate_with_shape = true;
        frame = shown.frame.frame();
    }
    let outline = paints.outline(&applied.line)?;
    let (fill, outline) = match r.style_of(key) {
        Some(style) => (style.fill(fill), style.outline(outline, &applied.line)),
        None => (fill, outline),
    };
    let own_custom = matches!(
        applied.geometry.as_ref().map(|g| g.value),
        Some(a::ShapePropertiesChoiceChoice::CustGeom(_))
    );
    let sketch = view
        .properties
        .and_then(|sp_pr| ShapeSketch::of(sp_pr).map(|sketch| (sp_pr, sketch)));
    let stored = sketch
        .as_ref()
        .and_then(|(_, s)| s.stored.as_ref())
        .map(|(definition, adjust)| Geometry::defined(definition.clone(), adjust.clone()));
    // The path drawn under a sketch (`ask:lineSketchStyleProps` in the shape's own line).
    // PowerPoint 16.114 for Mac (`testing/powerpoint-probes/sketched-outlines`, `sk-draw`,
    // `sk-text`; `testing/powerpoint-probes/unprobed-rows`, `sketch`, `sketch2`) draws:
    // - a custom geometry with a geometry stored: the path generated from the stored geometry,
    //   the seed, the style, the shape's size and its fill ([`ShapeSketch::sketched`]), whatever
    //   paths the custom geometry holds; it writes that same path when it saves;
    // - a custom geometry with nothing stored: the custom geometry as it is;
    // - a preset with a geometry stored: the stored geometry plain in the shape's box;
    // - a preset with nothing stored: neither fill nor outline;
    // - `lineSketchNone`: the shape's own geometry.
    let generated = match &sketch {
        Some((sp_pr, _)) if own_custom => geometry::sketched(sp_pr, frame.w, frame.h),
        _ => None,
    };
    let geometry = match (&generated, &stored) {
        (Some(generated), _) => generated,
        (None, Some(stored)) if !own_custom => stored,
        _ => &own_geometry,
    };
    // The words keep to the stored geometry's text rectangle whenever a sketch stores one.
    let text_geometry = stored.as_ref().unwrap_or(&own_geometry);
    let use_background = inheritance.uses_background(view)?;

    let mut notes = Notes::new();
    let mut staged = Staged::of(&paints, &applied, place, frame)?;
    let (fill, outline) = staged.toned(r.raised, fill, outline, &applied.line);
    let body_pr = inheritance.body(view)?;
    let body_solid = three_d::words::read(&paints, &body_pr)?;
    let flat = three_d::words::is_flat(&body_pr);
    let mut effects = effects::ElementEffects::read(
        &paints,
        part,
        applied.effects.as_ref(),
        r.group_effects_on(place, staged.three_d.is_some()),
    )?;
    effects.parts = r.draws_parts();
    effects.gathered = r.gathers() && staged.three_d.is_none();
    if r.graphic_parts {
        let own = background_key(key);
        effects.background = Some(NodeKey::new(own.as_str())?);
        r.part_boxes.push(GraphicPartBox {
            shape: key.to_owned(),
            part: ChartPart::Background,
            key: own,
        });
    }
    let background = if use_background {
        r.background.clone()
    } else {
        None
    };
    let placed = place.to_page.then(staged.placed);
    let effect_move = effects::transform_of(effects.mover());
    let transform = staged.placed.then(effect_move);
    let to_page = place.to_page.then(transform);
    // A shape that states no geometry and inherits none draws its words alone:
    // PowerPoint 16.113.4 for Mac drew neither the fill nor the line of such a shape
    // (`testing/powerpoint-probes/vrt-variants`, `no-geometry`), nor of a placeholder
    // whose layout and master state none either (`testing/powerpoint-probes/ppt-findings`,
    // `placeholder-no-geometry`, `placeholder-master-ellipse`).
    let stores_nothing = sketch.as_ref().is_some_and(|(_, s)| s.stored.is_none());
    let bodiless = applied.geometry.is_none() || (stores_nothing && !own_custom);
    // A custom geometry with a path command that has no open subpath is drawn as nothing as
    // well, the words kept, and stays the geometry the shape's points edit
    // (`testing/powerpoint-probes/path-validity`).
    let undrawn = bodiless || geometry.draws_nothing();
    if undrawn && !bodiless {
        r.undrawn(key, UNDRAWN_GEOMETRY);
    }
    let fills =
        !undrawn && (use_background && background.is_some() || !matches!(fill, FillSpec::None));
    let paints = fills || (!undrawn && outline.is_some());
    staged.keep_flat(geometry, fills, outline.as_ref());
    if paints {
        let line = outline.as_ref().map(|line| (line, place.stroke_scale));
        staged.look_at_painted(geometry, fills, line, &r.drawing_defaults)?;
    }
    let three_d = &staged.three_d;
    // A 3D scene raises what a shape paints. PowerPoint 16.114 drew of a shape with neither a
    // fill nor a line its words alone, casting the shape's shadow themselves, whatever bevel its
    // theme's effect style states (`testing/powerpoint-probes/theme-overrides`, `depth`).
    let raised = three_d.as_ref().filter(|_| paints);
    let input = BodyInput {
        frame: staged.seen,
        geometry,
        fill: &fill,
        background: background.as_ref(),
        use_background,
        outline: outline.as_ref(),
        to_page: Some(to_page),
        stroke_scale: place.stroke_scale,
        axis_aligned: placed.is_axis_aligned(),
        three_d: raised,
        flat: false,
        picture: None,
        connector: false,
    };
    let mut items = if undrawn || (three_d.is_some() && raised.is_none()) {
        Vec::new()
    } else {
        body(r, &input, &mut notes)?
    };
    let face = items.len();
    r.record_element(
        Record {
            key,
            part_key: part.key,
            own_part: part.is_slide,
            kind: ElementKind::Shape,
            id: view.non_visual.id,
            glue: [None, None],
            holds: None,
            frame: stated,
            frame_inherited: xfrm.source != Source::Own,
            to_page: place.to_page,
            geometry: (!bodiless).then_some(text_geometry),
            fills,
            line_width: if undrawn {
                0.0
            } else {
                outline.as_ref().map_or(0.0, |o| o.width)
            },
            text: matches!(view.text, ElementText::Drawing(body) if has_text(Some(body))),
            locks: view.locks,
        },
        walk,
        Vec::new(),
    );
    if let Some(laid) = laid {
        r.record_picture_fill(key, laid);
    }
    let ShapeText {
        items: words,
        geometry: text_geometry,
        warp,
        reach,
    } = text::shape_text(
        r,
        (part, key),
        place,
        view,
        (&frame, text_geometry),
        &mut notes,
    )?;
    r.record_warp(key, warp);
    // A text body's own 3D scene makes each run a solid of its own, on a
    // shape without a scene of its own: on a shape in a 3D scene the words
    // lie on its face whatever their body states.
    let words = match body_solid {
        Some(solid) if three_d.is_none() && !words.is_empty() => {
            let mut solids = Solids {
                work: &mut r.solids,
                notes: &mut notes,
            };
            three_d::words::solid_words(&r.faces, words, &solid, &mut solids)?
        }
        _ => words,
    };
    // Text on a 3D shape lies on its face: the body's items already carry
    // the scene's turn, the words take it here. A flat body's words are
    // drawn where a flat shape draws them, whatever its `@z`.
    let face_turn = three_d
        .as_ref()
        .filter(|_| !flat)
        .and_then(|t| t.face_transform(frame.w, frame.h))
        .filter(|_| !words.is_empty());
    // PowerPoint draws a shape under a container of effects with its words, and draws the
    // words a second time, plain and where they stand without the effects, above it:
    // PowerPoint 16.113.4 for Mac drew `scale` both shrunk with its box and at full size, and
    // white `offset` both moved and in place, its first letters off the box lost on the white
    // page (`effects/transform`); 16.114 drew black words over the glow a container laid over
    // them (`testing/powerpoint-probes/effects-and-words`).
    let plain_words = (effects.lie_over_words() && face_turn.is_none() && !words.is_empty())
        .then(|| effect_move.inverse())
        .flatten()
        .map(|undo| {
            let mut unmoved = Group::new(words.clone());
            unmoved.transform = undo;
            Item::Group(unmoved)
        });
    let in_scene = match raised {
        Some(_) => {
            let mut flat = effects::Body::default();
            if effects.casts() {
                flat = effects::Body::faced(flat_body(r, &input)?);
                flat.items.extend(words.iter().cloned());
            }
            staged.in_scene(flat)
        }
        None => None,
    };
    match face_turn {
        Some(turn) => {
            let mut on_face = Group::new(words);
            on_face.transform = turn;
            items.push(Item::Group(on_face));
        }
        None => items.extend(words),
    }
    if let Some((at, geometry)) = text_geometry {
        let at = face_turn.map_or(at, |turn| turn.then(at));
        r.record_text(key, None, at, geometry, part.is_slide);
    }
    let outside = outline
        .as_ref()
        .filter(|_| !undrawn)
        .map_or(0.0, |line| line.outside(place.stroke_scale));
    let mut extent = effects.extent(&frame, (!undrawn).then_some(geometry), outside)?;
    if three_d.is_some() {
        extent.outlined_by(staged.seen.flip());
    }
    extent.words = reach;
    let drawn = effects::Body { items, face };
    if three_d.is_none() {
        r.gather(&effects, &drawn, &extent, to_page)?;
    }
    let items = effects.apply(
        drawn,
        &extent,
        Some(to_page),
        &mut r.list,
        &mut notes,
        in_scene.as_ref(),
    )?;
    let mut items = items;
    items.extend(plain_words);
    // The parts of its picture the shape cuts off, under it. A 3-D scene shows its face turned,
    // where no flat part stands beside it.
    if let (Some(shown), FillSpec::Picture(pic)) = (shown, &fill)
        && shown.hidden
        && three_d.is_none()
    {
        let input = picture::Body {
            frame,
            spec: &fill,
            behind: &FillSpec::None,
            geometry: (!bodiless).then_some(geometry),
            outline: None,
            on_axis: to_page.is_axis_aligned(),
            to_page,
            stroke_scale: place.stroke_scale,
            drawing_defaults: r.drawing_defaults,
        };
        if let Some(cut) = cut_off(pic, &input, &mut r.list)? {
            items.insert(0, cut);
        }
    }
    r.notes(key, notes)?;

    let mut group = Group::new(items);
    group.transform = transform;
    group.key = Some(NodeKey::new(key)?);
    r.link_group(&mut group, &view.non_visual, part);
    if group.link.is_some() && !paints {
        group.link_area = Some(Rect::new(0.0, 0.0, frame.w, frame.h));
    }
    Ok(Some(Item::Group(group)))
}
