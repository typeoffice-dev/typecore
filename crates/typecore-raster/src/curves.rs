//! Curves cut into chords before the engine fills them.
//!
//! The engine cuts a curve into chords that stray from it by up to a quarter
//! of a pixel. Chords lie inside the curve, so a disc of 170 pixels lost
//! 0.12 pixels of its radius, a ring as much on both its edges and a letter
//! some of its weight. Here a chord strays by a fiftieth of a pixel at most,
//! some five of the 255 levels of a pixel, and the engine meets lines only.

use std::borrow::Cow;

use vello_cpu::kurbo::{Affine, BezPath, PathEl, Point, Rect, flatten};

/// How far a chord may stray from its curve, in the target's pixels.
const FLATNESS: f64 = 0.02;

/// The chords a curve is cut into where it bends the most for its reach. A curve that reaches past
/// some 300,000 pixels is cut coarser than [`FLATNESS`] for it, so that no file makes a curve of
/// more chords than a page shows.
const CHORDS: f64 = 4096.0;

/// `path`, drawn through `at` onto a target of `size` pixels, with its curves as chords. A curve
/// wholly past one side of the target is one chord: it covers no pixel, and the lines through the
/// target cross it as often as they cross the chord.
pub(crate) fn cut<'p>(path: &'p BezPath, at: Affine, size: (u16, u16)) -> Cow<'p, BezPath> {
    let elements = path.elements();
    let curved = |el: &PathEl| matches!(el, PathEl::QuadTo(..) | PathEl::CurveTo(..));
    if !elements.iter().any(curved) {
        return Cow::Borrowed(path);
    }
    let Some(tolerance) = tolerance(path, at) else {
        return Cow::Borrowed(path);
    };
    let (width, height) = (f64::from(size.0), f64::from(size.1));
    let past = |points: &[Point]| {
        let nothing = Rect::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        let hull = points
            .iter()
            .fold(nothing, |hull, p| hull.union_pt(at * *p));
        hull.x1 < 0.0 || hull.x0 > width || hull.y1 < 0.0 || hull.y0 > height
    };
    let (mut start, mut pen) = (Point::ZERO, Point::ZERO);
    let near = elements.iter().map(|el| {
        let (drawn, end) = match *el {
            PathEl::QuadTo(c, p) if past(&[pen, c, p]) => (PathEl::LineTo(p), p),
            PathEl::CurveTo(c1, c2, p) if past(&[pen, c1, c2, p]) => (PathEl::LineTo(p), p),
            PathEl::MoveTo(p) => {
                start = p;
                (*el, p)
            }
            PathEl::LineTo(p) | PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => (*el, p),
            PathEl::ClosePath => (*el, start),
        };
        pen = end;
        drawn
    });
    let mut out = BezPath::with_capacity(2 * elements.len());
    flatten(near, tolerance, |el| out.push(el));
    Cow::Owned(out)
}

/// How far a chord may stray from the curves of `path`, in the space `at` maps onto the target:
/// [`FLATNESS`] over the most `at` stretches a length, or more for a path that reaches far past
/// any target ([`CHORDS`]). `None` when `at` maps everything onto a point or is not a number.
pub(crate) fn tolerance(path: &BezPath, at: Affine) -> Option<f64> {
    let [a, b, c, d, ..] = at.as_coeffs();
    let longest = 0.5 * (libm::hypot(a + d, b - c) + libm::hypot(a - d, b + c));
    let reach = path
        .elements()
        .iter()
        .flat_map(|el| match *el {
            PathEl::MoveTo(p) | PathEl::LineTo(p) => [Some(p), None, None],
            PathEl::QuadTo(c, p) => [Some(c), Some(p), None],
            PathEl::CurveTo(c1, c2, p) => [Some(c1), Some(c2), Some(p)],
            PathEl::ClosePath => [None; 3],
        })
        .flatten()
        .map(|p| at * p)
        .fold(0.0, |reach: f64, p| reach.max(p.x.abs()).max(p.y.abs()));
    let tolerance = FLATNESS.max(reach / (CHORDS * CHORDS)) / longest;
    (tolerance.is_finite() && tolerance > 0.0).then_some(tolerance)
}

#[cfg(test)]
mod tests {
    use vello_cpu::kurbo::{Circle, Shape as _};

    use super::*;

    /// The elements a disc of `radius` through the middle of a target is cut into.
    fn chords(radius: f64) -> usize {
        let disc = Circle::new((radius, 50.0), radius).to_path(radius * 1e-6);
        cut(&disc, Affine::IDENTITY, (100, 100)).elements().len()
    }

    #[test]
    fn a_curve_as_large_as_a_page_is_cut_finely_and_an_immense_one_into_so_many_chords() {
        assert!(chords(1e3) > chords(10.0));
        // A whole circle takes half pi times as many as `CHORDS` states for its reach.
        let most = 2 * CHORDS as usize;
        for radius in [1e6, 1e9, 1e14] {
            assert!(chords(radius) < most, "{radius}: {}", chords(radius));
        }
    }

    #[test]
    fn a_curve_past_a_side_of_the_target_is_one_chord() {
        let mut path = BezPath::new();
        path.move_to((-10.0, 0.0));
        path.quad_to((-500.0, 50.0), (-10.0, 100.0));
        path.close_path();
        let cut = cut(&path, Affine::IDENTITY, (100, 100));
        assert_eq!(cut.elements()[1], PathEl::LineTo((-10.0, 100.0).into()));
        assert_eq!(cut.elements().len(), 3);
    }

    #[test]
    fn a_map_onto_a_point_has_no_tolerance() {
        let path = Circle::new((0.0, 0.0), 1.0).to_path(0.1);
        assert_eq!(tolerance(&path, Affine::scale(0.0)), None);
    }
}
