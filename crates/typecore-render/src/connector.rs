//! `p:cxnSp`: a connector, stroke only, drawn in its own stored box.
//!
//! `a:stCxn` and `a:endCxn` name the shapes and sites a connector is
//! attached to, and PowerPoint does not move its ends onto them when it
//! draws: in `SlideGlance/slideglance:testing/corpus/decks/probes/connectors.pptx` slides 9 and 10,
//! every connector whose stored box stops short of its sites (on a
//! rectangle, an ellipse, a turned rectangle, a flipped triangle, a custom
//! geometry's own `a:cxnLst` and a shape in a scaled group) is drawn short of
//! them in PowerPoint's export (SlideGlance 1's `connector.rs`).

use typecore_draw::{Group, Item, NodeKey};
use typecore_model::element::{ElementKind, ElementView};
use typecore_model::resolve::Source;

use crate::boxes::edit::{Glue, Record, Walk};
use crate::effects;
use crate::error::RenderError;
use crate::fill::Notes;
use crate::geometry::Geometry;
use crate::renderer::{Part, Place, Renderer};
use crate::shape::{BodyInput, body};
use crate::spec::FillSpec;
use crate::transform::Frame;

/// The connector `connector` of `part`, drawn; `None` for one with no box. `walk` walks the
/// connector's content kept as written, for its edit record.
pub fn draw<'a>(
    r: &mut Renderer<'a>,
    part: &Part<'a>,
    place: &Place<'a>,
    connector: &ElementView<'a>,
    walk: Walk<'_>,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let inheritance = part.inheritance();
    let Some(xfrm) = inheritance.frame(connector)? else {
        return Ok(None);
    };
    let frame = Frame::of(xfrm.value);
    let applied = inheritance.shape(connector)?;
    let paints = r.paints(part);
    let outline = paints.outline(&applied.line)?;
    let mut effects = effects::ElementEffects::read(
        &paints,
        applied.effects.as_ref().map(|e| e.value),
        r.group_effects_on(place, false),
    )?;
    effects.gathered = r.gathers();
    let geometry = Geometry::of(applied.geometry.as_ref().map(|g| g.value));
    r.record_element(
        Record {
            key,
            part_key: part.key,
            own_part: part.is_slide,
            kind: ElementKind::Connector,
            id: connector.non_visual.id,
            glue: Glue::of(connector.connection.as_ref()),
            frame,
            frame_inherited: xfrm.source != Source::Own,
            to_page: place.to_page,
            geometry: Some(&geometry),
            fills: false,
            line_width: outline.as_ref().map_or(0.0, |o| o.width),
            text: false,
            locks: connector.locks,
        },
        walk,
        Vec::new(),
    );
    let mut notes = Notes::new();
    let transform = frame.affine().then(effects::transform_of(effects.mover()));
    let to_page = place.to_page.then(transform);
    // A connector is stroke only: its geometry is a line or a curve, and a
    // fill would close it.
    let items = body(
        r,
        &BodyInput {
            frame,
            geometry: &geometry,
            fill: &FillSpec::None,
            background: None,
            use_background: false,
            outline: outline.as_ref(),
            to_page: Some(to_page),
            stroke_scale: place.stroke_scale,
            axis_aligned: place.to_page.then(frame.affine()).is_axis_aligned(),
            three_d: None,
            connector: true,
        },
        &mut notes,
    )?;
    let outside = outline
        .as_ref()
        .map_or(0.0, |line| line.outside(place.stroke_scale));
    let extent = effects.extent(&frame, Some(&geometry), outside)?;
    let drawn = effects::Body::faced(items);
    r.gather(&effects, &drawn, &extent, to_page)?;
    let items = effects.apply(drawn, &extent, Some(to_page), &mut r.list, &mut notes, None)?;
    r.notes(key, notes)?;
    let mut group = Group::new(items);
    group.transform = transform;
    group.key = Some(NodeKey::new(key)?);
    r.link_group(&mut group, &connector.non_visual, part);
    Ok(Some(Item::Group(group)))
}
