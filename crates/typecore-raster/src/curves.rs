//! Curves cut into chords before the engine fills them.
//!
//! The engine cuts a curve into chords that stray from it by up to a quarter
//! of a pixel. Chords lie inside the curve, so a disc of 170 pixels lost
//! 0.12 pixels of its radius, a ring as much on both its edges and a letter
//! some of its weight. Here a chord strays by a fiftieth of a pixel at most,
//! some five of the 255 levels of a pixel, and the engine meets lines only.

use std::borrow::Cow;
use std::slice::Iter;

use vello_cpu::kurbo::{
    Affine, BezPath, CubicBez, ParamCurve as _, PathEl, PathSeg, Point, QuadBez, Rect, flatten,
};

/// How far a chord may stray from its curve, in the target's pixels.
const FLATNESS: f64 = 0.02;

/// The largest curve that is cut whole, in the target's pixels: `flatten` cuts no curve finer than
/// 2^-17 of its own size, so that a larger one would lose [`FLATNESS`].
const LARGEST: f64 = FLATNESS * 131_072.0;

/// How often a curve is halved at most: as often as its numbers have bits. What is still larger
/// than [`LARGEST`] then belongs to a curve of more than 10^19 pixels, and is one chord.
const HALVINGS: u32 = f64::MANTISSA_DIGITS;

/// The chords a stroked curve is laid out for where it bends the most for its reach. A path that
/// reaches past some 300,000 pixels is stroked coarser than [`FLATNESS`] for it, so that no file
/// makes a stroke of more curves than a page shows.
const CHORDS: f64 = 4096.0;

/// `path`, drawn through `at` onto a target of `size` pixels, with its curves as chords. A curve
/// wholly past one side of the target is one chord: it covers no pixel, and the lines through the
/// target cross it as often as they cross the chord. A curve too large to be cut whole is halved
/// until each part is small enough or past a side, so that it keeps its edge on the target however
/// far it reaches, and takes no more chords than the target has room for.
pub(crate) fn cut<'p>(path: &'p BezPath, at: Affine, size: (u16, u16)) -> Cow<'p, BezPath> {
    let elements = path.elements();
    let curved = |el: &PathEl| matches!(el, PathEl::QuadTo(..) | PathEl::CurveTo(..));
    if !elements.iter().any(curved) {
        return Cow::Borrowed(path);
    }
    let Some(tolerance) = finest(at) else {
        return Cow::Borrowed(path);
    };
    let near = Near {
        elements: elements.iter(),
        start: Point::ZERO,
        pen: Point::ZERO,
        waiting: Vec::new(),
        at,
        width: f64::from(size.0),
        height: f64::from(size.1),
    };
    let mut out = BezPath::with_capacity(2 * elements.len());
    flatten(near, tolerance, |el| out.push(el));
    Cow::Owned(out)
}

/// The elements of a path with each curve in the parts it is cut in ([`cut`]).
struct Near<'p> {
    elements: Iter<'p, PathEl>,
    /// Where the contour began and where it stands.
    start: Point,
    pen: Point,
    /// The parts of the curve at the pen still to come, the next one last, and how often each has
    /// been halved.
    waiting: Vec<(PathSeg, u32)>,
    /// The map onto the target, and the target's size.
    at: Affine,
    width: f64,
    height: f64,
}

impl Near<'_> {
    /// The first part of `curve`, a part halved `halvings` times itself, that is small enough or
    /// past a side of the target; the rest of it waits.
    fn part(&mut self, mut curve: PathSeg, mut halvings: u32) -> PathEl {
        loop {
            let hull = self.hull(curve);
            let past =
                hull.x1 < 0.0 || hull.x0 > self.width || hull.y1 < 0.0 || hull.y0 > self.height;
            if !past && hull.width().max(hull.height()) <= LARGEST {
                return curve.as_path_el();
            }
            if past || halvings == HALVINGS {
                return PathEl::LineTo(curve.end());
            }
            halvings += 1;
            let (first, second) = curve.subdivide();
            self.waiting.push((second, halvings));
            curve = first;
        }
    }

    /// The box on the target round the points that state `curve`.
    fn hull(&self, curve: PathSeg) -> Rect {
        let points = match curve {
            PathSeg::Line(l) => [l.p0, l.p1, l.p1, l.p1],
            PathSeg::Quad(q) => [q.p0, q.p1, q.p2, q.p2],
            PathSeg::Cubic(c) => [c.p0, c.p1, c.p2, c.p3],
        };
        let nothing = Rect::new(f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        points
            .into_iter()
            .fold(nothing, |hull, p| hull.union_pt(self.at * p))
    }
}

impl Iterator for Near<'_> {
    type Item = PathEl;

    fn next(&mut self) -> Option<PathEl> {
        if let Some((curve, halvings)) = self.waiting.pop() {
            return Some(self.part(curve, halvings));
        }
        let el = *self.elements.next()?;
        let from = self.pen;
        let (drawn, end) = match el {
            PathEl::MoveTo(p) => {
                self.start = p;
                (el, p)
            }
            PathEl::LineTo(p) => (el, p),
            PathEl::QuadTo(c, p) => (self.part(PathSeg::Quad(QuadBez::new(from, c, p)), 0), p),
            PathEl::CurveTo(c1, c2, p) => {
                let curve = PathSeg::Cubic(CubicBez::new(from, c1, c2, p));
                (self.part(curve, 0), p)
            }
            PathEl::ClosePath => (el, self.start),
        };
        self.pen = end;
        Some(drawn)
    }
}

/// How far a chord may stray from its curve, in the space `at` maps onto the target: [`FLATNESS`]
/// over the most `at` stretches a length. `None` when `at` maps everything onto a point or is not
/// a number.
fn finest(at: Affine) -> Option<f64> {
    let [a, b, c, d, ..] = at.as_coeffs();
    let longest = 0.5 * (libm::hypot(a + d, b - c) + libm::hypot(a - d, b + c));
    let tolerance = FLATNESS / longest;
    (tolerance.is_finite() && tolerance > 0.0).then_some(tolerance)
}

/// How far the outline of a stroke of `path` may stray from it, in the space `at` maps onto the
/// target: as far as a chord ([`finest`]), or more for a path that reaches far past any target
/// ([`CHORDS`]).
pub(crate) fn tolerance(path: &BezPath, at: Affine) -> Option<f64> {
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
    let coarser = (reach / (CHORDS * CHORDS * FLATNESS)).max(1.0);
    finest(at)
        .map(|tolerance| tolerance * coarser)
        .filter(|tolerance| tolerance.is_finite())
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
    fn a_curve_as_large_as_a_page_is_cut_finely_and_an_immense_one_where_the_target_is() {
        assert!(chords(1e3) > chords(10.0));
        // Each halving leaves one chord past a side, at either end of the contour.
        let most = chords(1e3) + 2 * HALVINGS as usize;
        for radius in [1e6, 1e9, 1e14, 1e40, 1e155, 1e172, 1e300] {
            assert!(chords(radius) < most, "{radius}: {}", chords(radius));
        }
    }

    #[test]
    fn a_curve_squeezed_onto_a_pixel_is_cut_whole() {
        let mut path = BezPath::new();
        path.move_to((0.0, 0.0));
        path.quad_to((1e-6, 5e8), (0.0, 1e9));
        let at = Affine::new([1e6, 0.0, 0.0, 1e-9, 50.0, 50.0]);
        assert!(cut(&path, at, (100, 100)).elements().len() < 1000);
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
