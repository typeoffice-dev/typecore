//! A crisp stroke as PowerPoint draws an outline
//! (`testing/powerpoint-probes/axis-edges`): a whole number of target
//! pixels wide, at least one, each axis-aligned side's band of `n` pixels
//! starting at `floor(c + 0.5) - floor(n / 2)` for a side whose centre line
//! is at `c`, the same at every phase. Curves, slanted sides and joins stay
//! anti-aliased, as a rounded rectangle's arcs are beside its crisp sides.

use vello_cpu::kurbo::{self, BezPath, PathEl, Point};

/// How near two target coordinates are to be one: a side's end points and
/// the points of the curves that meet it.
const SAME: f64 = 1e-6;

/// `path` mapped through `at` onto the target with each axis-aligned
/// side's centre line moved to where its band lies, and `style` as the
/// target draws it: its width rounded to whole pixels, at least one, its
/// dashes scaled with the path. `None` when `at` scales the two axes
/// apart, which gives a stroke two widths.
pub(crate) fn snapped_stroke(
    path: &BezPath,
    style: &kurbo::Stroke,
    at: kurbo::Affine,
) -> Option<(BezPath, kurbo::Stroke)> {
    let [a, b, c, d, _, _] = at.as_coeffs();
    let (sx, sy) = (libm::hypot(a, b), libm::hypot(c, d));
    if (sx - sy).abs() > SAME * sx.max(sy) || sx <= 0.0 {
        return None;
    }
    let n = (style.width * sx).round().max(1.0);
    // A band of n pixels starting at floor(c + 0.5) - floor(n / 2), as the
    // centre line a stroke n wide is drawn about: a pixel's centre for an
    // odd n, a pixel's edge for an even one.
    let centre = |c: f64| (c + 0.5).floor() - (n / 2.0).floor() + n / 2.0;
    let device = at * path.clone();
    let (mut xs, mut ys) = (Vec::new(), Vec::new());
    for_each_line(&device, |p, q| {
        if (p.x - q.x).abs() < SAME && (p.y - q.y).abs() >= SAME {
            xs.push((p.x, centre(p.x)));
        } else if (p.y - q.y).abs() < SAME && (p.x - q.x).abs() >= SAME {
            ys.push((p.y, centre(p.y)));
        }
    });
    let moved = |v: f64, sides: &[(f64, f64)]| {
        sides
            .iter()
            .find(|(c, _)| (v - c).abs() < SAME)
            .map_or(v, |&(_, to)| to)
    };
    // Every point on a side's line moves with it, so a curve meeting the
    // side keeps its tangent.
    let snap = |p: Point| Point::new(moved(p.x, &xs), moved(p.y, &ys));
    let out = device
        .elements()
        .iter()
        .map(|el| match *el {
            PathEl::MoveTo(p) => PathEl::MoveTo(snap(p)),
            PathEl::LineTo(p) => PathEl::LineTo(snap(p)),
            PathEl::QuadTo(c, p) => PathEl::QuadTo(snap(c), snap(p)),
            PathEl::CurveTo(c1, c2, p) => PathEl::CurveTo(snap(c1), snap(c2), snap(p)),
            PathEl::ClosePath => PathEl::ClosePath,
        })
        .collect();
    let mut target = style.clone();
    target.width = n;
    target.dash_offset *= sx;
    for length in &mut target.dash_pattern {
        *length *= sx;
    }
    Some((out, target))
}

/// Calls `line` with the end points of each straight segment of `path`,
/// a closing segment included.
fn for_each_line(path: &BezPath, mut line: impl FnMut(Point, Point)) {
    let (mut start, mut at) = (Point::ZERO, Point::ZERO);
    for el in path.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                start = p;
                at = p;
            }
            PathEl::LineTo(p) => {
                line(at, p);
                at = p;
            }
            PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => at = p,
            PathEl::ClosePath => {
                line(at, start);
                at = start;
            }
        }
    }
}
