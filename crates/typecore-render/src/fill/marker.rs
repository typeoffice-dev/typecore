//! Arrowheads (`a:headEnd`, `a:tailEnd`) as paths of their own, placed at a
//! line's open ends: the display list has no markers (SlideGlance 1's
//! `fill/marker.rs`, which wrote SVG `<marker>`s in user space).

use typecore_draw::kurbo::{Ellipse, Shape as _};
use typecore_draw::{
    Affine, DrawError, Fill, FillRule, Group, Item, LineCap, LineJoin, Paint, Path, PathBuilder,
    PathEl, PathItem, Point, Stroke,
};

use typecore_color::{ResolvedColor, Rgb};

use super::outline::by_area;
use crate::spec::OutlineSpec;
use crate::spec::line::{ArrowEnd, ArrowSize, ArrowType, LineFill};

/// The least stroke width an arrowhead is sized by, in pixels: 2 pt.
/// PowerPoint drew a medium triangle 6 pt wide on every line from 0.25 to 2
/// pt (`lines` probe document, slide 24), three times 2 pt, and one as large
/// on a line of width 0 (`testing/powerpoint-probes/text-outline-width`).
const LEAST_SIZING_WIDTH_PX: f64 = 2.0 * 96.0 / 72.0;

/// An arrowhead's size, in multiples of the width it is sized by: a
/// triangle, stealth, diamond or oval head is 2, 3 or 5 widths wide and long
/// (slides 19 to 22, at 3 pt).
const fn closed_factor(size: ArrowSize) -> f64 {
    match size {
        ArrowSize::Sm => 2.0,
        ArrowSize::Med => 3.0,
        ArrowSize::Lg => 5.0,
    }
}

/// An open arrow's arm, along the line and across it from the tip, in
/// multiples of the sizing width: 2, 3 or 4.5 along and 1.25, 1.75 or 2.5
/// across, measured to the centre of the arm's round cap (slide 23).
const fn open_factors(width: ArrowSize, length: ArrowSize) -> (f64, f64) {
    let along = match length {
        ArrowSize::Sm => 2.0,
        ArrowSize::Med => 3.0,
        ArrowSize::Lg => 4.5,
    };
    let across = match width {
        ArrowSize::Sm => 1.25,
        ArrowSize::Med => 1.75,
        ArrowSize::Lg => 2.5,
    };
    (along, across)
}

/// Where a stealth head's notch sits behind its tip, in sizing widths: 1, 2
/// or 3 by its length (slide 20).
const fn stealth_notch(length: ArrowSize) -> f64 {
    match length {
        ArrowSize::Sm => 1.0,
        ArrowSize::Med => 2.0,
        ArrowSize::Lg => 3.0,
    }
}

/// How far back from the line's end PowerPoint stops the line under an
/// arrowhead, in pixels, for a stroke `width_px` wide: a triangle at its
/// base less half the stroke, a stealth head at its notch, an open arrow at
/// the centre of its tip, and a diamond or an oval not at all, the line
/// running to the head's centre (slides 19 to 23).
pub fn line_cut_px(end: ArrowEnd, width_px: f64) -> f64 {
    if !width_px.is_finite() {
        return 0.0;
    }
    let unit = width_px.max(LEAST_SIZING_WIDTH_PX);
    match end.ty {
        ArrowType::Triangle => (closed_factor(end.length) * unit - width_px / 2.0).max(0.0),
        ArrowType::Stealth => stealth_notch(end.length) * unit,
        ArrowType::Arrow => open_tip_px(end, width_px),
        ArrowType::Diamond | ArrowType::Oval => 0.0,
    }
}

/// How far from the tip PowerPoint takes the point a head is aimed from:
/// one head length for a triangle, a stealth head and an open arrow. A
/// diamond and an oval are centred on the end and were not measured off a
/// straight line, so they keep the tangent (`None`).
pub fn head_reach_px(end: ArrowEnd, width_px: f64) -> Option<f64> {
    if !width_px.is_finite() {
        return None;
    }
    let unit = width_px.max(LEAST_SIZING_WIDTH_PX);
    match end.ty {
        ArrowType::Triangle | ArrowType::Stealth => Some(closed_factor(end.length) * unit),
        ArrowType::Arrow => {
            Some(open_tip_px(end, width_px) + open_factors(end.width, end.length).0 * unit)
        }
        ArrowType::Diamond | ArrowType::Oval => None,
    }
}

/// How far behind the line's end the centre line of an open arrow's tip
/// lies: its outer edge meets at the end, half a stroke out from the arms.
fn open_tip_px(end: ArrowEnd, width_px: f64) -> f64 {
    let (along, across) = open_factors(end.width, end.length);
    let half_angle = libm::atan2(across, along);
    width_px / 2.0 / libm::sin(half_angle)
}

fn closed_path(points: &[(f64, f64)]) -> Result<Path, DrawError> {
    let mut b = PathBuilder::new();
    for (i, &(x, y)) in points.iter().enumerate() {
        if i == 0 {
            b.move_to(x, y);
        } else {
            b.line_to(x, y);
        }
    }
    b.close();
    b.finish()
}

/// One arrowhead of a stroke `width_px` wide, its tip at the origin and its
/// body back along the negative x axis, painted with `paint`. Every head is
/// drawn at its own size, not scaled by the stroke. `None` for a width that
/// is no length, which has no head to size.
pub fn head_shape(
    end: ArrowEnd,
    paint: &Paint,
    width_px: f64,
) -> Result<Option<PathItem>, DrawError> {
    if !width_px.is_finite() || width_px < 0.0 {
        return Ok(None);
    }
    let unit = width_px.max(LEAST_SIZING_WIDTH_PX);
    let length = closed_factor(end.length) * unit;
    let half = closed_factor(end.width) * unit / 2.0;
    let fill = |path: Path| {
        PathItem::filled(
            path,
            Fill {
                paint: paint.clone(),
                rule: FillRule::NonZero,
            },
        )
    };
    Ok(Some(match end.ty {
        ArrowType::Triangle => fill(closed_path(&[
            (0.0, 0.0),
            (-length, -half),
            (-length, half),
        ])?),
        ArrowType::Stealth => fill(closed_path(&[
            (0.0, 0.0),
            (-length, -half),
            (-stealth_notch(end.length) * unit, 0.0),
            (-length, half),
        ])?),
        // A diamond and an oval are centred on the line's end.
        ArrowType::Diamond => fill(closed_path(&[
            (length / 2.0, 0.0),
            (0.0, -half),
            (-length / 2.0, 0.0),
            (0.0, half),
        ])?),
        ArrowType::Oval => {
            let ellipse = Ellipse::new((0.0, 0.0), (length / 2.0, half), 0.0);
            fill(Path::from_kurbo(&ellipse.to_path(0.01))?)
        }
        // Two arms stroked at the line's own width with round caps, mitred
        // at the tip so the tip's outer point is the line's end.
        ArrowType::Arrow => {
            let (along, across) = open_factors(end.width, end.length);
            let tip = open_tip_px(end, width_px);
            let mut b = PathBuilder::new();
            b.move_to(-tip - along * unit, -across * unit)
                .line_to(-tip, 0.0)
                .line_to(-tip - along * unit, across * unit);
            let mut stroke = Stroke::new(paint.clone(), width_px)?.with_miter_limit(10.0)?;
            stroke.cap = LineCap::Round;
            stroke.join = LineJoin::Miter;
            PathItem::stroked(b.finish()?, by_area(stroke))
        }
    }))
}

/// The paint a line's arrowheads take: a solid line's colour, or a
/// gradient's first stop, black otherwise.
pub fn head_paint(outline: &OutlineSpec) -> Paint {
    let black = ResolvedColor::new(Rgb::new(0, 0, 0), 1.0);
    Paint::Solid(match &outline.fill {
        LineFill::Solid(c) => *c,
        LineFill::Gradient(g) => g.stops.first().map_or(black, |s| s.color),
        LineFill::Pattern(p) => p.foreground,
    })
}

/// Where a path starts and the direction, in degrees, it leaves its start
/// in; `None` for a path with no segment.
pub fn start_direction(path: &Path) -> Option<(Point, f64)> {
    let els = path.elements();
    let PathEl::MoveTo(start) = *els.first()? else {
        return None;
    };
    let toward = els.iter().skip(1).find_map(|el| {
        let candidates: &[Point] = &match *el {
            PathEl::LineTo(p) => [p, p, p],
            PathEl::QuadTo(c, e) => [c, e, e],
            PathEl::CubicTo(c1, c2, e) => [c1, c2, e],
            PathEl::MoveTo(_) | PathEl::Close => return None,
        };
        candidates.iter().copied().find(|p| *p != start)
    })?;
    Some((
        start,
        libm::atan2(toward.y - start.y, toward.x - start.x).to_degrees(),
    ))
}

/// Where a path ends and the direction, in degrees, it arrives in; `None`
/// for a path with no segment.
pub fn end_direction(path: &Path) -> Option<(Point, f64)> {
    let mut pen: Option<Point> = None;
    let mut start = Point::default();
    let mut last: Option<(Point, Point)> = None;
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                pen = Some(p);
                start = p;
            }
            PathEl::LineTo(p) => {
                if let Some(from) = pen.filter(|f| *f != p) {
                    last = Some((from, p));
                }
                pen = Some(p);
            }
            PathEl::QuadTo(c, e) => {
                let from = if c != e { Some(c) } else { pen };
                if let Some(from) = from.filter(|f| *f != e) {
                    last = Some((from, e));
                }
                pen = Some(e);
            }
            PathEl::CubicTo(c1, c2, e) => {
                let from = [c2, c1].into_iter().find(|c| *c != e).or(pen);
                if let Some(from) = from.filter(|f| *f != e) {
                    last = Some((from, e));
                }
                pen = Some(e);
            }
            PathEl::Close => {
                if let Some(from) = pen.filter(|f| *f != start) {
                    last = Some((from, start));
                }
                pen = Some(start);
            }
        }
    }
    let (from, to) = last?;
    Some((to, libm::atan2(to.y - from.y, to.x - from.x).to_degrees()))
}

/// The arrowhead `end` placed on `path`'s start (`at_start`) or end, aimed
/// along `axis` where PowerPoint aims it off the tangent (see
/// `compound::head_axes`), else outward along the tangent.
pub fn placed_head(
    end: ArrowEnd,
    paint: &Paint,
    width_px: f64,
    path: &Path,
    at_start: bool,
    axis: Option<f64>,
) -> Result<Option<Item>, DrawError> {
    let placed = if at_start {
        start_direction(path).map(|(p, a)| (p, a + 180.0))
    } else {
        end_direction(path)
    };
    let Some((at, tangent)) = placed else {
        return Ok(None);
    };
    let Some(shape) = head_shape(end, paint, width_px)? else {
        return Ok(None);
    };
    let angle = axis.filter(|a| a.is_finite()).unwrap_or(tangent);
    let mut group = Group::new(vec![Item::Path(shape)]);
    group.transform = Affine::translate(at.x, at.y).then(Affine::rotate(angle, 0.0, 0.0));
    Ok(Some(Item::Group(group)))
}

#[cfg(test)]
mod tests;
