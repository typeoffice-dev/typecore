//! Paths: moves, lines, quadratic and cubic curves, closes.
//!
//! A path carries no arcs. The model's geometry states elliptical arcs
//! (`typeslides-model`'s `PathCommand::ArcTo`), and `typeslides-render`
//! turns each into cubic curves once with [`PathBuilder::arc_to`]
//! ([`crate::curve`]), so no backend converts arcs itself and every
//! backend draws the same curve (PDF has no arc operator).

use crate::error::{DrawError, finite};
use crate::geom::{Affine, Point, Rect};

/// One element of a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathEl {
    /// Lift the pen and start a new subpath at the point.
    MoveTo(Point),
    /// A straight line from the pen to the point.
    LineTo(Point),
    /// A quadratic curve through a control point to an end point.
    QuadTo(Point, Point),
    /// A cubic curve through two control points to an end point.
    CubicTo(Point, Point, Point),
    /// A straight line back to the subpath's start, closing it.
    Close,
}

impl PathEl {
    /// Every point the element names, control points included, by value.
    fn each_point(&self) -> impl Iterator<Item = Point> + use<> {
        let (n, pts) = match *self {
            Self::MoveTo(p) | Self::LineTo(p) => (1, [p, p, p]),
            Self::QuadTo(c, e) => (2, [c, e, e]),
            Self::CubicTo(c1, c2, e) => (3, [c1, c2, e]),
            Self::Close => (0, [Point::default(); 3]),
        };
        pts.into_iter().take(n)
    }

    /// The element with every point mapped through `at`.
    #[must_use]
    pub fn transformed(self, at: Affine) -> Self {
        match self {
            Self::MoveTo(p) => Self::MoveTo(at.apply(p)),
            Self::LineTo(p) => Self::LineTo(at.apply(p)),
            Self::QuadTo(c, e) => Self::QuadTo(at.apply(c), at.apply(e)),
            Self::CubicTo(c1, c2, e) => Self::CubicTo(at.apply(c1), at.apply(c2), at.apply(e)),
            Self::Close => Self::Close,
        }
    }
}

/// A path: one or more subpaths, each starting with a move.
///
/// Invariants, checked by [`Path::new`]: at least one element, the first
/// a [`PathEl::MoveTo`], and every coordinate finite. An element after a
/// [`PathEl::Close`] that is not a move continues from the closed subpath's
/// start, as SVG and PDF both state.
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    els: Vec<PathEl>,
}

impl Path {
    /// The path of `els`.
    ///
    /// # Errors
    ///
    /// [`DrawError::EmptyPath`], [`DrawError::PathStartsWithoutMove`] or
    /// [`DrawError::NotFinite`] when an invariant does not hold.
    pub fn new(els: Vec<PathEl>) -> Result<Self, DrawError> {
        match els.first() {
            None => return Err(DrawError::EmptyPath),
            Some(PathEl::MoveTo(_)) => {}
            Some(_) => return Err(DrawError::PathStartsWithoutMove),
        }
        if !els
            .iter()
            .flat_map(PathEl::each_point)
            .all(Point::is_finite)
        {
            return Err(DrawError::NotFinite("a path point"));
        }
        Ok(Self { els })
    }

    /// The closed rectangle `rect`, clockwise from its top-left corner.
    ///
    /// # Errors
    ///
    /// [`DrawError::NotFinite`] when a field of `rect` is not finite.
    pub fn rect(rect: Rect) -> Result<Self, DrawError> {
        finite(rect.x, "a rectangle's x")?;
        finite(rect.y, "a rectangle's y")?;
        finite(rect.width, "a rectangle's width")?;
        finite(rect.height, "a rectangle's height")?;
        let [tl, tr, br, bl] = rect.corners();
        Self::new(vec![
            PathEl::MoveTo(tl),
            PathEl::LineTo(tr),
            PathEl::LineTo(br),
            PathEl::LineTo(bl),
            PathEl::Close,
        ])
    }

    /// The path's elements, in order.
    #[must_use]
    pub fn elements(&self) -> &[PathEl] {
        &self.els
    }

    /// The box holding every point the path names, control points
    /// included. It holds the drawn outline and may be larger than it.
    #[must_use]
    pub fn control_bounds(&self) -> Rect {
        // A path holds at least its first move, so there is a point.
        Rect::covering(self.els.iter().flat_map(PathEl::each_point)).unwrap_or_default()
    }

    /// The path with every point mapped through `at`.
    #[must_use]
    pub fn transformed(&self, at: Affine) -> Self {
        Self {
            els: self.els.iter().map(|el| el.transformed(at)).collect(),
        }
    }
}

/// Builds a [`Path`] element by element.
#[derive(Clone, Debug, Default)]
pub struct PathBuilder {
    els: Vec<PathEl>,
    /// Where the last subpath started.
    start: Option<Point>,
    /// Where the pen is ([`Self::pen`]).
    pen: Option<Point>,
}

impl PathBuilder {
    /// An empty builder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Start a subpath at `x`, `y`.
    pub fn move_to(&mut self, x: f64, y: f64) -> &mut Self {
        let to = Point::new(x, y);
        self.start = Some(to);
        self.add(PathEl::MoveTo(to), Some(to))
    }

    /// A line to `x`, `y`.
    pub fn line_to(&mut self, x: f64, y: f64) -> &mut Self {
        let to = Point::new(x, y);
        self.add(PathEl::LineTo(to), Some(to))
    }

    /// A quadratic curve through `c` to `end`.
    pub fn quad_to(&mut self, c: Point, end: Point) -> &mut Self {
        self.add(PathEl::QuadTo(c, end), Some(end))
    }

    /// A cubic curve through `c1` and `c2` to `end`.
    pub fn cubic_to(&mut self, c1: Point, c2: Point, end: Point) -> &mut Self {
        self.add(PathEl::CubicTo(c1, c2, end), Some(end))
    }

    /// Close the current subpath.
    pub fn close(&mut self) -> &mut Self {
        self.add(PathEl::Close, self.start)
    }

    /// One element more, which leaves the pen at `pen`.
    fn add(&mut self, el: PathEl, pen: Option<Point>) -> &mut Self {
        self.els.push(el);
        self.pen = pen;
        self
    }

    /// Where the pen is: the last element's end point, or the start of
    /// the subpath a close returned to; `None` before the first element.
    pub(crate) fn pen(&self) -> Option<Point> {
        self.pen
    }

    /// The path built.
    ///
    /// # Errors
    ///
    /// The errors of [`Path::new`].
    pub fn finish(&self) -> Result<Path, DrawError> {
        Path::new(self.els.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pen is where the last element left it, whatever stands before.
    #[test]
    fn the_pen_stands_where_the_last_element_ends() {
        let at = |x: f64, y: f64| Some(Point::new(x, y));
        let mut b = PathBuilder::new();
        assert_eq!(b.pen(), None);
        assert_eq!(b.close().pen(), None);
        assert_eq!(b.move_to(1.0, 2.0).pen(), at(1.0, 2.0));
        assert_eq!(b.line_to(3.0, 4.0).pen(), at(3.0, 4.0));
        let c = Point::new(9.0, 9.0);
        assert_eq!(b.quad_to(c, Point::new(5.0, 6.0)).pen(), at(5.0, 6.0));
        assert_eq!(b.cubic_to(c, c, Point::new(7.0, 8.0)).pen(), at(7.0, 8.0));
        assert_eq!(b.close().pen(), at(1.0, 2.0));
        assert_eq!(b.move_to(0.0, 0.0).close().pen(), at(0.0, 0.0));
    }

    #[test]
    fn a_path_starts_with_a_move() {
        assert_eq!(Path::new(Vec::new()), Err(DrawError::EmptyPath));
        assert_eq!(
            Path::new(vec![PathEl::LineTo(Point::new(1.0, 1.0))]),
            Err(DrawError::PathStartsWithoutMove)
        );
        assert_eq!(
            Path::new(vec![PathEl::Close]),
            Err(DrawError::PathStartsWithoutMove)
        );
        assert!(Path::new(vec![PathEl::MoveTo(Point::new(0.0, 0.0))]).is_ok());
    }

    #[test]
    fn every_point_of_every_element_is_checked_for_finiteness() {
        // A NaN in the second control point of a cubic, the last place a
        // check that reads only end points would look.
        let bad = PathBuilder::new()
            .move_to(0.0, 0.0)
            .cubic_to(
                Point::new(1.0, 1.0),
                Point::new(f64::NAN, 2.0),
                Point::new(3.0, 3.0),
            )
            .finish();
        assert_eq!(bad, Err(DrawError::NotFinite("a path point")));
        let quad_control = PathBuilder::new()
            .move_to(0.0, 0.0)
            .quad_to(Point::new(f64::INFINITY, 0.0), Point::new(1.0, 1.0))
            .finish();
        assert!(quad_control.is_err());
    }

    #[test]
    fn control_bounds_count_control_points() {
        let path = PathBuilder::new()
            .move_to(0.0, 0.0)
            .quad_to(Point::new(5.0, -10.0), Point::new(10.0, 0.0))
            .finish()
            .expect("valid");
        assert_eq!(path.control_bounds(), Rect::new(0.0, -10.0, 10.0, 10.0));
    }

    #[test]
    fn a_rect_path_closes_its_four_corners_clockwise() {
        let path = Path::rect(Rect::new(1.0, 2.0, 3.0, 4.0)).expect("valid");
        assert_eq!(
            path.elements(),
            &[
                PathEl::MoveTo(Point::new(1.0, 2.0)),
                PathEl::LineTo(Point::new(4.0, 2.0)),
                PathEl::LineTo(Point::new(4.0, 6.0)),
                PathEl::LineTo(Point::new(1.0, 6.0)),
                PathEl::Close,
            ]
        );
    }

    #[test]
    fn transforming_maps_every_point_and_keeps_closes() {
        let path = Path::rect(Rect::new(0.0, 0.0, 1.0, 1.0)).expect("valid");
        let moved = path.transformed(Affine::translate(10.0, 0.0));
        assert_eq!(moved.control_bounds(), Rect::new(10.0, 0.0, 1.0, 1.0));
        assert_eq!(moved.elements().last(), Some(&PathEl::Close));
    }
}
