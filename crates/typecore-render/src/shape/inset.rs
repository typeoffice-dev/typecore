//! An inset line's path on geometry other than a rectangle: the geometry
//! moved in by half the line's width, which PowerPoint 16.114 draws an inset
//! line on, single or compound (`testing/powerpoint-probes/axis-edges`,
//! `residue3`).

use typecore_draw::Path;
use typecore_draw::cut_into_lines;
use typecore_draw::kurbo::{self, BezPath, PathEl};

use crate::page_work::PageWork;

/// How finely the moved geometry follows the curves, in pixels.
const TOLERANCE: f64 = 0.01;

/// The lines of a moved outline that hold as much as a solid's plane.
const LINES_A_PLANE: u64 = 16;

/// `path` moved in by `half` (half the line's width): each closed subpath
/// flattened and every side moved in parallel by `half`, consecutive sides
/// meeting where their moved lines cross, as a mitred inset does, running
/// the way the subpath runs so a compound line's thick and thin lines keep
/// their sides. `None` for a path with an open subpath, which encloses
/// nothing to move into, or one too small to move into.
pub(crate) fn moved_in(path: &Path, half: f64, work: &mut PageWork) -> Option<Path> {
    if !(half > 0.0 && half.is_finite()) {
        return None;
    }
    let geometry = path.to_kurbo();
    let subpaths = split(&geometry);
    if subpaths.is_empty() || subpaths.iter().any(|s| !closed(s)) {
        return None;
    }
    let mut out = BezPath::new();
    for subpath in &subpaths {
        let points = polygon(subpath);
        if points.len() < 3 || !work.take(1 + points.len() as u64 / LINES_A_PLANE) {
            return None;
        }
        let area = signed_area(&points);
        // The side the inside lies on: moving every side that way shrinks
        // the area.
        let moved = [half, -half]
            .into_iter()
            .filter_map(|by| offset(&points, by))
            .find(|m| signed_area(m).abs() < area.abs() && signed_area(m) * area > 0.0)?;
        for (i, p) in moved.iter().enumerate() {
            if i == 0 {
                out.move_to(*p);
            } else {
                out.line_to(*p);
            }
        }
        out.close_path();
    }
    Path::from_kurbo(&out).ok()
}

/// True when `path` turns both ways somewhere along a subpath: a corner
/// bends in (a plus, a star, an arrow) where every other bends out.
pub(crate) fn has_concave_corner(path: &Path) -> bool {
    split(&path.to_kurbo()).iter().any(|subpath| {
        let points = polygon(subpath);
        let n = points.len();
        if n < 3 {
            return false;
        }
        let turns: Vec<f64> = (0..n)
            .map(|i| {
                let (a, b, c) = (points[i], points[(i + 1) % n], points[(i + 2) % n]);
                (b - a).cross(c - b)
            })
            .filter(|t| t.abs() > 1e-9)
            .collect();
        turns.iter().any(|t| *t > 0.0) && turns.iter().any(|t| *t < 0.0)
    })
}

/// The corners of `subpath` flattened, without repeats or the closing one.
fn polygon(subpath: &BezPath) -> Vec<kurbo::Point> {
    let mut points: Vec<kurbo::Point> = Vec::new();
    cut_into_lines(subpath, TOLERANCE, |el| match el {
        PathEl::MoveTo(p) | PathEl::LineTo(p)
            if points.last().is_none_or(|q| q.distance(p) > 1e-9) =>
        {
            points.push(p);
        }
        _ => {}
    });
    while points.len() > 1 && points[0].distance(points[points.len() - 1]) <= 1e-9 {
        points.pop();
    }
    points
}

fn signed_area(points: &[kurbo::Point]) -> f64 {
    let n = points.len();
    (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f64>()
        / 2.0
}

/// `points`, a closed polygon, with every side moved `by` to its left (on
/// a y-down page) and consecutive moved sides meeting where they cross.
fn offset(points: &[kurbo::Point], by: f64) -> Option<Vec<kurbo::Point>> {
    let n = points.len();
    let side = |i: usize| -> Option<(kurbo::Point, kurbo::Vec2)> {
        let (a, b) = (points[i], points[(i + 1) % n]);
        let d = b - a;
        let len = d.hypot();
        if len <= 1e-12 {
            return None;
        }
        let d = d / len;
        Some((a + kurbo::Vec2::new(d.y, -d.x) * by, d))
    };
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (p0, d0) = side((i + n - 1) % n)?;
        let (p1, d1) = side(i)?;
        let cross = d0.cross(d1);
        if cross.abs() < 1e-9 {
            // Sides along one line: the moved corner is the moved point.
            out.push(p1);
            continue;
        }
        let t = (p1 - p0).cross(d1) / cross;
        out.push(p0 + d0 * t);
    }
    Some(out)
}

/// The subpaths of `path`, each from its move.
fn split(path: &BezPath) -> Vec<BezPath> {
    let mut out: Vec<BezPath> = Vec::new();
    for el in path.elements() {
        if matches!(el, PathEl::MoveTo(_)) || out.is_empty() {
            out.push(BezPath::new());
        }
        if let Some(last) = out.last_mut() {
            last.push(*el);
        }
    }
    out.retain(|s| s.elements().len() > 1);
    out
}

fn closed(subpath: &BezPath) -> bool {
    matches!(subpath.elements().last(), Some(PathEl::ClosePath))
}
