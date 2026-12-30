//! `p:pic`: a picture drawn into its frame, as one keyed group (TypeSlides
//! 1's `image.rs`).
//!
//! The picture is laid in the frame's own box: stretched into `a:stretch`'s
//! fill rectangle with its `a:srcRect` crop, or tiled as a shape's picture
//! fill is tiled. A picture that stays upright in a turned frame
//! (`@rotWithShape="0"`) is laid over the box covering the turned frame and
//! cut to the frame. A picture whose `p:spPr` states an outline other than a
//! rectangle is cut to it; its `a:ln` is drawn over it along the outline,
//! inside the frame's group, so the line turns with the frame and the
//! frame's effects fall from picture and line together (a print's white
//! frame and its shadow, SlideGlance 1's photo-album use case).
//!
//! A picture the document links rather than embeds draws the linked file its
//! owner read ([`crate::renderer::Renderer::linked`]); a link reaching no file
//! draws the embedded copy, or PowerPoint's frame saying the picture cannot
//! be displayed ([`broken`]).
//!
//! A picture being cropped is drawn with the frame and the crop shown rather than the
//! document's, and with the parts its outline cuts off in grey behind it
//! ([`crate::element_style::CropShown`]).

mod body;
mod broken;
mod crop;
mod place;
mod scene;

use typecore_draw::{Group, Item, NodeKey};
use typecore_model::element::{ElementView, NonVisual};
use typecore_model::schema::a;

use crate::effects;
use crate::error::RenderError;
use crate::fill::Notes;
use crate::geometry::{self, Geometry, UNDRAWN_GEOMETRY};
use crate::renderer::{Part, Place, Renderer};
use crate::shape::{Staged, stated_fill};
use crate::spec::FillSpec;
use crate::three_d::ThreeD;
use crate::transform::Frame;
use body::body;
use crop::crop_of;
use scene::{Seen, body_in_scene};

pub(crate) use body::Body;
pub(crate) use crop::{crop_of_fill, cut_off};

/// The picture `pic` of `part`, drawn; `None` for a picture with no box or
/// no picture, which draw nothing. With the elements recorded for editing
/// ([`Renderer::records_elements`]) a picture whose crop leaves nothing to draw
/// is an empty group.
pub fn draw<'a>(
    r: &mut Renderer<'a>,
    part: &Part<'a>,
    place: &Place<'a>,
    pic: &ElementView<'a>,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let Some(xfrm) = part.inheritance().frame(pic)? else {
        return Ok(None);
    };
    draw_in(
        r,
        part,
        place,
        pic,
        Frame::of(xfrm.value),
        &pic.non_visual,
        key,
    )
}

/// `pic` drawn in `frame`, carrying the links of `linked`.
pub fn draw_in<'a>(
    r: &mut Renderer<'a>,
    part: &Part<'a>,
    place: &Place<'a>,
    pic: &ElementView<'a>,
    frame: Frame,
    linked: &NonVisual<'_>,
    key: &str,
) -> Result<Option<Item>, RenderError> {
    let inheritance = part.inheritance();
    let paints = r.paints(part);
    let Some(fill) = pic.picture else {
        return Ok(None);
    };
    if let Some(broken) = fill.blip.as_deref().and_then(|b| paints.broken_link(b)) {
        return broken::draw(r, part, place, frame, (linked, key), broken);
    }
    let mut spec = paints.picture(fill, None)?;
    let crop = match &spec {
        FillSpec::Picture(pic) if r.records_elements => Some((key.to_owned(), crop_of(pic))),
        _ => None,
    };
    // The record keeps the document's crop and frame: what is shown before the build is its
    // owner's to hold.
    let shown = r.crop_shown(key);
    let frame = match (shown, &mut spec) {
        (Some(shown), FillSpec::Picture(pic)) => {
            pic.src_rect = Some(shown.src.rel());
            shown.frame.frame()
        }
        _ => frame,
    };
    let applied = inheritance.shape(pic)?;
    // A picture that states no outline and inherits none from a placeholder draws
    // nothing: PowerPoint 16.113.4 for Mac left such a picture out of the page
    // (`testing/powerpoint-probes/vrt-variants`, `no-geometry`). A placeholder
    // picture whose whole chain states none was not measured and keeps the rectangle.
    if applied.geometry.is_none() && !inheritance.is_placeholder(pic)? {
        return Ok(None);
    }
    // A picture whose own geometry is custom and whose line is sketched draws the sketched
    // path, as a shape does: PowerPoint 16.114 cut the picture to the generated fill path and
    // drew its outline along the generated outline path, whatever paths its custom geometry
    // held (`testing/powerpoint-probes/sketched-outlines`, `sk-picture`).
    let own_custom = matches!(
        applied.geometry.as_ref().map(|g| g.value),
        Some(a::ShapePropertiesChoiceChoice::CustGeom(_))
    );
    let sketched = pic
        .properties
        .filter(|_| own_custom)
        .and_then(|sp_pr| geometry::sketched(sp_pr, frame.w, frame.h));
    let geometry = sketched.or_else(|| {
        applied
            .geometry
            .as_ref()
            .map(|g| r.geometry(key, Some(g.value)))
    });
    // A picture whose custom geometry has a path command outside an open subpath draws
    // nothing, as a shape does (`testing/powerpoint-probes/path-validity`, `kind-pic-double-close`).
    if geometry.as_ref().is_some_and(Geometry::draws_nothing) {
        r.undrawn(key, UNDRAWN_GEOMETRY);
        return Ok(None);
    }
    let paints = r.paints(part);
    let behind = stated_fill(&paints, part, place, &applied)?;
    let mut staged = Staged::of(&paints, &applied, place, frame)?;
    let outline = paints.outline(&applied.line)?;
    let (behind, outline) = staged.toned(r.raised, behind, outline, &applied.line);
    if let Some(geometry) = &geometry {
        staged.keep_flat(geometry, true, outline.as_ref());
        let line = outline.as_ref().map(|line| (line, place.stroke_scale));
        staged.look_at_painted(geometry, true, line, &r.drawing_defaults)?;
    }
    let in_scene = staged.three_d.is_some();
    let mut effects = effects::ElementEffects::read(
        &paints,
        part,
        applied.effects.as_ref(),
        r.group_effects_on(place, in_scene),
    )?;
    effects.gathered = r.gathers() && !in_scene;
    let transform = staged.placed.then(effects::transform_of(effects.mover()));
    let to_page = place.to_page.then(transform);
    let recorded = crop.is_some();
    if recorded {
        r.drawn_crop = crop;
    }
    let mut notes = Notes::new();
    let input = Body {
        frame,
        spec: &spec,
        behind: &behind,
        geometry: geometry.as_ref(),
        outline: outline.as_ref(),
        on_axis: to_page.is_axis_aligned(),
        to_page,
        stroke_scale: place.stroke_scale,
        drawing_defaults: r.drawing_defaults,
    };
    let (mut items, flat) = match &staged.three_d {
        Some(three_d) => {
            let seen = Seen {
                three_d,
                frame: staged.seen,
                axis_aligned: place.to_page.then(staged.placed).is_axis_aligned(),
                casts: effects.casts(),
            };
            body_in_scene(r, &seen, &input, &mut notes)?
        }
        None => (
            body(&input, &mut r.list, &mut notes)?,
            effects::Body::default(),
        ),
    };
    if !items.is_empty() {
        // A picture's line lies outside it whole, in a scene alone one aligned inside too; a
        // solid's lies about its edge.
        let raised = staged.three_d.as_ref().map(ThreeD::is_solid);
        let outside = outline.as_ref().map_or(0.0, |line| match raised {
            Some(true) => line.outside(place.stroke_scale),
            Some(false) => line.width * place.stroke_scale,
            None => 2.0 * line.outside(place.stroke_scale),
        });
        let mut extent = effects.extent(&frame, geometry.as_ref(), outside)?;
        let drawn = effects::Body::faced(items);
        let in_scene = staged.in_scene(flat);
        if in_scene.is_some() {
            extent.outlined_by(staged.seen.flip());
        } else {
            r.gather(&effects, &drawn, &extent, to_page)?;
        }
        items = effects.apply(
            drawn,
            &extent,
            Some(to_page),
            &mut r.list,
            &mut notes,
            in_scene.as_ref(),
        )?;
    }
    // A 3D scene shows the picture turned, where no flat part stands beside it.
    if let (Some(shown), FillSpec::Picture(pic)) = (shown, &spec)
        && shown.hidden
        && !in_scene
        && let Some(cut) = cut_off(pic, &input, &mut r.list)?
    {
        items.insert(0, cut);
    }
    r.notes(key, notes)?;
    // A picture its crop leaves nothing of keeps its place among the elements an editor
    // answers for, so it can be selected and cropped again.
    if items.is_empty() && !recorded {
        return Ok(None);
    }
    let mut group = Group::new(items);
    group.transform = transform;
    group.key = Some(NodeKey::new(key)?);
    r.link_group(&mut group, linked, part);
    Ok(Some(Item::Group(group)))
}
