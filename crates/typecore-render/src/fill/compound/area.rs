//! The area a line covers: what a solid raised from a line with ends stands on.

use typecore_draw::kurbo::{BezPath, Point, Vec2};
use typecore_draw::{Affine, DrawError, Item, Path, Rect};
use typecore_model::resolve::DrawingDefaults;

use super::{
    MAX_ELEMENTS, Subpath, band, beside, end_cuts, gaps, heads, line_cut_px, side_bands, subpaths,
};
use crate::fill::tight_bounds;
use crate::polygons::Cutting;
use crate::spec::OutlineSpec;
use crate::spec::line::{ArrowEnd, Cap};

/// How far the area may stray from a curve of the line, in px.
const TOLERANCE: f64 = 0.01;

/// How far the box of a line may stray from it, in px.
const BOX_TOLERANCE: f64 = 0.1;

/// How far a gap between two stripes runs past the flat ends of the line, in px, so that nothing
/// is left between the stripes there.
const PAST_ENDS: f64 = 1.0;

/// Where the parts of a line stand among the paths its area is cut from: its strokes along
/// outlines that close and along those with ends, the head at either end, the boxes that stop
/// the line under them, and three paths for each gap between the stripes of a compound line.
const CLOSED: usize = 0;
const OPEN: usize = 1;
const HEADS: [usize; 2] = [2, 3];
const CUTS: usize = 4;
const GAPS: usize = 5;

/// The area `outline`'s line covers along `paths`, `width_px` wide, with its heads and without
/// its dashes: each stripe of a compound line by itself along a path with ends, the whole of it
/// around one that closes. `None` for a line that covers nothing, or one cutting it takes more
/// for than `cutting` has left.
pub(crate) fn line_area(
    outline: &OutlineSpec,
    paths: &[&Path],
    width_px: f64,
    defaults: &DrawingDefaults,
    cutting: &mut Cutting,
) -> Result<Option<Path>, DrawError> {
    let Some(subs) = subpaths(paths) else {
        return Ok(None);
    };
    let (closed, open): (Vec<&Subpath>, Vec<&Subpath>) =
        subs.iter().partition(|sub| sub.closed || sub.returns());
    let along = |subs: &[&Subpath], width: f64| -> Result<BezPath, DrawError> {
        let mut area = BezPath::new();
        let Some(stroke) = band(outline, 0, width, defaults)? else {
            return Ok(area);
        };
        for sub in subs.iter().copied() {
            match Path::from_kurbo(&sub.path)?.stroke_outline(&stroke, TOLERANCE) {
                Ok(covered) => add(&mut area, &covered),
                // A path that goes nowhere has no width between flat ends.
                Err(DrawError::EmptyPath) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(area)
    };
    let mut parts = vec![along(&closed, width_px)?, along(&open, width_px)?];
    let (mut first, mut last) = (outline.clone(), outline.clone());
    (first.tail, last.head) = (None, None);
    for end in [first, last] {
        let mut area = BezPath::new();
        for items in heads(&end, paths, width_px)? {
            painted(&items, Affine::IDENTITY, &mut area)?;
        }
        parts.push(area);
    }
    let cut = |end: Option<ArrowEnd>| end.map(|e| line_cut_px(e, width_px)).filter(|s| *s > 0.0);
    let (head_cut, tail_cut) = (cut(outline.head), cut(outline.tail));
    let mut cuts = BezPath::new();
    for stop in end_cuts(outline, &subs, head_cut, tail_cut, width_px)? {
        add(&mut cuts, &stop);
    }
    parts.push(cuts);
    let splits = splits(outline);
    let flat = matches!(outline.cap, Some(Cap::Butt) | None);
    let split: Vec<Subpath> = match flat && !splits.is_empty() {
        true => open.iter().map(|sub| longer(sub, PAST_ENDS)).collect(),
        false => Vec::new(),
    };
    let split: Vec<&Subpath> = if flat { split.iter().collect() } else { open };
    for &(near, far, on_right) in &splits {
        parts.push(along(&split, 2.0 * far * width_px)?);
        parts.push(along(&split, 2.0 * near * width_px)?);
        let mut side = BezPath::new();
        if let Some(on_right) = on_right {
            for sub in &split {
                add(&mut side, &beside(&sub.points, on_right, width_px)?);
            }
        }
        parts.push(side);
    }
    let area = cutting.combined(&parts, |times| {
        let within = |part: usize| times(part) != 0;
        let gap = |(index, (.., on_right)): (usize, &Split)| {
            let at = GAPS + 3 * index;
            within(at) && !within(at + 1) && (on_right.is_none() || within(at + 2))
        };
        HEADS.into_iter().any(within)
            || !within(CUTS)
                && (within(CLOSED) || within(OPEN) && !splits.iter().enumerate().any(gap))
    });
    match area.map(|area| Path::from_kurbo(&area)) {
        Some(Ok(area)) => Ok(Some(area)),
        Some(Err(DrawError::EmptyPath)) | None => Ok(None),
        Some(Err(error)) => Err(error),
    }
}

/// The box of what `outline`'s line paints along `paths`, `width_px` wide, with its heads and
/// without its dashes; `None` for a line that paints nothing. The box of an outline of too many
/// parts to stroke is that of the outline, half the width larger all round.
pub(crate) fn line_box(
    outline: &OutlineSpec,
    paths: &[&Path],
    width_px: f64,
    defaults: &DrawingDefaults,
) -> Result<Option<Rect>, DrawError> {
    let Some(stroke) = band(outline, 0, width_px, defaults)? else {
        return Ok(None);
    };
    let parts: usize = paths.iter().map(|path| path.elements().len()).sum();
    let mut boxes = Vec::new();
    for path in paths {
        if parts > MAX_ELEMENTS {
            let (bounds, by) = (tight_bounds(path), width_px / 2.0);
            boxes.push(Rect::new(
                bounds.x - by,
                bounds.y - by,
                bounds.width + 2.0 * by,
                bounds.height + 2.0 * by,
            ));
            continue;
        }
        match path.stroke_outline(&stroke, BOX_TOLERANCE) {
            Ok(covered) => boxes.push(tight_bounds(&covered)),
            // A path that goes nowhere has no width between flat ends.
            Err(DrawError::EmptyPath) => {}
            Err(error) => return Err(error),
        }
    }
    let mut ends = BezPath::new();
    for items in heads(outline, paths, width_px)? {
        painted(&items, Affine::IDENTITY, &mut ends)?;
    }
    if !ends.is_empty() {
        boxes.push(tight_bounds(&Path::from_kurbo(&ends)?));
    }
    Ok(boxes.into_iter().reduce(Rect::union))
}

/// `sub`, a path with ends, running straight on for `by` px at either.
fn longer(sub: &Subpath, by: f64) -> Subpath {
    let past = |mut points: &mut dyn Iterator<Item = &Point>| -> Option<Point> {
        let end = *points.next()?;
        let inner = *(&mut points).find(|p| p.distance(end) > 1e-9)?;
        let along: Vec2 = end - inner;
        Some(end + along / along.hypot() * by)
    };
    let mut points = sub.points.clone();
    let mut path = BezPath::new();
    let mut elements = sub.path.elements().iter().copied();
    let first = past(&mut sub.points.iter());
    if let (Some(first), Some(start)) = (first, sub.points.first()) {
        points.insert(0, first);
        path.move_to(first);
        path.line_to(*start);
        elements.next();
    }
    path.extend(elements);
    if let Some(last) = past(&mut sub.points.iter().rev()) {
        points.push(last);
        path.line_to(last);
    }
    Subpath {
        path,
        points,
        closed: false,
    }
}

/// A gap between two stripes of a line: from how near its path to how far, in fractions of its
/// width, and whether on the path's right alone or its left; `None` for one on both sides.
type Split = (f64, f64, Option<bool>);

fn splits(outline: &OutlineSpec) -> Vec<Split> {
    let between = gaps(outline.compound);
    let (left, right) = (side_bands(between, false), side_bands(between, true));
    if left == right {
        return right.iter().map(|&(near, far)| (near, far, None)).collect();
    }
    [(left, false), (right, true)]
        .into_iter()
        .flat_map(|(bands, on_right)| {
            bands
                .into_iter()
                .map(move |(near, far)| (near, far, Some(on_right)))
        })
        .collect()
}

fn add(area: &mut BezPath, path: &Path) {
    area.extend(path.to_kurbo().iter());
}

/// Adds to `area` what `items`, placed by `at`, paint.
fn painted(items: &[Item], at: Affine, area: &mut BezPath) -> Result<(), DrawError> {
    for item in items {
        match item {
            Item::Group(group) => painted(&group.items, at.then(group.transform), area)?,
            Item::Path(drawn) => {
                if drawn.fill.is_some() {
                    add(area, &drawn.path.transformed(at));
                }
                if let Some(stroke) = &drawn.stroke {
                    let line = drawn.path.stroke_outline(stroke, TOLERANCE)?;
                    add(area, &line.transformed(at));
                }
            }
            Item::Glyphs(_) | Item::Picture(_) | Item::Warp(_) => {}
        }
    }
    Ok(())
}
