//! `a:ln @cmpd`: a line drawn as two or three parallel lines, and the line
//! stopped under its arrowheads (SlideGlance 1's `fill/compound.rs`).
//!
//! PowerPoint splits the stroke's width into lines and gaps, measured on the
//! `lines` probe document (`SlideGlance/slideglance:testing/corpus/probes/lines.py`, slides 2 to 5) from
//! the filled outlines its PDF export writes. Across the stroke, from the
//! left of the path's direction to its right (on a page whose y runs down),
//! in fractions of the width centred on the path:
//!
//! | `cmpd`      | lines                                   |
//! | ----------- | --------------------------------------- |
//! | `dbl`       | -1/2 .. -1/6, 1/6 .. 1/2                |
//! | `thickThin` | -1/2 .. 1/10, 3/10 .. 1/2               |
//! | `thinThick` | -1/2 .. -3/10, -1/10 .. 1/2             |
//! | `tri`       | -1/2 .. -1/3, -1/6 .. 1/6, 1/3 .. 1/2   |
//!
//! The figures were the same at 6, 12 and 24 pt. A rectangle's outline runs
//! clockwise on the page, so `thickThin` puts its thick line outside the
//! shape and `thinThick` inside, which is what slides 3 and 4 show.
//!
//! The stroke is drawn once at its whole width and a mask takes the gaps
//! out of it, so its dashes, joins and caps stay those of the one stroke, as
//! slides 6 to 8 show them: a dash ends square across every line. A gap
//! lying on one side of the path is cut through a region on that side:
//! inside or outside a closed outline, by its winding, and a band built
//! along an open one. Arrowheads are not masked (slides 9 to 11 draw them
//! whole); the caller draws them apart. The same mask stops the line under
//! an arrowhead where PowerPoint stops it ([`line_cut_px`]), so neither a
//! cap nor the stroke's corners show past a narrow tip.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::kurbo::{self, BezPath, PathEl as KPathEl, Point, Shape as _};
use typecore_draw::{
    Clip, DrawError, EdgeMode, Fill, FillRule, Group, Item, LineCap, Mask, MaskKind, Paint, Path,
    PathBuilder, PathItem, Rect, Stroke,
};
use typecore_model::resolve::DrawingDefaults;

use super::marker::{head_paint, head_reach_px, line_cut_px, placed_head};
use super::outline::with_join;
use crate::spec::OutlineSpec;
use crate::spec::line::{ArrowEnd, Cap, Compound};

mod area;

pub(crate) use area::{line_area, line_box};

/// A gap across the stroke, `(from, to)` in fractions of its width from the
/// path's centre, negative to the left of its direction.
type Gap = (f64, f64);

/// The gaps PowerPoint leaves between the lines of a compound outline; none
/// for a single line.
fn gaps(compound: Compound) -> &'static [Gap] {
    const SIXTH: f64 = 1.0 / 6.0;
    const THIRD: f64 = 1.0 / 3.0;
    match compound {
        Compound::Single => &[],
        Compound::Double => &[(-SIXTH, SIXTH)],
        Compound::ThickThin => &[(0.1, 0.3)],
        Compound::ThinThick => &[(-0.3, -0.1)],
        Compound::Triple => &[(-THIRD, -SIXTH), (SIXTH, THIRD)],
    }
}

/// The part of every gap on one side of the path, as `(near, far)` distances
/// from the centre in fractions of the width, nearest first.
fn side_bands(gaps: &[Gap], right: bool) -> Vec<(f64, f64)> {
    let mut bands: Vec<(f64, f64)> = gaps
        .iter()
        .filter_map(|&(from, to)| {
            let (lo, hi) = if right {
                (from.max(0.0), to)
            } else {
                ((-to).max(0.0), -from)
            };
            (hi > lo).then_some((lo, hi))
        })
        .collect();
    bands.sort_by(|a, b| a.0.total_cmp(&b.0));
    bands
}

fn grey(level: u8) -> Paint {
    Paint::Solid(ResolvedColor::new(Rgb::new(level, level, level), 1.0))
}

fn filled(path: Path, level: u8) -> Item {
    Item::Path(PathItem::filled(
        path,
        Fill {
            paint: grey(level),
            rule: FillRule::NonZero,
        },
    ))
}

/// The stroke of the part of `outline`'s line within `width / 2` px of its path, in the grey
/// `level`; `None` for one of no width.
fn band(
    outline: &OutlineSpec,
    level: u8,
    width: f64,
    defaults: &DrawingDefaults,
) -> Result<Option<Stroke>, DrawError> {
    if width <= 0.0 || !width.is_finite() {
        return Ok(None);
    }
    let mut stroke = Stroke::new(grey(level), width)?;
    stroke.cap = match outline.cap {
        Some(Cap::Round) => LineCap::Round,
        Some(Cap::Square) => LineCap::Square,
        Some(Cap::Butt) | None => LineCap::Butt,
    };
    with_join(stroke, outline, defaults).map(Some)
}

/// The mask that splits `outline`'s stroke along `paths` (its stroked
/// paths, in the shape's `w` by `h` box, drawn `width_px` wide) into its
/// compound lines and stops it under its arrowheads, or `None` for a single
/// line with no head that stops it.
pub fn stroke_mask(
    outline: &OutlineSpec,
    paths: &[&Path],
    width_px: f64,
    w: f64,
    h: f64,
    defaults: &DrawingDefaults,
) -> Result<Option<Mask>, DrawError> {
    // A line of width 0 is a pixel wide, with no gap in it.
    let gaps = if width_px > 0.0 {
        gaps(outline.compound)
    } else {
        &[]
    };
    let cut = |end: Option<ArrowEnd>| end.map(|e| line_cut_px(e, width_px)).filter(|s| *s > 0.0);
    let (head_cut, tail_cut) = (cut(outline.head), cut(outline.tail));
    if (gaps.is_empty() && head_cut.is_none() && tail_cut.is_none())
        || !width_px.is_finite()
        || width_px < 0.0
        || paths.is_empty()
    {
        return Ok(None);
    }
    let stroke = |level: u8, width: f64, path: &Path| -> Result<Option<Item>, DrawError> {
        let stroke = band(outline, level, width, defaults)?;
        Ok(stroke.map(|stroke| Item::Path(PathItem::stroked(path.clone(), stroke))))
    };
    // Each band is cut by a black stroke as wide as its far edge on both
    // sides and given back inside its near edge by a white one; the bands run
    // outward, so a farther band's black never covers a nearer gap's white.
    let bands_items = |bands: &[(f64, f64)], path: &Path| -> Result<Vec<Item>, DrawError> {
        let mut out = Vec::new();
        for (lo, hi) in bands.iter().rev() {
            out.extend(stroke(0, 2.0 * hi * width_px, path)?);
            if *lo > 0.0 {
                out.extend(stroke(255, 2.0 * lo * width_px, path)?);
            }
        }
        Ok(out)
    };

    let margin = width_px + w.abs().max(h.abs());
    let big = Rect::new(
        -margin,
        -margin,
        w.abs() + 2.0 * margin,
        h.abs() + 2.0 * margin,
    );
    let mut items = vec![filled(Path::rect(big)?, 255)];

    let left = side_bands(gaps, false);
    let right = side_bands(gaps, true);
    let subs = subpaths(paths).unwrap_or_default();
    if gaps.is_empty() {
        // Nothing to split: the mask only stops the line under its heads.
    } else if left == right {
        // A gap set the same on both sides needs no side to cut through.
        for path in paths {
            items.extend(bands_items(&right, path)?);
        }
    } else {
        for sub in &subs {
            let Ok(element) = Path::from_kurbo(&sub.path) else {
                continue;
            };
            for (bands, on_right) in [(&left, false), (&right, true)] {
                if bands.is_empty() {
                    continue;
                }
                let Some(region) = side_region(sub, on_right, width_px, big)? else {
                    continue;
                };
                let mut group = Group::new(bands_items(bands, &element)?);
                group.clip = Some(region);
                items.push(Item::Group(group));
            }
        }
    }
    let cuts = end_cuts(outline, &subs, head_cut, tail_cut, width_px)?;
    items.extend(cuts.into_iter().map(|cut| filled(cut, 0)));
    Ok(Some(Mask {
        kind: MaskKind::Luminance,
        items,
    }))
}

/// The open ends of the geometry a head or a tail sits on: the first
/// subpath's start and the last one's end, each as its points from the tip
/// inward. A closed outline has no end to put a head on.
fn open_ends(subs: &[Subpath]) -> [Option<Vec<Point>>; 2] {
    let head = subs.first().filter(|s| !s.closed).map(|s| s.points.clone());
    let tail = subs
        .last()
        .filter(|s| !s.closed)
        .map(|s| s.points.iter().rev().copied().collect());
    [head, tail]
}

/// The point on a line `reach` from its tip in a straight line, walking in
/// from the tip, or the far end of a line shorter than that.
fn chord_base(from_tip: &[Point], reach: f64) -> Option<Point> {
    let tip = *from_tip.first()?;
    let mut prev = tip;
    for &p in from_tip.iter().skip(1) {
        if p.distance(tip) >= reach {
            // Where the segment prev..p crosses the circle of `reach`.
            let (step, start) = (p - prev, prev - tip);
            let quad = step.hypot2();
            let half_lin = start.dot(step);
            let rest = start.hypot2() - reach * reach;
            let along = if quad > 0.0 {
                ((-half_lin + (half_lin * half_lin - quad * rest).max(0.0).sqrt()) / quad)
                    .clamp(0.0, 1.0)
            } else {
                1.0
            };
            return Some(prev + step * along);
        }
        prev = p;
    }
    (prev != tip).then_some(prev)
}

/// The direction each arrowhead points, in degrees in the geometry's own
/// space, for the head and the tail of `outline`: along the chord from the
/// point on the line one head length from the tip to the tip.
///
/// PowerPoint aims a head along that chord, not along the tangent at the
/// tip: on the `connectors` probe document (slide 6, a `curvedConnector2` with a
/// 2 pt line and a medium triangle) the triangle's base centre lay on the
/// curve exactly one head length from the tip, 4.2 degrees off the tangent.
/// `None` keeps the tangent, for a head without a measured axis or an end
/// the geometry does not give.
pub fn head_axes(outline: &OutlineSpec, paths: &[&Path], width_px: f64) -> [Option<f64>; 2] {
    let reach = |end: Option<ArrowEnd>| end.and_then(|e| head_reach_px(e, width_px));
    let reaches = [reach(outline.head), reach(outline.tail)];
    if reaches.iter().all(Option::is_none) {
        return [None, None];
    }
    let subs = subpaths(paths).unwrap_or_default();
    let ends = open_ends(&subs);
    let axis = |reach: Option<f64>, end: &Option<Vec<Point>>| {
        let points = end.as_ref()?;
        let tip = *points.first()?;
        let base = chord_base(points, reach?)?;
        let d = tip - base;
        Some(libm::atan2(d.y, d.x).to_degrees())
    };
    [axis(reaches[0], &ends[0]), axis(reaches[1], &ends[1])]
}

/// The arrowheads `outline` puts on the ends of each of `paths`, in their order, on a line
/// `width_px` wide.
pub(crate) fn heads(
    outline: &OutlineSpec,
    paths: &[&Path],
    width_px: f64,
) -> Result<Vec<Vec<Item>>, DrawError> {
    let paint = head_paint(outline);
    let axes = head_axes(outline, paths, width_px);
    paths
        .iter()
        .map(|path| {
            let mut out = Vec::new();
            for (end, at_start, axis) in [
                (outline.head, true, axes[0]),
                (outline.tail, false, axes[1]),
            ] {
                if let Some(end) = end {
                    out.extend(placed_head(end, &paint, width_px, path, at_start, axis)?);
                }
            }
            Ok(out)
        })
        .collect()
}

/// The boxes that stop an open line under its head and its tail, across the
/// same axis the head is drawn on.
fn end_cuts(
    outline: &OutlineSpec,
    subs: &[Subpath],
    head_cut: Option<f64>,
    tail_cut: Option<f64>,
    width_px: f64,
) -> Result<Vec<Path>, DrawError> {
    let mut out = Vec::new();
    if head_cut.is_none() && tail_cut.is_none() {
        return Ok(out);
    }
    let ends = open_ends(subs);
    let reaches =
        [outline.head, outline.tail].map(|end| end.and_then(|e| head_reach_px(e, width_px)));
    for ((cut_px, end), reach) in [head_cut, tail_cut].into_iter().zip(&ends).zip(reaches) {
        let (Some(cut_px), Some(points)) = (cut_px, end) else {
            continue;
        };
        let Some(&tip) = points.first() else {
            continue;
        };
        let inner = reach
            .and_then(|r| chord_base(points, r))
            .or_else(|| points.get(1).copied());
        if let Some(inner) = inner {
            out.extend(end_cut(inner, tip, cut_px, width_px)?);
        }
    }
    Ok(out)
}

/// A box over the last `cut_px` of a line ending at `tip`, coming from
/// `inner`, and over its cap beyond the tip, so the stroke stops square
/// where PowerPoint stops it under an arrowhead. A line thinner than a pixel
/// is drawn one wide, so the box is at least as wide as one.
fn end_cut(
    inner: Point,
    tip: Point,
    cut_px: f64,
    width_px: f64,
) -> Result<Option<Path>, DrawError> {
    let (dx, dy) = (tip.x - inner.x, tip.y - inner.y);
    let len = libm::hypot(dx, dy);
    if len <= f64::EPSILON {
        return Ok(None);
    }
    let (ux, uy) = (dx / len, dy / len);
    let reach = width_px.max(1.0);
    let (nx, ny) = (-uy * reach, ux * reach);
    let back = Point::new(tip.x - ux * cut_px, tip.y - uy * cut_px);
    let out = Point::new(tip.x + ux * reach, tip.y + uy * reach);
    let corners = [
        Point::new(back.x + nx, back.y + ny),
        Point::new(out.x + nx, out.y + ny),
        Point::new(out.x - nx, out.y - ny),
        Point::new(back.x - nx, back.y - ny),
    ];
    polygon(&corners).map(Some)
}

/// One subpath of the geometry: its curve and its flattened points.
struct Subpath {
    path: BezPath,
    points: Vec<Point>,
    closed: bool,
}

impl Subpath {
    /// Whether it ends where it starts, as arcs around an ellipse do without closing.
    fn returns(&self) -> bool {
        match (self.points.first(), self.points.last()) {
            (Some(first), Some(last)) if self.points.len() > 3 => first.distance(*last) < 1e-6,
            _ => false,
        }
    }
}

/// The region on one side of a subpath, as a clip: inside or outside a
/// closed one by its winding, or a band `width_px` wide along an open one.
fn side_region(
    sub: &Subpath,
    right: bool,
    width_px: f64,
    big: Rect,
) -> Result<Option<Clip>, DrawError> {
    let pts = &sub.points;
    if pts.len() < 2 {
        return Ok(None);
    }
    let clip = |path: Path, rule: FillRule| Clip {
        path,
        rule,
        edges: EdgeMode::Smooth,
    };
    if sub.closed {
        // Twice the signed area: positive where the outline runs clockwise
        // on a y-down page, which puts its right side inside.
        let twice_area: f64 = pts
            .iter()
            .zip(pts.iter().cycle().skip(1))
            .map(|(a, b)| a.x * b.y - b.x * a.y)
            .sum();
        let inside = (twice_area > 0.0) == right;
        let shape = polygon(pts)?;
        return Ok(Some(if inside {
            clip(shape, FillRule::NonZero)
        } else {
            let mut els = Path::rect(big)?.elements().to_vec();
            els.extend_from_slice(shape.elements());
            clip(Path::new(els)?, FillRule::EvenOdd)
        }));
    }
    Ok(Some(clip(beside(pts, right, width_px)?, FillRule::NonZero)))
}

/// One side of the open path through `pts`: the band between it and its copy
/// moved out by the stroke's width along each point's normal.
fn beside(pts: &[Point], right: bool, width_px: f64) -> Result<Path, DrawError> {
    let reach = if right { width_px } else { -width_px };
    let mut band: Vec<Point> = pts.to_vec();
    for i in (0..pts.len()).rev() {
        let prev = pts[i.saturating_sub(1)];
        let next = pts[(i + 1).min(pts.len() - 1)];
        let (dx, dy) = (next.x - prev.x, next.y - prev.y);
        let len = libm::hypot(dx, dy);
        if len <= f64::EPSILON {
            continue;
        }
        // The right of the direction on a y-down page.
        let (nx, ny) = (-dy / len, dx / len);
        band.push(Point::new(pts[i].x + nx * reach, pts[i].y + ny * reach));
    }
    polygon(&band)
}

fn polygon(points: &[Point]) -> Result<Path, DrawError> {
    let mut b = PathBuilder::new();
    for (i, p) in points.iter().enumerate() {
        if i == 0 {
            b.move_to(p.x, p.y);
        } else {
            b.line_to(p.x, p.y);
        }
    }
    b.close();
    b.finish()
}

/// The most path elements and flattened points the side regions and end
/// cuts are built from. A geometry beyond them is drawn without its
/// one-sided gaps and end cuts rather than with a mask whose size the document
/// chooses.
const MAX_ELEMENTS: usize = 20_000;
const MAX_POINTS: usize = 200_000;

/// The largest coordinate, in pixels, a side region is built for: far
/// beyond any page, and small enough that flattening stays bounded.
const MAX_EXTENT_PX: f64 = 1.0e7;

/// Every subpath of `paths`, in drawing order, or `None` when the geometry
/// is too large to build regions from or holds a coordinate beyond
/// [`MAX_EXTENT_PX`].
///
/// The flattening tolerance grows with the path's extent, so the number of
/// points a curve flattens to is bounded by its count of segments rather
/// than by how far its coordinates reach.
fn subpaths(paths: &[&Path]) -> Option<Vec<Subpath>> {
    let elements: usize = paths.iter().map(|p| p.elements().len()).sum();
    if elements > MAX_ELEMENTS {
        return None;
    }
    let mut out = Vec::new();
    let mut budget = MAX_POINTS;
    for path in paths {
        let path = path.to_kurbo();
        let bounds = path.bounding_box();
        let extent = bounds.width().max(bounds.height());
        let finite = [bounds.x0, bounds.y0, bounds.x1, bounds.y1]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= MAX_EXTENT_PX);
        if !finite {
            return None;
        }
        let tolerance = (extent / 4096.0).max(0.1);
        let mut current = BezPath::new();
        let mut closed = false;
        let mut flush = |current: &mut BezPath, closed: bool, out: &mut Vec<Subpath>| {
            if current.elements().len() > 1 {
                let mut points = Vec::new();
                let mut over = false;
                kurbo::flatten(current.iter(), tolerance, |el| match el {
                    KPathEl::MoveTo(p) | KPathEl::LineTo(p) => {
                        if points.len() < budget {
                            points.push(p);
                        } else {
                            over = true;
                        }
                    }
                    _ => {}
                });
                budget -= points.len();
                out.push(Subpath {
                    path: std::mem::take(current),
                    points,
                    closed,
                });
                over
            } else {
                *current = BezPath::new();
                false
            }
        };
        for el in path.elements() {
            match el {
                KPathEl::MoveTo(_) => {
                    if flush(&mut current, closed, &mut out) {
                        return None;
                    }
                    closed = false;
                    current.push(*el);
                }
                KPathEl::ClosePath => {
                    current.push(*el);
                    closed = true;
                }
                _ => current.push(*el),
            }
        }
        if flush(&mut current, closed, &mut out) {
            return None;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests;
