//! `p:sp`: a shape's geometry filled and outlined in its box, as one keyed
//! group (SlideGlance 1's `shape.rs`).
//!
//! The shape's text is drawn over its face, inside the same group
//! (`crate::text`).

pub mod face;
mod inset;

use typecore_color::{ResolvedColor, Rgb};
// The model's `Fill` is the shape's resolved fill; the display list's is
// what a path is painted with.
use typecore_draw::Fill as DrawFill;
use typecore_draw::{
    Affine, DrawError, EdgeMode, FillRule, Group, Item, NodeKey, Paint, Path, PathBuilder, PathEl,
    PathItem, Point, Rect,
};
use typecore_model::element::{ElementKind, ElementText, ElementView};
use typecore_model::geometry::ShapeSketch;
use typecore_model::resolve::Source;
use typecore_model::resolve::group_fill;
use typecore_model::resolve::{Fill, SchemaColor};
use typecore_model::schema::a;

use crate::boxes::edit::{FilledPicture, Record, Walk};
use crate::effects::{self, SceneShadow};
use crate::error::RenderError;
use crate::fill::rect_path::shape_path_pattern;
use crate::fill::{Notes, Placement};
use crate::geometry::{self, Drawn, Geometry, UNDRAWN_GEOMETRY};
use crate::picture::{self, crop_of_fill, cut_off};
use crate::renderer::{
    ChartPart, GraphicPartBox, GroupScene, Part, Place, Renderer, background_key,
};
use crate::spec::fill::RelRect;
use crate::spec::{FillSpec, GradientKind, OutlineSpec};
use crate::spec::{line::Compound, line::Join};
use crate::text::{self, ShapeText};
use crate::three_d::camera::Placing;
use crate::three_d::spec::ShapeSpec;
use crate::three_d::{self, Solids, ThreeD};
use crate::transform::Frame;
use face::{Align, Face};

/// Whether `body` holds anything a reader would see: a run, a field, a
/// line break or an equation.
pub fn has_text(body: Option<&a::TextBody>) -> bool {
    body.is_some_and(|b| b.p.iter().any(|para| !para.choice.is_empty()))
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
    let mut fill = match &applied.fill {
        Some(f) if f.value.value == Fill::Group => match group_fill(&place.ancestors) {
            Some(g) => paints.fill(g.value.value, None)?,
            None => FillSpec::None,
        },
        Some(f) => paints.found_in(part.rels_of(f.source)).fill(
            f.value.value,
            f.value.placeholder_color.map(SchemaColor::from),
        )?,
        None => FillSpec::None,
    };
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
    // A 3D scene's camera sees the face flipped, and the picture is turned
    // after it: the frame places the picture unflipped and [`body`] mirrors
    // the face's outline in its box. In a group's scene a group's flip
    // mirrors the shape the same way: the frame places it mirrored back so
    // that its map onto the page keeps its handedness.
    let unflipped = Frame {
        flip_h: false,
        flip_v: false,
        ..frame
    };
    let group_mirror = place.scene.is_some() && {
        let m = place.to_page.then(unflipped.affine()).matrix();
        m[0] * m[3] - m[1] * m[2] < 0.0
    };
    let mut three_d = match &place.scene {
        Some(group) => Some(three_d::spec::read_in_scene(
            &paints,
            &applied,
            &group.scene,
            group_placing(
                place.to_page.then(
                    Frame {
                        flip_h: group_mirror,
                        ..unflipped
                    }
                    .affine(),
                ),
                frame,
                group,
            ),
        )?),
        None => three_d::read(&paints, &applied)?,
    };
    let (fill, outline) = match (r.raised, three_d.as_mut()) {
        (Some(tones), Some(scene)) => {
            tones.scene(scene);
            (tones.fill(fill), tones.outline(outline, &applied.line))
        }
        _ => (fill, outline),
    };
    let body_pr = inheritance.body(view)?;
    let body_solid = three_d::words::read(&paints, &body_pr)?;
    let flat = three_d::words::is_flat(&body_pr);
    if let Some(t) = three_d.as_mut()
        && geometry
            .preset()
            .is_some_and(|p| FLAT_IN_THREE_D.contains(&p))
    {
        t.shape = ShapeSpec::default();
    }
    let mut effects = effects::ElementEffects::read(
        &paints,
        part,
        applied.effects.as_ref(),
        r.group_effects_on(place, three_d.is_some()),
    )?;
    effects.parts = r.draws_parts();
    effects.gathered = r.gathers() && three_d.is_none();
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
    let frame_map = if three_d.is_some() {
        Frame {
            flip_h: group_mirror,
            ..unflipped
        }
        .affine()
    } else {
        frame.affine()
    };
    // The frame [`body`] mirrors the outline by.
    let body_frame = Frame {
        flip_h: frame.flip_h != group_mirror,
        ..frame
    };
    let placed = place.to_page.then(frame_map);
    let effect_move = effects::transform_of(effects.mover());
    let transform = frame_map.then(effect_move);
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
    // A 3D scene raises what a shape paints. PowerPoint 16.114 drew of a shape with neither a
    // fill nor a line its words alone, casting the shape's shadow themselves, whatever bevel its
    // theme's effect style states (`testing/powerpoint-probes/theme-overrides`, `depth`).
    let raised = three_d.as_ref().filter(|_| paints);
    let mut items = if undrawn || (three_d.is_some() && raised.is_none()) {
        Vec::new()
    } else {
        body(
            r,
            &BodyInput {
                frame: body_frame,
                geometry,
                fill: &fill,
                background: background.as_ref(),
                use_background,
                outline: outline.as_ref(),
                to_page: Some(to_page),
                stroke_scale: place.stroke_scale,
                axis_aligned: placed.is_axis_aligned(),
                three_d: raised,
                connector: false,
            },
            &mut notes,
        )?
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
    let scene_shadow = match raised {
        Some(t) => Some(SceneShadow {
            silhouette: silhouette(geometry, &frame)?,
            plane: t.shadow_plane(frame.w, frame.h),
        }),
        None => None,
    };
    let outside = outline
        .as_ref()
        .filter(|_| !undrawn)
        .map_or(0.0, |line| line.outside(place.stroke_scale));
    let mut extent = effects.extent(&frame, (!undrawn).then_some(geometry), outside)?;
    if three_d.is_some() {
        extent.outlined_by(frame.flip());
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
        scene_shadow.as_ref(),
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
            geometry: (!bodiless).then_some(geometry),
            outline: None,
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

/// How far outward of a true inset PowerPoint's PDF strokes a rectangle's
/// inset line: 3048 EMU, 1/300 inch, in pixels.
const INSET_OUTWARD_PX: f64 = 3048.0 / 9525.0;

/// The presets PowerPoint draws under a 3D scene without their extrusion and bevel, their
/// own paths shading their sides: PowerPoint 16.113.4 for Mac drew `cube`, `can`, `bevel` and
/// `foldedCorner` flat under the scene's camera, and extruded and bevelled `rect`,
/// `roundRect`, `smileyFace`, `donut`, `flowChartMagneticDisk`, `star5`, `frame` and `plaque`
/// alike (`testing/powerpoint-probes/vrt-variants`, `three-d-presets`).
const FLAT_IN_THREE_D: &[&str] = &["cube", "can", "bevel", "foldedCorner"];

/// What a shape's body is drawn from.
/// The flat outline of a shape's geometry in its box, filled black: what a
/// 3D shape's shadow is cast from. A flipped shape's outline is mirrored,
/// as its face is.
fn silhouette(geometry: &Geometry, frame: &Frame) -> Result<Vec<Item>, RenderError> {
    let black = Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0)));
    let flip = frame.flip();
    let paths = match geometry.drawn(frame.w, frame.h, true)? {
        Drawn::Single(path) => vec![path],
        Drawn::Layers { fills, .. } => fills.into_iter().map(|(path, _)| path).collect(),
    };
    Ok(paths
        .into_iter()
        .map(|path| {
            Item::Path(PathItem::filled(
                path.transformed(flip),
                DrawFill {
                    paint: black.clone(),
                    rule: if geometry.preset().is_none() {
                        custom_rule(&path)
                    } else {
                        FillRule::NonZero
                    },
                },
            ))
        })
        .collect())
}

/// Where a shape whose box `to_page` maps onto the page stands in its
/// group's scene: the map's linear part, and the shape's centre relative
/// to the group's.
fn group_placing(to_page: Affine, frame: Frame, group: &GroupScene) -> Placing {
    // The group's turn is drawn after its camera, as a shape's own turn
    // is: the shapes stand in the scene as the unturned group holds them.
    // PowerPoint 16.114 drew a group turned 20 degrees under
    // `isometricTopUp` as the unturned group's picture turned
    // (`testing/powerpoint-probes/three-d-placement`, `group-rot-*`).
    let m = to_page.matrix();
    let c = to_page.apply(Point {
        x: frame.w / 2.0,
        y: frame.h / 2.0,
    });
    let turn = libm::atan2(m[1], m[0]);
    let (sin, cos) = (libm::sin(-turn), libm::cos(-turn));
    let back = |x: f64, y: f64| (cos * x - sin * y, sin * x + cos * y);
    let (a, b) = back(m[0], m[1]);
    let (cc, d) = back(m[2], m[3]);
    let (e, f) = back(c.x - group.centre.0, c.y - group.centre.1);
    Placing {
        xy: [a, b, cc, d, e, f],
        lift: 0.0,
    }
}

pub(crate) struct BodyInput<'s> {
    pub frame: Frame,
    pub geometry: &'s Geometry,
    pub fill: &'s FillSpec,
    pub background: Option<&'s Paint>,
    /// `p:sp @useBgFill`: the shape paints the background's paint, or
    /// nothing over a picture background.
    pub use_background: bool,
    pub outline: Option<&'s OutlineSpec>,
    pub to_page: Option<Affine>,
    pub stroke_scale: f64,
    /// True when the shape's box lands axis-aligned on the page.
    pub axis_aligned: bool,
    /// The shape's 3D scene, drawn around its face.
    pub three_d: Option<&'s ThreeD>,
    /// True for a connector (`p:cxnSp`), whose line PowerPoint moves whole
    /// onto the pixel grid rather than side by side.
    pub connector: bool,
}

/// The items of a shape's body in its own box: its face, filled and
/// outlined.
pub(crate) fn body(
    r: &mut Renderer<'_>,
    input: &BodyInput<'_>,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let (w, h) = (input.frame.w, input.frame.h);
    let paints_fill =
        input.use_background && input.background.is_some() || !matches!(input.fill, FillSpec::None);
    let solid_body = input.three_d.is_some_and(ThreeD::is_solid);
    let whole_line = input.outline.filter(|_| solid_body).map(three_d::whole);
    let outline = whole_line.as_ref().or(input.outline);
    // A rectangle's dash pattern starts at its top-left corner and runs
    // clockwise, as its geometry's path does, in PowerPoint 16.114's drawing
    // and its PDF alike (`testing/powerpoint-probes/axis-edges`, `remaining`).
    // In a 3D scene the paths it extrudes make one solid, the others lie
    // flat on its face.
    let (drawn, solid) = match input.three_d {
        Some(_) => {
            let mut solids = Solids {
                work: &mut r.solids,
                notes,
            };
            let extruded = input
                .geometry
                .drawn_extruded(w, h, paints_fill, &mut solids)?;
            match extruded {
                Some((drawn, solid)) => (drawn, Some(solid)),
                None => (input.geometry.drawn(w, h, paints_fill)?, None),
            }
        }
        None => (input.geometry.drawn(w, h, paints_fill)?, None),
    };
    // A flipped shape in a 3D scene shows the scene of its mirrored outline,
    // lit and seen as the unflipped one: PowerPoint 16.114 drew a flipped
    // rectangle under `isometricTopUp` and `obliqueTopRight` pixel for pixel
    // as the unflipped one (`testing/powerpoint-probes/three-d-placement`,
    // `turn`).
    let flip = input.frame.flip();
    let (drawn, solid) = if input.three_d.is_some() && flip != Affine::IDENTITY {
        (drawn.transformed(flip), solid.map(|s| s.transformed(flip)))
    } else {
        (drawn, solid)
    };
    // PowerPoint's PDF strokes a rectangle's inset line on the rectangle
    // inset by half the line's width less 3048 EMU (1/300 inch), at the
    // stated width (`testing/powerpoint-probes/axis-edges`, `outlines`): the
    // line is drawn there, uncut, over the fill of the whole rectangle, and a
    // thin one reaches outside the edge. Its own drawing places each side on
    // whole device pixels inside the edge (`EdgeMode::Inset`), a compound
    // line a whole pixel further in (`EdgeMode::InsetCompound`), which the
    // raster follows. In a 3D scene the camera leaves upright, PowerPoint
    // draws one line on the same path into the scene's raster
    // (`EdgeMode::SceneInset`); another 3D scene keeps the line cut to inside
    // the rectangle.
    let upright_scene = input.axis_aligned
        && input
            .three_d
            .is_some_and(|t| t.face_transform(w, h).is_none());
    let inset_line = match outline {
        Some(o)
            if o.inset
                && input.geometry.plain_rect
                && (input.three_d.is_none()
                    || (upright_scene && !solid_body && o.compound == Compound::Single)) =>
        {
            let by = o.width * input.stroke_scale / 2.0 - INSET_OUTWARD_PX;
            let path = rect_from_bottom_left(w - 2.0 * by, h - 2.0 * by)?;
            Some(Drawn::Single(path.transformed(Affine::translate(by, by))))
        }
        // Other geometry with no 3D scene: the line on the geometry moved in
        // by half its width, single or compound (`EdgeMode::InsetShape`).
        Some(o) if o.inset && input.three_d.is_none() => match &drawn {
            Drawn::Single(path) => {
                let half = o.width * input.stroke_scale / 2.0;
                inset::moved_in(path, half, &mut r.solids).map(Drawn::Single)
            }
            Drawn::Layers { .. } => None,
        },
        _ => None,
    };
    let placement = Placement {
        size: Some((w, h)),
        rotation: input.frame.rotation,
        to_page: input.to_page,
        tiled_in: None,
    };
    // A `path="shape"` gradient is rings of the shape's own outline, where
    // it is one path and turns with the shape.
    let rings = match (input.fill, &drawn) {
        (FillSpec::Gradient(g), Drawn::Single(path))
            if g.kind == GradientKind::Shape
                && (g.rotate_with_shape || input.frame.rotation == 0.0) =>
        {
            shape_path_pattern(g, path, (w, h))?
        }
        _ => None,
    };
    let background = match (&rings, input.use_background) {
        (Some(paint), _) => Some(paint.clone()),
        (None, true) => input.background.cloned(),
        (None, false) => None,
    };
    let unfilled = FillSpec::None;
    // A face the camera turns is not axis-aligned on the page.
    let on_axis = input.axis_aligned
        && input
            .three_d
            .is_none_or(|t| t.face_transform(w, h).is_none());
    let crisp = input.geometry.plain_rect && on_axis;
    // PowerPoint draws crisp every straight side along an axis of a shape
    // that lands axis-aligned on the page, turned by a quarter or a half
    // too, whatever its geometry, and its curves and slanted sides
    // anti-aliased at the rounded width; a connector's line it moves whole
    // (`testing/powerpoint-probes/axis-edges`). An inset line it places by a
    // rule of its own, drawn as its PDF states.
    // A shape in a 3D scene PowerPoint renders on whole pixels of its own,
    // its line, inset or not, about its edge at the stated width.
    let outline_edges = match (
        on_axis && !outline.is_some_and(|o| o.inset),
        input.connector,
    ) {
        _ if on_axis && input.three_d.is_some() => EdgeMode::Scene,
        (true, false) => EdgeMode::Crisp,
        (true, true) => EdgeMode::Anchored,
        (false, _) => EdgeMode::Smooth,
    };
    // PowerPoint evaluates the geometry of a crisp outline in the box it
    // moves onto the pixel grid; a geometry that does not stretch with its
    // box is laid out a unit wider and taller beside it, so the raster can
    // lay it out there (`testing/powerpoint-probes/axis-edges`, `remaining`).
    let growth = if outline_edges == EdgeMode::Crisp && !input.geometry.plain_rect {
        face::growths(
            &drawn,
            &input.geometry.drawn(w + 1.0, h, paints_fill)?,
            &input.geometry.drawn(w, h + 1.0, paints_fill)?,
            (w, h),
        )
    } else {
        Vec::new()
    };
    // A solid's bevel is drawn over the part of its line it covers, so an
    // inset line lies under it with the rest of the face.
    let align = if inset_line.is_some() || outline_edges == EdgeMode::Scene && !solid_body {
        Align::Centre
    } else {
        Align::of(outline)
    };
    let raised_line = outline
        .filter(|_| solid_body)
        .and_then(|o| three_d::Line::of(o, input.stroke_scale, paints_fill));
    let face = Face {
        // A shape showing a picture background paints nothing of its own.
        fill: if input.use_background {
            &unfilled
        } else {
            input.fill
        },
        background: background.as_ref(),
        outline: if inset_line.is_some() { None } else { outline },
        placement,
        stroke_scale: input.stroke_scale,
        drawing_defaults: r.drawing_defaults,
        crisp,
        outline_edges,
        align,
        clip: input.geometry.clip(w, h)?,
        growth: &growth,
        sampled_line: outline_edges != EdgeMode::Scene,
    };
    let mut items = match input.three_d {
        Some(scene) => three_d::compose(
            scene,
            &face,
            &drawn,
            &three_d::Solid {
                outline: solid.as_ref(),
                fill: input.fill,
                line: raised_line,
            },
            &mut r.list,
            &mut Solids {
                work: &mut r.solids,
                notes,
            },
        )?,
        None => face.items(&drawn, &mut r.list, notes)?,
    };
    if let Some(line) = inset_line {
        // PowerPoint 16.114 draws a compound inset line's corners square,
        // whatever join it states (`testing/powerpoint-probes/axis-edges`,
        // `remaining`).
        let mitred = input
            .outline
            .filter(|o| o.compound != Compound::Single)
            .map(|o| OutlineSpec {
                join: Some(Join::Miter),
                ..o.clone()
            });
        let inset_edges = match outline {
            _ if upright_scene => EdgeMode::SceneInset,
            _ if !on_axis => EdgeMode::Smooth,
            // A single line on convex geometry is fitted by its own box, as
            // a rectangle's is; on geometry with a corner bending in, and a
            // compound line on any, by the frame, a pixel further in
            // (`residue3`).
            Some(o) if !input.geometry.plain_rect => match &drawn {
                Drawn::Single(path)
                    if o.compound == Compound::Single && !inset::has_concave_corner(path) =>
                {
                    EdgeMode::Inset
                }
                _ => EdgeMode::InsetShape,
            },
            Some(o) if o.compound != Compound::Single => EdgeMode::InsetCompound,
            _ => EdgeMode::Inset,
        };
        let face = Face {
            fill: &unfilled,
            background: None,
            outline: mitred.as_ref().or(outline),
            crisp: false,
            outline_edges: inset_edges,
            align: Align::Centre,
            ..face
        };
        items.extend(face.items(&line, &mut r.list, notes)?);
    }
    if input.geometry.preset().is_none() {
        fill_custom_geometry(&mut items);
    }
    Ok(items)
}

/// The rule that fills a path of a custom geometry: even-odd for a path of several subpaths, as
/// PowerPoint fills it (`testing/powerpoint-probes/path-validity`), so a subpath inside another
/// is a hole whichever way it runs. A path of one subpath keeps the non-zero rule, which paints
/// the same pixels wherever its outline does not cross itself, and so does a preset's path.
fn custom_rule(path: &Path) -> FillRule {
    let subpaths = path
        .elements()
        .iter()
        .filter(|el| matches!(el, PathEl::MoveTo(_)))
        .count();
    if subpaths > 1 {
        FillRule::EvenOdd
    } else {
        FillRule::NonZero
    }
}

/// `items`, the face of a custom geometry, with each fill on the rule of its path.
fn fill_custom_geometry(items: &mut [Item]) {
    for item in items {
        match item {
            Item::Path(path) => {
                if let Some(fill) = path.fill.as_mut() {
                    fill.rule = custom_rule(&path.path);
                }
            }
            Item::Group(group) => fill_custom_geometry(&mut group.items),
            _ => {}
        }
    }
}

/// A rectangle traced from its bottom-left corner up its left side, then
/// clockwise round the rest, which keeps a compound line's sides in place.
fn rect_from_bottom_left(w: f64, h: f64) -> Result<Path, DrawError> {
    let mut b = PathBuilder::new();
    b.move_to(0.0, h)
        .line_to(0.0, 0.0)
        .line_to(w, 0.0)
        .line_to(w, h)
        .close();
    b.finish()
}
