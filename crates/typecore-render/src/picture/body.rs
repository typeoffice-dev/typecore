//! What a picture draws in its own box: the fill behind it, the picture cut to its outline and its
//! line over it.

use typecore_draw::kurbo::{self, BezPath, PathEl, Shape as _};
use typecore_draw::{
    Affine, Clip, DisplayList, DrawError, EdgeMode, Fill, FillRule, Group, ImageFormat, Item, Path,
    PathItem, Picture, Rect,
};
use typecore_model::resolve::DrawingDefaults;

use super::place::stretched;
use crate::effects::items_bbox;
use crate::error::RenderError;
use crate::fill::{Notes, Placement, paint};
use crate::fill::{picture::dressed, picture::source_pixel, picture::stretched_picture_box};
use crate::geometry::{Drawn, Geometry, rect_path};
use crate::shape::face::{Align, Face};
use crate::spec::{FillSpec, OutlineSpec, PictureSpec};
use crate::transform::{Frame, upright_picture};

/// What a picture's body is drawn from.
#[derive(Clone, Copy)]
pub(crate) struct Body<'s> {
    pub frame: Frame,
    pub spec: &'s FillSpec,
    /// The fill `p:spPr` states, behind the picture.
    pub behind: &'s FillSpec,
    /// The outline `p:spPr` states; `None` for none, which cuts nothing.
    pub geometry: Option<&'s Geometry>,
    pub outline: Option<&'s OutlineSpec>,
    /// Whether it lands axis-aligned on the page, where its line and the fill behind it are drawn on
    /// whole pixels.
    pub on_axis: bool,
    pub to_page: Affine,
    pub stroke_scale: f64,
    /// What a line takes where nothing states it.
    pub drawing_defaults: DrawingDefaults,
}

/// A clip of `path` with smooth edges.
pub(super) fn clip_of(path: Path) -> Clip {
    Clip {
        path,
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    }
}

/// The items of a picture in its own box: the fill behind it, the picture cut to its outline, and
/// its line over it.
pub(crate) fn body(
    input: &Body<'_>,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let mut items = behind(input, list, notes)?;
    let picture = match input.spec {
        FillSpec::Picture(pic) => picture_items(pic, input, list, notes)?,
        _ => Vec::new(),
    };
    match cut_of(input, &picture)? {
        Some(path) if !picture.is_empty() => {
            let mut group = Group::new(picture);
            group.clip = Some(clip_of(path));
            items.push(Item::Group(group));
        }
        _ => items.extend(picture),
    }
    items.extend(line(input, list, notes)?);
    Ok(items)
}

/// The path `picture` is cut to: the outline `p:spPr` states, or its frame where it reaches past it
/// (a picture upright in a turned frame); `None` where it is drawn whole.
pub(super) fn cut_of(input: &Body<'_>, picture: &[Item]) -> Result<Option<Path>, DrawError> {
    let (w, h) = (input.frame.w, input.frame.h);
    let inside = items_bbox(picture).is_none_or(|b| Rect::new(0.0, 0.0, w, h).contains_rect(b));
    Ok(match input.geometry {
        Some(geometry) if !geometry.plain_rect => Some(geometry.clip(w, h)?),
        _ if !inside => Some(rect_path(w, h)?),
        _ => None,
    })
}

/// The fill `p:spPr` states, which PowerPoint 16.114 draws behind the picture over all its outline:
/// it shows through the clear parts of the picture and where a crop or a margin leaves the frame
/// bare (`testing/powerpoint-probes/three-d-kinds`, `flats`).
fn behind(
    input: &Body<'_>,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    if matches!(input.behind, FillSpec::None) {
        return Ok(Vec::new());
    }
    let fallback = Geometry::of(None);
    let geometry = input.geometry.unwrap_or(&fallback);
    let (w, h) = (input.frame.w, input.frame.h);
    let face = Face {
        fill: input.behind,
        outline: None,
        crisp: geometry.plain_rect && input.on_axis,
        ..input.face(geometry)?
    };
    face.items(&geometry.drawn(w, h, true)?, list, notes)
}

/// The line of a picture, outside it.
fn line(
    input: &Body<'_>,
    list: &mut DisplayList,
    notes: &mut Notes,
) -> Result<Vec<Item>, RenderError> {
    let Some(outline) = input.outline else {
        return Ok(Vec::new());
    };
    let (w, h) = (input.frame.w, input.frame.h);
    let fallback = Geometry::of(None);
    let geometry = input.geometry.unwrap_or(&fallback);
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
    let face = Face {
        outline_edges: if moved_out && input.on_axis {
            EdgeMode::Outside
        } else {
            EdgeMode::Smooth
        },
        align: match (outline.inset, moved_out) {
            (true, _) => Align::Inside,
            (false, true) => Align::Centre,
            (false, false) => Align::Outside,
        },
        ..input.face(geometry)?
    };
    face.items(&drawn, list, notes)
}

impl<'s> Body<'s> {
    /// What the line of the picture is drawn with, `geometry` its outline.
    fn face(&self, geometry: &Geometry) -> Result<Face<'s>, DrawError> {
        let (w, h) = (self.frame.w, self.frame.h);
        Ok(Face {
            fill: &FillSpec::None,
            background: None,
            outline: self.outline,
            placement: Placement {
                size: Some((w, h)),
                rotation: self.frame.rotation,
                to_page: Some(self.to_page),
                tiled_in: None,
            },
            stroke_scale: self.stroke_scale,
            drawing_defaults: self.drawing_defaults,
            crisp: false,
            outline_edges: EdgeMode::Smooth,
            align: Align::Centre,
            clip: geometry.clip(w, h)?,
            growth: &[],
            sampled_line: true,
        })
    }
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
pub(super) fn picture_items(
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
pub(super) fn laid(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grown_outline_closing_a_rounding_error_from_its_start_keeps_its_offset() {
        // An ellipse preset's path ends a rounding error short of its start, so
        // its close is a line of no direction; the line moved out by 2/3 px stays
        // 2/3 px out all round, with no join biting in at the start.
        // The path `prst="ellipse"` gives in a 40 px square, as it computes it.
        let pt = kurbo::Point::new;
        let c = |a: (f64, f64), b: (f64, f64), e: (f64, f64)| {
            kurbo::PathEl::CurveTo(pt(a.0, a.1), pt(b.0, b.1), pt(e.0, e.1))
        };
        let els = vec![
            kurbo::PathEl::MoveTo(pt(0.0, 20.0)),
            c(
                (0.0, 14.695670203209119),
                (2.107136807308354, 9.60859194522974),
                (5.857864376269045, 5.857864376269047),
            ),
            c(
                (9.608591945229737, 2.107136807308354),
                (14.695670203209117, -3.552713678800501e-15),
                (19.999999999999996, -3.552713678800501e-15),
            ),
            c(
                (25.304329796790874, -7.105427357601002e-15),
                (30.39140805477025, 2.1071368073083505),
                (34.142135623730944, 5.857864376269042),
            ),
            c(
                (37.892863192691635, 9.608591945229733),
                (40.0, 14.695670203209112),
                (40.0, 19.999999999999993),
            ),
            c(
                (40.0, 25.30432979679087),
                (37.89286319269164, 30.391408054770245),
                (34.14213562373095, 34.14213562373094),
            ),
            c(
                (30.39140805477026, 37.89286319269163),
                (25.30432979679088, 39.999999999999986),
                (20.0, 39.999999999999986),
            ),
            c(
                (14.695670203209122, 39.999999999999986),
                (9.608591945229744, 37.89286319269163),
                (5.857864376269051, 34.14213562373094),
            ),
            c(
                (2.1071368073083576, 30.391408054770245),
                (0.0, 25.304329796790867),
                (0.0, 19.99999999999999),
            ),
            kurbo::PathEl::ClosePath,
        ];
        let path = Path::from_kurbo(&BezPath::from_vec(els)).expect("a path");
        let out = grown(&path, 2.0 / 3.0).expect("a path").expect("grown");
        for el in out.to_kurbo().elements() {
            if let Some(p) = el.end_point() {
                let r = (p - kurbo::Point::new(20.0, 20.0)).hypot();
                assert!((r - (20.0 + 2.0 / 3.0)).abs() < 0.01, "{p:?} at {r}");
            }
        }
    }
}
