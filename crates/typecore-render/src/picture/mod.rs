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

mod broken;
mod place;

use typecore_draw::kurbo::{self, BezPath, PathEl, Shape as _};
use typecore_draw::{
    Affine, Clip, ColorMatrix, DisplayList, DrawError, EdgeMode, Fill, FillRule, Filter,
    FilterSpace, Group, ImageFormat, Input, Item, NodeKey, Path, PathItem, Picture, Primitive,
    Rect,
};
use typecore_model::element::{ElementView, NonVisual};
use typecore_model::resolve::DrawingDefaults;
use typecore_model::schema::a;

use crate::boxes::edit::FilledPicture;
use crate::boxes::shape_edit::{CropRect, PictureCrop};
use crate::effects::{self, items_bbox};
use crate::error::RenderError;
use crate::fill::{Notes, Placement, paint};
use crate::fill::{picture::dressed, picture::source_pixel, picture::stretched_picture_box};
use crate::geometry::Drawn;
use crate::geometry::{self, Geometry, UNDRAWN_GEOMETRY, rect_path};
use crate::renderer::{Part, Place, Renderer};
use crate::shape::face::{Align, Face};
use crate::spec::fill::RelRect;
use crate::spec::{FillSpec, OutlineSpec, PictureSpec};
use crate::transform::{Frame, upright_picture};
use place::stretched;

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
    let outline = paints.outline(&applied.line)?;
    let mut effects = effects::ElementEffects::read(
        &paints,
        part,
        applied.effects.as_ref(),
        r.group_effects_on(place, false),
    )?;
    effects.gathered = r.gathers();
    let transform = frame.affine().then(effects::transform_of(effects.mover()));
    let to_page = place.to_page.then(transform);
    let recorded = crop.is_some();
    if recorded {
        r.drawn_crop = crop;
    }
    let mut notes = Notes::new();
    let input = Body {
        frame,
        spec: &spec,
        geometry: geometry.as_ref(),
        outline: outline.as_ref(),
        to_page,
        stroke_scale: place.stroke_scale,
        drawing_defaults: r.drawing_defaults,
    };
    let mut items = body(&input, &mut r.list, &mut notes)?;
    if !items.is_empty() {
        // A picture's line lies outside it whole.
        let outside = outline
            .as_ref()
            .map_or(0.0, |line| 2.0 * line.outside(place.stroke_scale));
        let extent = effects.extent(&frame, geometry.as_ref(), outside)?;
        let drawn = effects::Body::faced(items);
        r.gather(&effects, &drawn, &extent, to_page)?;
        items = effects.apply(drawn, &extent, Some(to_page), &mut r.list, &mut notes, None)?;
    }
    if let (Some(shown), FillSpec::Picture(pic)) = (shown, &spec)
        && shown.hidden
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

/// What a picture's body is drawn from.
pub(crate) struct Body<'s> {
    pub frame: Frame,
    pub spec: &'s FillSpec,
    /// The outline `p:spPr` states; `None` for none, which cuts nothing.
    pub geometry: Option<&'s Geometry>,
    pub outline: Option<&'s OutlineSpec>,
    pub to_page: Affine,
    pub stroke_scale: f64,
    /// What a line takes where nothing states it.
    pub drawing_defaults: DrawingDefaults,
}

/// A clip of `path` with smooth edges.
fn clip_of(path: Path) -> Clip {
    Clip {
        path,
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    }
}

/// The items of a picture in its own box: the picture, cut to its outline,
/// with its line over it.
pub(crate) fn body(
    input: &Body<'_>,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let (w, h) = (input.frame.w, input.frame.h);
    let mut items = match input.spec {
        FillSpec::Picture(pic) => picture_items(pic, input, list, notes)?,
        _ => Vec::new(),
    };
    // The picture is cut to the outline `p:spPr` states, or to its frame
    // where it reaches past it (a picture upright in a turned frame).
    let inside = items_bbox(&items).is_none_or(|b| Rect::new(0.0, 0.0, w, h).contains_rect(b));
    let cut = match input.geometry {
        Some(geometry) if !geometry.plain_rect => Some(geometry.clip(w, h)?),
        _ if !inside => Some(rect_path(w, h)?),
        _ => None,
    };
    if let Some(path) = cut.filter(|_| !items.is_empty()) {
        let mut group = Group::new(items);
        group.clip = Some(clip_of(path));
        items = vec![Item::Group(group)];
    }
    if let Some(outline) = input.outline {
        let fallback = Geometry::of(None);
        let geometry = input.geometry.unwrap_or(&fallback);
        let unfilled = FillSpec::None;
        // PowerPoint draws a picture's line outside the picture: its PDF
        // strokes the frame grown by half the line's width, or the outline
        // of other geometry moved out by as much, and its picture centres
        // each side of a rectangle's line on the frame's edge rounded to a
        // whole pixel and moved out by half the stated width
        // (`testing/powerpoint-probes/axis-edges`, `outlines`). Other geometry
        // is drawn the same way at the rounded width, its straight sides by
        // the rectangle's rule (`remaining`). An inset line on a picture is
        // not read and stays inside.
        let out = outline.width * input.stroke_scale / 2.0;
        let grown = match geometry.drawn(w, h, false)? {
            _ if outline.inset => None,
            _ if geometry.plain_rect => Some(Path::rect(Rect::new(
                -out,
                -out,
                w + 2.0 * out,
                h + 2.0 * out,
            ))?),
            Drawn::Single(path) => grown(&path, out)?,
            Drawn::Layers { .. } => None,
        };
        let moved_out = grown.is_some();
        let drawn = match grown {
            Some(path) => Drawn::Single(path),
            None => geometry.drawn(w, h, false)?,
        };
        let align = match (outline.inset, moved_out) {
            (true, _) => Align::Inside,
            (false, true) => Align::Centre,
            (false, false) => Align::Outside,
        };
        let face = Face {
            fill: &unfilled,
            background: None,
            outline: input.outline,
            placement: Placement {
                size: Some((w, h)),
                rotation: input.frame.rotation,
                to_page: Some(input.to_page),
                tiled_in: None,
            },
            stroke_scale: input.stroke_scale,
            drawing_defaults: input.drawing_defaults,
            crisp: false,
            outline_edges: if moved_out && input.to_page.is_axis_aligned() {
                EdgeMode::Outside
            } else {
                EdgeMode::Smooth
            },
            align,
            clip: geometry.clip(w, h)?,
            growth: &[],
            sampled_line: true,
        };
        items.extend(face.items(&drawn, list, notes)?);
    }
    Ok(items)
}

/// `path`, one closed outline, moved out by `by`: the outer edge of a line
/// twice `by` wide along it, its corners rounded, and `path` itself for a
/// line of no width. `None` for a path of more than one subpath, open, or
/// with no outer edge.
fn grown(path: &Path, by: f64) -> Result<Option<Path>, DrawError> {
    // A closing line of no length but not none (an ellipse traced back to a
    // point a rounding error from its start) has no direction, and the
    // line's join there would bite into the edge: the last point is put on
    // the start, and a line of no length is dropped.
    let mut source = BezPath::new();
    let mut start = None;
    let mut at: Option<kurbo::Point> = None;
    for el in path.to_kurbo().elements() {
        match *el {
            PathEl::MoveTo(p) => start = Some(p),
            PathEl::LineTo(p) if at.is_some_and(|q| (p - q).hypot() < SAME_POINT) => continue,
            PathEl::ClosePath => {
                if let (Some(s), Some(q)) = (start, at)
                    && (s - q).hypot() < SAME_POINT
                    && let Some(last) = source.elements_mut().last_mut()
                {
                    *last = match *last {
                        PathEl::LineTo(_) => PathEl::LineTo(s),
                        PathEl::QuadTo(c, _) => PathEl::QuadTo(c, s),
                        PathEl::CurveTo(c1, c2, _) => PathEl::CurveTo(c1, c2, s),
                        other => other,
                    };
                }
            }
            _ => {}
        }
        at = el.end_point().or(start);
        source.push(*el);
    }
    let closed = source
        .elements()
        .last()
        .is_some_and(|el| *el == PathEl::ClosePath);
    let moves = source
        .elements()
        .iter()
        .filter(|el| matches!(el, PathEl::MoveTo(_)))
        .count();
    if !closed || moves != 1 || by.is_nan() || by < 0.0 {
        return Ok(None);
    }
    if by == 0.0 {
        return Ok(Some(path.clone()));
    }
    let style = kurbo::Stroke::new(2.0 * by).with_join(kurbo::Join::Round);
    let line = kurbo::stroke(
        source.iter(),
        &style,
        &kurbo::StrokeOpts::default(),
        GROWN_TOLERANCE,
    );
    // The line's two edges are its two subpaths; the outer one bounds the
    // larger area.
    let outer = line
        .elements()
        .split_inclusive(|el| *el == PathEl::ClosePath)
        .map(|els| BezPath::from_vec(els.to_vec()))
        .max_by(|a, b| a.bounding_box().area().total_cmp(&b.bounding_box().area()));
    outer.map(|p| Path::from_kurbo(&p)).transpose()
}

/// How near two points are to be one, in px.
const SAME_POINT: f64 = 1e-6;

/// How far a grown outline's curves may stray from the true offset, in px.
const GROWN_TOLERANCE: f64 = 0.01;

/// The picture itself: tiled as a shape's picture fill is, or stretched
/// into its box with its crop, upright in a turned frame where it stays
/// upright, faded by its alpha.
fn picture_items(
    pic: &PictureSpec,
    input: &Body<'_>,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let (w, h) = (input.frame.w, input.frame.h);
    let rotation = input.frame.rotation;
    // A file no reader recognises is drawn as one box over the frame, tiled or not.
    if pic.tile.is_some() && pic.data.image.format != ImageFormat::Unread {
        // The tile is the measured rule of a shape's picture fill: the
        // picture at its own size scaled by `@sx` `@sy`, aligned and
        // mirrored, upright where it stays upright.
        let rect = rect_path(w, h)?;
        let placement = Placement {
            size: Some((w, h)),
            rotation,
            to_page: Some(input.to_page),
            tiled_in: None,
        };
        let spec = FillSpec::Picture(Box::new(pic.clone()));
        return Ok(paint(&spec, &rect, placement, list, notes)?
            .map(|p| {
                Item::Path(PathItem::filled(
                    rect,
                    Fill {
                        paint: p,
                        rule: FillRule::NonZero,
                    },
                ))
            })
            .into_iter()
            .collect());
    }
    let Some(image) = list.add_image(pic.data.image.clone()) else {
        return Ok(Vec::new());
    };
    let placed = stretched_picture_box(pic.src_rect.as_ref(), pic.stretch.as_ref());
    let Some(drawn) = stretched(image, &pic.data.image, placed, pic.stretch.as_ref(), w, h)? else {
        return Ok(Vec::new());
    };
    laid(pic, drawn, input, list, notes)
}

/// `drawn`, the stretched picture `pic` in the frame's own box, as it shows there: with the
/// blip's colour effects and its alpha, and upright in a turned frame where it stays upright.
fn laid(
    pic: &PictureSpec,
    drawn: Picture,
    input: &Body<'_>,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let (w, h) = (input.frame.w, input.frame.h);
    let rotation = input.frame.rotation;
    // The blip's colour effects and its alpha ride a group round the
    // picture alone, apart from the frame's effects.
    let pixel = source_pixel(&drawn, &pic.data.image);
    let dest = drawn.dest();
    let mut drawn = dressed(drawn, pic.effects.as_deref(), pic.alpha, pixel, list, notes)?;
    if pic.data.image.format.is_svg() {
        // PowerPoint draws an SVG picture's content inside its `viewBox`
        // only: a path the file places past it (an outlined wordmark whose
        // strokes run out of the box) is not drawn. The cut is stated once
        // here for every backend.
        let mut cut = Group::new(drawn);
        cut.clip = Some(clip_of(Path::rect(dest)?));
        drawn = vec![Item::Group(cut)];
    }
    if pic.rotate_with_shape || rotation == 0.0 {
        return Ok(drawn);
    }
    // Upright over the box covering the turned frame; the caller cuts it to
    // the frame, which turns with the group as before.
    let mut upright = Group::new(drawn);
    upright.transform = upright_picture(rotation, w, h);
    Ok(vec![Item::Group(upright)])
}

/// The parts of the stretched picture `pic` that its outline cuts off, in grey, as crop mode
/// shows them; `None` for a picture with no such part to show: tiled, unread or of no size.
pub(crate) fn cut_off(
    pic: &PictureSpec,
    input: &Body<'_>,
    list: &mut DisplayList,
) -> Result<Option<Item>, RenderError> {
    if pic.tile.is_some() || pic.data.image.format == ImageFormat::Unread {
        return Ok(None);
    }
    let (w, h) = (input.frame.w, input.frame.h);
    let (x, y, across, down) = stretched_picture_box(pic.src_rect.as_ref(), pic.stretch.as_ref());
    let whole = Rect::new(x * w, y * h, across * w, down * h);
    if !whole.has_area() {
        return Ok(None);
    }
    let Some(image) = list.add_image(pic.data.image.clone()) else {
        return Ok(None);
    };
    // What the picture cannot draw is noted once, by its visible part.
    let mut noted = Notes::new();
    let whole = Picture::new(image, whole, None)?;
    let items = laid(pic, whole, input, list, &mut noted)?;
    let Some(covered) = items_bbox(&items) else {
        return Ok(None);
    };
    let outline = match input.geometry {
        Some(geometry) if !geometry.plain_rect => geometry.clip(w, h)?,
        _ => rect_path(w, h)?,
    };
    // The box the picture covers less the outline: an outline reaching past the picture adds a
    // part of the box's outside, where the picture draws nothing.
    let mut past = Path::rect(covered)?.elements().to_vec();
    past.extend_from_slice(outline.elements());
    let mut cut = Group::new(items);
    cut.filter = Some(Box::new(greyed(covered)?));
    cut.clip = Some(Clip {
        path: Path::new(past)?,
        rule: FillRule::EvenOdd,
        edges: EdgeMode::Smooth,
    });
    Ok(Some(Item::Group(cut)))
}

/// The filter that draws the cut-off parts of a picture in crop mode, over `region`: the grey
/// of each colour's luminance at 0.184 of its strength over 70 of 255, so black stands at 70
/// and white at 117, its alpha kept (measured in PowerPoint 16.114).
fn greyed(region: Rect) -> Result<Filter, DrawError> {
    const STRENGTH: f64 = 0.184;
    const BLACK: f64 = 70.0 / 255.0;
    let [r, g, b] = [0.2126, 0.7152, 0.0722].map(|share| share * STRENGTH);
    let row = [r, g, b, 0.0, BLACK];
    let mut matrix = [0.0; 20];
    for (at, value) in matrix.iter_mut().take(15).enumerate() {
        *value = row[at % 5];
    }
    matrix[18] = 1.0;
    Ok(Filter::new(
        region,
        vec![Primitive::ColorMatrix {
            input: Input::SourceGraphic,
            matrix: ColorMatrix::Matrix(Box::new(matrix)),
        }],
    )?
    .with_space(FilterSpace::Srgb))
}

#[cfg(test)]
mod tests;

/// The size of the picture `pic` in px, where it is known.
fn size_of(pic: &PictureSpec) -> Option<(f64, f64)> {
    let image = &pic.data.image;
    (image.width > 0 && image.height > 0).then(|| (f64::from(image.width), f64::from(image.height)))
}

/// The crop `pic` is drawn with, as edit mode answers it.
fn crop_of(pic: &PictureSpec) -> PictureCrop {
    let rect = |r: Option<&RelRect>| r.map(CropRect::from).unwrap_or_default();
    PictureCrop {
        src: rect(pic.src_rect.as_ref()),
        fill: rect(pic.stretch.as_ref()),
        image: size_of(pic),
    }
}

/// How `pic` is laid on the shape it fills and the crop the crop commands take it with, as edit
/// mode answers them; no crop for a picture laid with no size.
pub(crate) fn crop_of_fill(pic: &PictureSpec) -> (FilledPicture, Option<PictureCrop>) {
    let cut = pic.src_rect.as_ref().map(CropRect::from);
    let (laid, inset) = match pic.tile.is_some() || cut.is_some_and(|c| c.written() != [0; 4]) {
        true => (FilledPicture::Fixed, None),
        false => (FilledPicture::Inset, pic.stretch.as_ref()),
    };
    let whole = stretched_picture_box(None, inset);
    (laid, PictureCrop::over(whole, size_of(pic)))
}
