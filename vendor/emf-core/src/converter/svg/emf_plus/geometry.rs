//! Coordinates of the EMF+ SVG player: the 2x3 matrices of MS-EMFPLUS
//! 2.2.2.47, device-space outlines, and the curve constructions the
//! drawing records name (ellipses, arcs, pies, cardinal splines, path
//! objects).
//!
//! Every outline is built in world space and then mapped through the
//! world-to-device matrix point by point, so the SVG carries device
//! coordinates and no `transform` attribute. A cubic Bezier is invariant
//! under affine maps, so mapping its control points is exact; an
//! ellipse is drawn as cubic quarter arcs, whose radial error is below
//! 0.03 percent of the radius.

use crate::{
    imports::*,
    parser::emf_plus::{
        PathPointType,
        objects::{
            EmfPlusPath, EmfPlusPathPointTypes, EmfPlusPointF, EmfPlusRectF,
            EmfPlusTransformMatrix,
        },
    },
};

/// A 2x3 affine matrix in the row-vector convention of MS-EMFPLUS
/// 2.2.2.47: `x' = m11 * x + m21 * y + dx`, `y' = m12 * x + m22 * y + dy`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Matrix {
    pub m11: f64,
    pub m12: f64,
    pub m21: f64,
    pub m22: f64,
    pub dx: f64,
    pub dy: f64,
}

impl Matrix {
    pub const IDENTITY: Self =
        Self { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, dx: 0.0, dy: 0.0 };

    pub fn scale(sx: f64, sy: f64) -> Self {
        Self { m11: sx, m22: sy, ..Self::IDENTITY }
    }

    pub fn translate(dx: f64, dy: f64) -> Self {
        Self { dx, dy, ..Self::IDENTITY }
    }

    /// A rotation by `degrees`, clockwise on a y-down device as GDI+
    /// rotates.
    pub fn rotate(degrees: f64) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();

        Self { m11: cos, m12: sin, m21: -sin, m22: cos, dx: 0.0, dy: 0.0 }
    }

    /// The matrix that applies `self` first and `next` after it.
    pub fn then(&self, next: &Self) -> Self {
        Self {
            m11: self.m11 * next.m11 + self.m12 * next.m21,
            m12: self.m11 * next.m12 + self.m12 * next.m22,
            m21: self.m21 * next.m11 + self.m22 * next.m21,
            m22: self.m21 * next.m12 + self.m22 * next.m22,
            dx: self.dx * next.m11 + self.dy * next.m21 + next.dx,
            dy: self.dx * next.m12 + self.dy * next.m22 + next.dy,
        }
    }

    pub fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.m11 * x + self.m21 * y + self.dx,
            self.m12 * x + self.m22 * y + self.dy,
        )
    }

    /// The linear part applied to a vector (no translation).
    pub fn apply_vector(&self, x: f64, y: f64) -> (f64, f64) {
        (self.m11 * x + self.m21 * y, self.m12 * x + self.m22 * y)
    }

    /// The factor by which the matrix scales a length on average: the
    /// square root of its determinant's magnitude.
    pub fn length_scale(&self) -> f64 {
        (self.m11 * self.m22 - self.m12 * self.m21).abs().sqrt()
    }

    pub fn is_finite(&self) -> bool {
        [self.m11, self.m12, self.m21, self.m22, self.dx, self.dy]
            .iter()
            .all(|v| v.is_finite())
    }

    /// The SVG `matrix(a b c d e f)` value of this matrix.
    pub fn to_svg(self) -> String {
        format!(
            "matrix({} {} {} {} {} {})",
            num(self.m11),
            num(self.m12),
            num(self.m21),
            num(self.m22),
            num(self.dx),
            num(self.dy),
        )
    }
}

impl From<&EmfPlusTransformMatrix> for Matrix {
    fn from(m: &EmfPlusTransformMatrix) -> Self {
        Self {
            m11: f64::from(m.m11),
            m12: f64::from(m.m12),
            m21: f64::from(m.m21),
            m22: f64::from(m.m22),
            dx: f64::from(m.dx),
            dy: f64::from(m.dy),
        }
    }
}

/// A number as written into SVG: rounded to a thousandth, without a
/// trailing `.0` or a negative zero.
pub(super) fn num(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;

    if rounded == 0.0 { String::from("0") } else { format!("{rounded}") }
}

/// A point in world or device space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }

    fn mul(self, factor: f64) -> Self {
        Self::new(self.x * factor, self.y * factor)
    }
}

impl From<&EmfPlusPointF> for Point {
    fn from(p: &EmfPlusPointF) -> Self {
        Self::new(f64::from(p.x), f64::from(p.y))
    }
}

/// One step of an outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Segment {
    Move(Point),
    Line(Point),
    Cubic(Point, Point, Point),
    Close,
}

/// An outline of one or more figures.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Outline {
    pub segments: Vec<Segment>,
}

impl Outline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn move_to(&mut self, p: Point) {
        self.segments.push(Segment::Move(p));
    }

    pub fn line_to(&mut self, p: Point) {
        self.segments.push(Segment::Line(p));
    }

    pub fn cubic_to(&mut self, c1: Point, c2: Point, p: Point) {
        self.segments.push(Segment::Cubic(c1, c2, p));
    }

    pub fn close(&mut self) {
        self.segments.push(Segment::Close);
    }

    /// A polyline or polygon through `points`.
    pub fn polyline(points: &[Point], closed: bool) -> Self {
        let mut outline = Self::new();

        if let Some((first, rest)) = points.split_first() {
            outline.move_to(*first);
            for p in rest {
                outline.line_to(*p);
            }
            if closed {
                outline.close();
            }
        }

        outline
    }

    /// The closed outline of a rectangle.
    pub fn rect(r: &EmfPlusRectF) -> Self {
        let (x, y) = (f64::from(r.x), f64::from(r.y));
        let (w, h) = (f64::from(r.width), f64::from(r.height));

        Self::polyline(
            &[
                Point::new(x, y),
                Point::new(x + w, y),
                Point::new(x + w, y + h),
                Point::new(x, y + h),
            ],
            true,
        )
    }

    /// The outline mapped through `m`.
    pub fn transform(&self, m: &Matrix) -> Self {
        let map = |p: Point| {
            let (x, y) = m.apply(p.x, p.y);
            Point::new(x, y)
        };

        Self {
            segments: self
                .segments
                .iter()
                .map(|s| match *s {
                    Segment::Move(p) => Segment::Move(map(p)),
                    Segment::Line(p) => Segment::Line(map(p)),
                    Segment::Cubic(a, b, c) => {
                        Segment::Cubic(map(a), map(b), map(c))
                    }
                    Segment::Close => Segment::Close,
                })
                .collect(),
        }
    }

    /// The SVG path data of the outline, or `None` when it is empty or
    /// any coordinate is not finite (a NaN in an attribute would make
    /// the whole document unreadable to an SVG reader).
    pub fn to_data(&self) -> Option<String> {
        if self.segments.is_empty() {
            return None;
        }

        let mut d = String::new();
        let mut push = |command: char, points: &[Point]| -> bool {
            if !d.is_empty() {
                d.push(' ');
            }
            d.push(command);
            for p in points {
                if !p.x.is_finite() || !p.y.is_finite() {
                    return false;
                }
                d.push_str(&format!(" {} {}", num(p.x), num(p.y)));
            }
            true
        };

        for segment in &self.segments {
            let ok = match segment {
                Segment::Move(p) => push('M', &[*p]),
                Segment::Line(p) => push('L', &[*p]),
                Segment::Cubic(a, b, c) => push('C', &[*a, *b, *c]),
                Segment::Close => push('Z', &[]),
            };
            if !ok {
                info!("EMF+ outline has a coordinate that is not finite");

                return None;
            }
        }

        Some(d)
    }
}

/// The point at `degrees` on the ellipse inscribed in `r`, measured as
/// GDI+ measures arc angles: the angle of the ray from the centre, not
/// the ellipse's parametric angle. Returns the parametric angle in
/// radians.
fn parametric_angle(rx: f64, ry: f64, degrees: f64) -> f64 {
    let theta = degrees.to_radians();
    let (sin, cos) = theta.sin_cos();
    let t = (rx * sin).atan2(ry * cos);

    // atan2 folds the angle into (-pi, pi]; keep it on the same turn as
    // the ray angle so that sweeps stay monotonic.
    let turns = ((theta - t) / core::f64::consts::TAU).round();

    t + turns * core::f64::consts::TAU
}

/// The elliptical arc inscribed in `r` from `start` sweeping `sweep`
/// degrees (positive clockwise on a y-down device), as cubic pieces of
/// at most 90 degrees. With `move_first` the arc starts a new figure;
/// otherwise it continues the current one with a line to its start.
pub(super) fn arc(
    outline: &mut Outline,
    r: &EmfPlusRectF,
    start: f64,
    sweep: f64,
    move_first: bool,
) {
    let rx = f64::from(r.width) / 2.0;
    let ry = f64::from(r.height) / 2.0;
    let cx = f64::from(r.x) + rx;
    let cy = f64::from(r.y) + ry;
    let sweep = sweep.clamp(-360.0, 360.0);

    let t0 = parametric_angle(rx, ry, start);
    let t1 = if sweep.abs() >= 360.0 {
        t0 + sweep.signum() * core::f64::consts::TAU
    } else {
        parametric_angle(rx, ry, start + sweep)
    };
    // Keep the parametric sweep on the same side and within a turn as
    // the requested sweep.
    let mut span = t1 - t0;
    if sweep > 0.0 && span < 0.0 {
        span += core::f64::consts::TAU;
    } else if sweep < 0.0 && span > 0.0 {
        span -= core::f64::consts::TAU;
    }

    let at = |t: f64| Point::new(cx + rx * t.cos(), cy + ry * t.sin());
    let first = at(t0);

    if move_first {
        outline.move_to(first);
    } else {
        outline.line_to(first);
    }

    if !span.is_finite() || span == 0.0 {
        return;
    }

    let pieces = (span.abs() / core::f64::consts::FRAC_PI_2).ceil().max(1.0);
    let step = span / pieces;
    let kappa = 4.0 / 3.0 * (step / 4.0).tan();

    let mut t = t0;
    for _ in 0..(pieces as usize) {
        let next = t + step;
        let (s0, c0) = t.sin_cos();
        let (s1, c1) = next.sin_cos();
        let p0 = Point::new(cx + rx * c0, cy + ry * s0);
        let p1 = Point::new(cx + rx * c1, cy + ry * s1);
        let ctrl1 = p0.add(Point::new(-rx * s0, ry * c0).mul(kappa));
        let ctrl2 = p1.sub(Point::new(-rx * s1, ry * c1).mul(kappa));
        outline.cubic_to(ctrl1, ctrl2, p1);
        t = next;
    }
}

/// The closed ellipse inscribed in `r`.
pub(super) fn ellipse(r: &EmfPlusRectF) -> Outline {
    let mut outline = Outline::new();
    arc(&mut outline, r, 0.0, 360.0, true);
    outline.close();

    outline
}

/// The closed pie wedge of the ellipse inscribed in `r`.
pub(super) fn pie(r: &EmfPlusRectF, start: f64, sweep: f64) -> Outline {
    let mut outline = Outline::new();
    let centre = Point::new(
        f64::from(r.x) + f64::from(r.width) / 2.0,
        f64::from(r.y) + f64::from(r.height) / 2.0,
    );
    outline.move_to(centre);
    arc(&mut outline, r, start, sweep, false);
    outline.close();

    outline
}

/// The cubic Bezier segments of the cardinal spline through `points`
/// with `tension` (MS-EMFPLUS 2.2.2.9 and the curve records).
///
/// The tangent at a point is `tension / 3` times the chord between its
/// neighbours, which makes tension 0.5 the Catmull-Rom spline and
/// tension 0 straight segments. An open curve takes its end points as
/// their own outer neighbours; a closed curve wraps around. The
/// segments from `first` covering `count` spans are returned.
pub(super) fn cardinal_spline(
    points: &[Point],
    tension: f64,
    closed: bool,
    first: usize,
    count: usize,
) -> Outline {
    let n = points.len();
    let mut outline = Outline::new();

    if n < 2 {
        return outline;
    }

    let spans = if closed { n } else { n - 1 };
    if first >= spans {
        return outline;
    }
    let last = first.saturating_add(count).min(spans);
    let factor = tension / 3.0;

    let get = |i: isize| -> Point {
        if closed {
            points[i.rem_euclid(n as isize) as usize]
        } else {
            points[i.clamp(0, n as isize - 1) as usize]
        }
    };

    outline.move_to(points[first]);
    for i in first..last {
        let i = i as isize;
        let (p0, p1, p2, p3) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        let c1 = p1.add(p2.sub(p0).mul(factor));
        let c2 = p2.sub(p3.sub(p1).mul(factor));
        outline.cubic_to(c1, c2, p2);
    }
    if closed && first == 0 && last == spans {
        outline.close();
    }

    outline
}

/// The cubic Bezier figure of DrawBeziers: a start point and then three
/// points per segment. Points left over after the last whole segment
/// are not drawn.
pub(super) fn beziers(points: &[Point]) -> Outline {
    let mut outline = Outline::new();

    if let Some((first, rest)) = points.split_first() {
        outline.move_to(*first);
        for chunk in rest.chunks_exact(3) {
            outline.cubic_to(chunk[0], chunk[1], chunk[2]);
        }
    }

    outline
}

/// The outline of an EmfPlusPath object (MS-EMFPLUS 2.2.1.6), in world
/// space: each point's type starts a figure, draws a line, or is one of
/// the three points of a cubic Bezier; the close flag ends a figure.
pub(super) fn path_outline(path: &EmfPlusPath) -> Outline {
    let points: Vec<Point> =
        path.path_points.as_points_f().iter().map(Point::from).collect();

    // (type, closes) per point, with RLE runs expanded and capped at the
    // number of points so a crafted run cannot allocate without bound.
    let mut types: Vec<(PathPointType, bool)> = Vec::new();
    match &path.path_point_types {
        EmfPlusPathPointTypes::Plain(v) => {
            for t in v.iter().take(points.len()) {
                types.push((t.point_type, t.closes_subpath()));
            }
        }
        EmfPlusPathPointTypes::Rle(v) => {
            'runs: for run in v {
                let point_type = if run.bezier {
                    PathPointType::PathPointTypeBezier
                } else {
                    run.point_type.point_type
                };
                for _ in 0..run.run_count {
                    if types.len() >= points.len() {
                        break 'runs;
                    }
                    types.push((point_type, run.point_type.closes_subpath()));
                }
            }
        }
    }

    let mut outline = Outline::new();
    let mut pending: Vec<Point> = Vec::new();
    let mut open = false;

    for (p, (point_type, closes)) in points.iter().zip(types) {
        match point_type {
            PathPointType::PathPointTypeStart => {
                pending.clear();
                outline.move_to(*p);
                open = true;
            }
            PathPointType::PathPointTypeLine => {
                pending.clear();
                if open {
                    outline.line_to(*p);
                } else {
                    outline.move_to(*p);
                    open = true;
                }
            }
            PathPointType::PathPointTypeBezier => {
                if !open {
                    outline.move_to(*p);
                    open = true;
                    continue;
                }
                pending.push(*p);
                if pending.len() == 3 {
                    outline.cubic_to(pending[0], pending[1], pending[2]);
                    pending.clear();
                }
            }
        }
        if closes && open && pending.is_empty() {
            outline.close();
            open = false;
        }
    }

    outline
}
