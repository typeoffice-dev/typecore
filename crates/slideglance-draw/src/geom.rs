//! Points, rectangles and the 2-D affine map every item is placed with.
//!
//! Coordinates are CSS pixels (96 per inch), y downwards, as the slide is
//! drawn.

/// A point in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    /// Distance from the left, in px.
    pub x: f64,
    /// Distance from the top, in px.
    pub y: f64,
}

impl Point {
    /// The point at `x`, `y`.
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// True when both coordinates are finite numbers.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// An axis-aligned rectangle in pixels: its top-left corner and its size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// The left edge, in px.
    pub x: f64,
    /// The top edge, in px.
    pub y: f64,
    /// The width, in px.
    pub width: f64,
    /// The height, in px.
    pub height: f64,
}

impl Rect {
    /// The rectangle at `x`, `y`, `width` by `height`.
    #[must_use]
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// The right edge, in px.
    #[must_use]
    pub fn right(self) -> f64 {
        self.x + self.width
    }

    /// The bottom edge, in px.
    #[must_use]
    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    /// True when every field is finite and neither side is negative.
    #[must_use]
    pub fn is_valid(self) -> bool {
        [self.x, self.y, self.width, self.height]
            .iter()
            .all(|v| v.is_finite())
            && self.width >= 0.0
            && self.height >= 0.0
    }

    /// True when the rectangle is valid and covers some area.
    #[must_use]
    pub fn has_area(self) -> bool {
        self.is_valid() && self.width > 0.0 && self.height > 0.0
    }

    /// The smallest rectangle holding every point of `points`; `None` for
    /// no points.
    #[must_use]
    pub fn covering(points: impl IntoIterator<Item = Point>) -> Option<Self> {
        let mut it = points.into_iter();
        let first = it.next()?;
        let (mut left, mut top, mut right, mut bottom) = (first.x, first.y, first.x, first.y);
        for p in it {
            left = left.min(p.x);
            top = top.min(p.y);
            right = right.max(p.x);
            bottom = bottom.max(p.y);
        }
        Some(Self::new(left, top, right - left, bottom - top))
    }

    /// The smallest rectangle holding both.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        let left = self.x.min(other.x);
        let top = self.y.min(other.y);
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Self::new(left, top, right - left, bottom - top)
    }

    /// True when `other` lies wholly inside this rectangle, edges included.
    #[must_use]
    pub fn contains_rect(self, other: Self) -> bool {
        other.x >= self.x
            && other.y >= self.y
            && other.right() <= self.right()
            && other.bottom() <= self.bottom()
    }

    /// The four corners, clockwise from the top-left.
    #[must_use]
    pub fn corners(self) -> [Point; 4] {
        [
            Point::new(self.x, self.y),
            Point::new(self.right(), self.y),
            Point::new(self.right(), self.bottom()),
            Point::new(self.x, self.bottom()),
        ]
    }
}

/// A 2-D affine map, as an SVG `transform` states one.
///
/// Columns as SVG states them: `[a c e; b d f]`, so a point `(x, y)` maps to
/// `(a x + c y + e, b x + d y + f)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

impl Default for Affine {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Affine {
    /// The map that moves nothing.
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    /// The map SVG writes as `matrix(a b c d e f)`.
    #[must_use]
    pub const fn new(matrix: [f64; 6]) -> Self {
        let [a, b, c, d, e, f] = matrix;
        Self { a, b, c, d, e, f }
    }

    /// The six numbers of the SVG `matrix(a b c d e f)` this map is.
    #[must_use]
    pub fn matrix(self) -> [f64; 6] {
        [self.a, self.b, self.c, self.d, self.e, self.f]
    }

    /// A move by `x`, `y`.
    #[must_use]
    pub fn translate(x: f64, y: f64) -> Self {
        Self {
            e: x,
            f: y,
            ..Self::IDENTITY
        }
    }

    /// A stretch by `x` along x and `y` along y.
    #[must_use]
    pub fn scale(x: f64, y: f64) -> Self {
        Self {
            a: x,
            d: y,
            ..Self::IDENTITY
        }
    }

    /// SVG's `skewX(degrees)`.
    #[must_use]
    pub fn skew_x(degrees: f64) -> Self {
        Self {
            c: libm::tan(degrees.to_radians()),
            ..Self::IDENTITY
        }
    }

    /// SVG's `skewY(degrees)`.
    #[must_use]
    pub fn skew_y(degrees: f64) -> Self {
        Self {
            b: libm::tan(degrees.to_radians()),
            ..Self::IDENTITY
        }
    }

    /// SVG's `rotate(degrees cx cy)`: a clockwise turn (y downwards) about
    /// `cx`, `cy`.
    #[must_use]
    pub fn rotate(degrees: f64, cx: f64, cy: f64) -> Self {
        let (sin, cos) = libm::sincos(degrees.to_radians());
        Self::translate(cx, cy)
            .then(Self {
                a: cos,
                b: sin,
                c: -sin,
                d: cos,
                e: 0.0,
                f: 0.0,
            })
            .then(Self::translate(-cx, -cy))
    }

    /// `self` then `next`: the map SVG writes as `self next`, with `next`
    /// applied in the space `self` establishes.
    #[must_use]
    pub fn then(self, next: Self) -> Self {
        Self {
            a: self.a * next.a + self.c * next.b,
            b: self.b * next.a + self.d * next.b,
            c: self.a * next.c + self.c * next.d,
            d: self.b * next.c + self.d * next.d,
            e: self.a * next.e + self.c * next.f + self.e,
            f: self.b * next.e + self.d * next.f + self.f,
        }
    }

    /// Where `p` lands.
    #[must_use]
    pub fn apply(self, p: Point) -> Point {
        Point::new(
            self.a * p.x + self.c * p.y + self.e,
            self.b * p.x + self.d * p.y + self.f,
        )
    }

    /// The map undoing this one, or `None` when this one collapses the
    /// plane onto a line (a zero extent in a group's scale).
    #[must_use]
    pub fn inverse(self) -> Option<Self> {
        let det = self.a * self.d - self.b * self.c;
        if det == 0.0 || !det.is_finite() {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Self {
            a,
            b,
            c,
            d,
            e: -(a * self.e + c * self.f),
            f: -(b * self.e + d * self.f),
        })
    }

    /// True when every term is finite.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.matrix().iter().all(|v| v.is_finite())
    }

    /// True when the map keeps a rectangle's edges horizontal and vertical:
    /// no rotation but a quarter turn, no skew.
    #[must_use]
    pub fn is_axis_aligned(self) -> bool {
        const EPS: f64 = 1e-9;
        (self.b.abs() < EPS && self.c.abs() < EPS) || (self.a.abs() < EPS && self.d.abs() < EPS)
    }

    /// How far the map stretches a unit step along its input's x and y
    /// axes: the lengths of the images of the two unit vectors.
    #[must_use]
    pub fn axis_scales(self) -> (f64, f64) {
        (libm::hypot(self.a, self.b), libm::hypot(self.c, self.d))
    }

    /// The axis-aligned box covering `rect` mapped through this.
    #[must_use]
    pub fn covering(self, rect: Rect) -> Rect {
        let corners = rect.corners().map(|p| self.apply(p));
        // Four corners always give a box.
        Rect::covering(corners).unwrap_or(rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Point, b: Point) -> bool {
        (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9
    }

    #[test]
    fn inverse_undoes_a_turned_scaled_move() {
        let at = Affine::translate(30.0, 40.0)
            .then(Affine::rotate(30.0, 10.0, 5.0))
            .then(Affine::scale(2.0, -0.5));
        let back = at.inverse().expect("an invertible map");
        let p = back.then(at).apply(Point::new(7.0, -3.0));
        assert!(close(p, Point::new(7.0, -3.0)), "{p:?}");
        assert_eq!(Affine::scale(0.0, 1.0).inverse(), None);
    }

    #[test]
    fn then_applies_the_second_map_inside_the_first() {
        // Scale, then move by 10 in the scaled space: the move is doubled.
        let at = Affine::scale(2.0, 2.0).then(Affine::translate(10.0, 0.0));
        assert!(close(at.apply(Point::new(0.0, 0.0)), Point::new(20.0, 0.0)));
        // The other order moves first and scales the moved point.
        let ta = Affine::translate(10.0, 0.0).then(Affine::scale(2.0, 2.0));
        assert!(close(ta.apply(Point::new(1.0, 0.0)), Point::new(12.0, 0.0)));
    }

    #[test]
    fn a_quarter_turn_turns_clockwise_on_a_y_down_page() {
        let p = Affine::rotate(90.0, 0.0, 0.0).apply(Point::new(1.0, 0.0));
        assert!(close(p, Point::new(0.0, 1.0)), "{p:?}");
        assert!(Affine::rotate(90.0, 0.0, 0.0).is_axis_aligned());
        assert!(!Affine::rotate(30.0, 0.0, 0.0).is_axis_aligned());
    }

    #[test]
    fn a_quarter_turn_takes_down_to_the_left_about_any_centre() {
        // The y axis points down the page, so a clockwise turn takes a step down to a
        // step left. A point on the x axis never reads the second column of the map.
        let p = Affine::rotate(90.0, 0.0, 0.0).apply(Point::new(0.0, 1.0));
        assert!(close(p, Point::new(-1.0, 0.0)), "{p:?}");
        let p = Affine::rotate(90.0, 5.0, 5.0).apply(Point::new(5.0, 6.0));
        assert!(close(p, Point::new(4.0, 5.0)), "{p:?}");
    }

    #[test]
    fn a_rect_with_a_negative_height_is_not_valid() {
        assert!(!Rect::new(0.0, 0.0, 1.0, -5.0).is_valid());
        assert!(!Rect::new(0.0, 0.0, 1.0, -5.0).has_area());
        assert!(Rect::new(0.0, 0.0, 1.0, 0.0).is_valid());
    }

    #[test]
    fn a_rect_is_valid_only_with_finite_fields_and_no_negative_side() {
        assert!(Rect::new(0.0, 0.0, 0.0, 5.0).is_valid());
        assert!(!Rect::new(0.0, 0.0, 0.0, 5.0).has_area());
        assert!(!Rect::new(0.0, 0.0, -1.0, 5.0).is_valid());
        assert!(!Rect::new(f64::NAN, 0.0, 1.0, 5.0).is_valid());
    }

    #[test]
    fn the_covering_box_of_a_turned_square_holds_its_corners() {
        let turned = Affine::rotate(45.0, 5.0, 5.0).covering(Rect::new(0.0, 0.0, 10.0, 10.0));
        let half_diagonal = 50f64.sqrt();
        assert!(
            (turned.width - 2.0 * half_diagonal).abs() < 1e-9,
            "{turned:?}"
        );
        assert!(
            (turned.x - (5.0 - half_diagonal)).abs() < 1e-9,
            "{turned:?}"
        );
        assert_eq!(Rect::covering(Vec::<Point>::new()), None);
    }
}
