//! The smoothed curve PowerPoint draws through a line's points.

use slideglance_draw::{Path, PathBuilder};
use typecore_model::chart::ChartSeries;

use crate::chart::paint::pt;
use crate::error::RenderError;

/// The smoothed curve through `points`, one cubic Bezier per segment as
/// [`smooth_segment_handles`] lays it. Two points or fewer are joined straight; `None` for
/// fewer than two.
pub(crate) fn smooth_path(points: &[(f64, f64)]) -> Result<Option<Path>, RenderError> {
    let Some(first) = points.first() else {
        return Ok(None);
    };
    if points.len() < 2 {
        return Ok(None);
    }
    let mut b = PathBuilder::new();
    b.move_to(first.0, first.1);
    if points.len() < 3 {
        for p in &points[1..] {
            b.line_to(p.0, p.1);
        }
    } else {
        for i in 0..(points.len() - 1) {
            let (c1, c2) = smooth_segment_handles(points, i);
            let p2 = points[i + 1];
            b.cubic_to(pt(c1.0, c1.1), pt(c2.0, c2.1), pt(p2.0, p2.1));
        }
    }
    Ok(Some(b.finish()?))
}

/// The segments of [`smooth_path`], each its own path starting at the point before it: what
/// a line whose segments take different colours draws, with the same curve the whole path
/// takes.
pub(crate) fn smooth_path_segments(points: &[(f64, f64)]) -> Result<Vec<Path>, RenderError> {
    let mut out = Vec::new();
    if points.len() < 3 {
        for w in points.windows(2) {
            out.push(
                PathBuilder::new()
                    .move_to(w[0].0, w[0].1)
                    .line_to(w[1].0, w[1].1)
                    .finish()?,
            );
        }
        return Ok(out);
    }
    for i in 0..points.len() - 1 {
        let (c1, c2) = smooth_segment_handles(points, i);
        let (p1, p2) = (points[i], points[i + 1]);
        out.push(
            PathBuilder::new()
                .move_to(p1.0, p1.1)
                .cubic_to(pt(c1.0, c1.1), pt(c2.0, c2.1), pt(p2.0, p2.1))
                .finish()?,
        );
    }
    Ok(out)
}

/// The two control points of the smooth segment from `points[i]` to `points[i + 1]`;
/// `points` holds at least two points.
///
/// Read from PowerPoint 16.113.2's PDF export of smoothed line and scatter series, whose
/// curves it writes as one cubic Bezier per segment:
///
/// - at an inner point the tangent handle is a sixth of the vector from the point before
///   to the point after, as a Catmull-Rom spline has it;
/// - at the first and the last point the handle lies along the segment, a third of its
///   length;
/// - where the longer handle of a segment would reach past half the segment's chord, both
///   of its handles are shortened by one factor until it reaches exactly half.
#[allow(clippy::similar_names)]
fn smooth_segment_handles(points: &[(f64, f64)], i: usize) -> ((f64, f64), (f64, f64)) {
    let p1 = points[i];
    let p2 = points[i + 1];
    let (mut h1x, mut h1y) = match i.checked_sub(1).map(|j| points[j]) {
        Some(p0) => ((p2.0 - p0.0) / 6.0, (p2.1 - p0.1) / 6.0),
        None => ((p2.0 - p1.0) / 3.0, (p2.1 - p1.1) / 3.0),
    };
    let (mut h2x, mut h2y) = match points.get(i + 2) {
        Some(p3) => ((p3.0 - p1.0) / 6.0, (p3.1 - p1.1) / 6.0),
        None => ((p2.0 - p1.0) / 3.0, (p2.1 - p1.1) / 3.0),
    };
    let half_chord = libm::hypot(p2.0 - p1.0, p2.1 - p1.1) / 2.0;
    let longer = libm::hypot(h1x, h1y).max(libm::hypot(h2x, h2y));
    if longer > half_chord && longer > 0.0 {
        let k = half_chord / longer;
        (h1x, h1y, h2x, h2y) = (h1x * k, h1y * k, h2x * k, h2y * k);
    }
    ((p1.0 + h1x, p1.1 + h1y), (p2.0 - h2x, p2.1 - h2y))
}

/// The box `(x, y, w, h)` of the line through `points`, smoothed as [`smooth_path`] draws
/// it when `smooth`, else straight; `None` for no points. A smoothed curve reaches past its
/// points where a segment overshoots, and the box takes those reaches.
pub(crate) fn line_box(points: &[(f64, f64)], smooth: bool) -> Option<(f64, f64, f64, f64)> {
    let first = *points.first()?;
    let mut lo = first;
    let mut hi = first;
    let mut take = |p: (f64, f64)| {
        lo = (lo.0.min(p.0), lo.1.min(p.1));
        hi = (hi.0.max(p.0), hi.1.max(p.1));
    };
    for &p in points {
        take(p);
    }
    if smooth && points.len() >= 3 {
        for i in 0..points.len() - 1 {
            let (c1, c2) = smooth_segment_handles(points, i);
            let (p0, p3) = (points[i], points[i + 1]);
            let axis = |a: f64, b: f64, c: f64, d: f64| {
                // Where the cubic's derivative along one axis is zero.
                let (qa, qb, qc) = (
                    3.0 * (-a + 3.0 * b - 3.0 * c + d),
                    6.0 * (a - 2.0 * b + c),
                    3.0 * (b - a),
                );
                let mut roots = Vec::new();
                if qa.abs() < 1e-12 {
                    if qb.abs() > 1e-12 {
                        roots.push(-qc / qb);
                    }
                } else {
                    let disc = qb * qb - 4.0 * qa * qc;
                    if disc >= 0.0 {
                        roots.push((-qb + disc.sqrt()) / (2.0 * qa));
                        roots.push((-qb - disc.sqrt()) / (2.0 * qa));
                    }
                }
                roots
            };
            let at = |t: f64| {
                let mt = 1.0 - t;
                let f = |a: f64, b: f64, c: f64, d: f64| {
                    mt * mt * mt * a + 3.0 * mt * mt * t * b + 3.0 * mt * t * t * c + t * t * t * d
                };
                (f(p0.0, c1.0, c2.0, p3.0), f(p0.1, c1.1, c2.1, p3.1))
            };
            for t in axis(p0.0, c1.0, c2.0, p3.0)
                .into_iter()
                .chain(axis(p0.1, c1.1, c2.1, p3.1))
                .filter(|t| (0.0..=1.0).contains(t))
            {
                take(at(t));
            }
        }
    }
    Some((lo.0, lo.1, hi.0 - lo.0, hi.1 - lo.1))
}

/// Whether a series' line is drawn smoothed: what its `c:smooth` states, and smoothed where
/// it states nothing.
pub(crate) fn line_is_smooth(series: &ChartSeries<'_>) -> bool {
    series.smooth.unwrap_or(true)
}
