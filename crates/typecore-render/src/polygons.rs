//! A shape's outline as closed polygons: what a bevel is inset from and an
//! extrusion swept along.
//!
//! The polygons come from the paths the geometry already drew, flattened,
//! rather than from a second statement of every preset's outline.

use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use typecore_draw::kurbo::{
    BezPath, CubicBez, ParamCurve, ParamCurveDeriv, Point as CurvePoint, QuadBez, Rect as CurveBox,
    Shape as _,
};
use typecore_draw::{DrawError, Path, PathBuilder, PathEl, Point, Polyline};
use typecore_model::geometry::combined;

use crate::page_work::PageWork;

/// How far a flattened curve may stray from the curve, in px.
pub const TOLERANCE: f64 = 0.25;

/// How far `PowerPoint` lets a flattened curve stray from the curve, in
/// px: 0.03 pt, an eighth of a pixel of its 300 ppi image. Read from the
/// edges a `legacyWireframe` draws at every point of a curve: 4.67, 2.70
/// and 1.91 degrees apart around discs 1, 3 and 6 in across, as the
/// square root of the radius predicts, with the last two of each quarter
/// halved (80, 136 and 192 edges), and on a 4 by 2 in ellipse 2.33
/// degrees apart at its narrow ends and 3.31 across its flat sides.
const POWERPOINT_TOLERANCE: f64 = 0.04;

/// The most points inside one curve [`powerpoint_polygons`] puts, several
/// times what a curve as large as a page takes, and inside the curves of
/// all its paths.
const MOST_IN_A_CURVE: usize = 1_024;
const MOST_INNER: usize = 1 << 18;

/// The most lines the paths of one outline are cut into together, as many as the planes the
/// solids of a page have.
const OUTLINE_LINES: usize = 1 << 19;

/// The steps a line takes to be cut and kept, a step the time a corner takes to be looked at.
const STEPS_A_LINE: u64 = 16;

/// The steps a line or a curve takes to be fitted among the others where outlines are cut at their
/// crossings, and those a pair of them that may cross takes besides.
const STEPS_A_SIDE: u64 = 1 << 11;
const STEPS_A_CROSSING: u64 = 1 << 12;

/// What cutting the paths of one outline into lines, looking which of them lies in which and
/// cutting them at their crossings may still take.
#[derive(Clone, Copy, Debug)]
pub struct Cutting {
    steps: PageWork,
    lines: usize,
}

impl Cutting {
    /// All of `steps`, and the lines of one outline.
    pub const fn new(steps: u64) -> Self {
        Self {
            steps: PageWork::new(steps),
            lines: OUTLINE_LINES,
        }
    }

    /// The steps left.
    pub fn left(&self) -> u64 {
        self.steps.left()
    }

    /// `path` cut into lines within `tolerance` px; `None` where that takes more than is left.
    fn lines(&mut self, path: &Path, tolerance: f64) -> Result<Option<Vec<Polyline>>, DrawError> {
        let most = usize::try_from(self.left() / STEPS_A_LINE).unwrap_or(usize::MAX);
        let Some(lines) = path.flatten_within(tolerance, most.min(self.lines))? else {
            return Ok(None);
        };
        let points = lines.iter().map(|line| line.points.len()).sum::<usize>();
        self.lines = self.lines.saturating_sub(points);
        self.steps.take(points as u64 * STEPS_A_LINE);
        Ok(Some(lines))
    }

    /// Takes `times` times looking which of `polygons` lies in which: whether that was left.
    pub(crate) fn look(&mut self, polygons: &[Polygon], times: u64) -> bool {
        self.steps.take(looks(polygons).saturating_mul(times))
    }

    /// The outline of a part of what `paths` cover ([`combined`]); `None` for a coordinate that is
    /// not finite, or where cutting the paths at their crossings takes more than is left.
    pub(crate) fn combined(
        &mut self,
        paths: &[BezPath],
        covers: impl Fn(&dyn Fn(usize) -> i32) -> bool,
    ) -> Option<BezPath> {
        self.cross(paths).then(|| combined(paths, covers)).flatten()
    }

    /// Takes what cutting `paths` at their crossings takes: whether it was left. No more pairs of
    /// their lines and curves cross than have boxes that meet.
    fn cross(&mut self, paths: &[BezPath]) -> bool {
        let mut boxes: Vec<CurveBox> = Vec::new();
        for path in paths {
            let sides = path.segments().count() as u64;
            if !path.is_finite() || !self.steps.take(sides.saturating_mul(STEPS_A_SIDE)) {
                return false;
            }
            boxes.extend(path.segments().map(|side| side.bounding_box()));
        }
        boxes.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        for (index, at) in boxes.iter().enumerate() {
            let beside = boxes[index + 1..].iter().take_while(|b| b.x0 <= at.x1);
            for other in beside {
                let meets = other.y0 <= at.y1 && at.y0 <= other.y1;
                if !self.steps.take(if meets { STEPS_A_CROSSING } else { 1 }) {
                    return false;
                }
            }
        }
        true
    }
}

/// One closed outline, its points in order and without the closing
/// repeat.
pub type Polygon = Vec<(f64, f64)>;

/// The steps of looking, for each of `polygons`, which of the others lies around it.
pub(crate) fn looks(polygons: &[Polygon]) -> u64 {
    let corners = polygons.iter().map(|p| p.len() as u64).sum::<u64>();
    corners.saturating_mul(polygons.len() as u64)
}

/// Every closed outline `paths` draw. Open subpaths draw no face and are
/// left out; a path drawn several times (once filled, once stroked, or
/// under several fill modes) is read once. `None` where cutting them into lines takes more than
/// `cutting` has left.
pub fn polygons(paths: &[&Path], cutting: &mut Cutting) -> Result<Option<Vec<Polygon>>, DrawError> {
    polygons_within(paths, TOLERANCE, cutting)
}

/// [`polygons`] with each curve flattened within `tolerance` px.
pub fn polygons_within(
    paths: &[&Path],
    tolerance: f64,
    cutting: &mut Cutting,
) -> Result<Option<Vec<Polygon>>, DrawError> {
    let mut lines = Vec::new();
    for path in paths {
        let Some(cut) = cutting.lines(path, tolerance)? else {
            return Ok(None);
        };
        for line in cut {
            lines.push((
                line.points.iter().map(|p| (p.x, p.y)).collect(),
                line.closed,
            ));
        }
    }
    Ok(Some(closed(lines)))
}

/// Every closed outline `paths` draw, each curve flattened as `PowerPoint`
/// flattens it: from its start, steps whose chord strays
/// [`POWERPOINT_TOLERANCE`] from the curve at the radius where the step
/// starts, the last two equal where one more full step would overshoot
/// the curve's end. Straight lines keep their ends alone. A
/// `legacyWireframe` draws an edge from every one of these points. The curves
/// after the first [`MOST_INNER`] points inside curves are lines.
pub fn powerpoint_polygons(paths: &[&Path]) -> Result<Vec<Polygon>, DrawError> {
    let mut lines: Vec<(Polygon, bool)> = Vec::new();
    let mut left = MOST_INNER;
    for path in paths {
        let mut pen = Point::default();
        let mut start = Point::default();
        for el in path.elements() {
            match *el {
                PathEl::MoveTo(p) => {
                    lines.push((vec![(p.x, p.y)], false));
                    (pen, start) = (p, p);
                }
                PathEl::LineTo(p) => {
                    push(&mut lines, start, p);
                    pen = p;
                }
                PathEl::QuadTo(c, e) => {
                    let curve = QuadBez::new(kp(pen), kp(c), kp(e));
                    let inner = march(&curve, &curve.deriv(), &curve.deriv().deriv(), left);
                    left -= inner.len();
                    for p in inner {
                        push(&mut lines, start, p);
                    }
                    push(&mut lines, start, e);
                    pen = e;
                }
                PathEl::CubicTo(c1, c2, e) => {
                    let curve = CubicBez::new(kp(pen), kp(c1), kp(c2), kp(e));
                    let inner = march(&curve, &curve.deriv(), &curve.deriv().deriv(), left);
                    left -= inner.len();
                    for p in inner {
                        push(&mut lines, start, p);
                    }
                    push(&mut lines, start, e);
                    pen = e;
                }
                PathEl::Close => {
                    if let Some(line) = lines.last_mut() {
                        line.1 = true;
                    }
                    pen = start;
                }
            }
        }
    }
    Ok(closed(lines))
}

fn kp(p: Point) -> CurvePoint {
    CurvePoint::new(p.x, p.y)
}

/// Adds `p` to the subpath being drawn, starting one at `start` when an
/// element follows a close.
fn push(lines: &mut Vec<(Polygon, bool)>, start: Point, p: Point) {
    match lines.last_mut() {
        Some((points, false)) => points.push((p.x, p.y)),
        _ => lines.push((vec![(start.x, start.y), (p.x, p.y)], false)),
    }
}

/// The points strictly inside `curve` where `PowerPoint`'s flattening
/// puts a vertex (see [`powerpoint_polygons`]), `most` at the most.
fn march<C, D, E>(curve: &C, first: &D, second: &E, most: usize) -> Vec<Point>
where
    C: ParamCurve,
    D: ParamCurve,
    E: ParamCurve,
{
    let mut out = Vec::new();
    let mut u = 0.0;
    // A curve of no length or no bend has no inner vertex. The count bounds a
    // degenerate or an immense one.
    while out.len() < most.min(MOST_IN_A_CURVE) {
        let v = first.eval(u).to_vec2();
        let a = second.eval(u).to_vec2();
        let speed = v.hypot();
        let bend = v.cross(a).abs();
        if speed <= 1e-9 || bend <= 1e-12 {
            break;
        }
        let radius = speed * speed * speed / bend;
        let du = (8.0 * POWERPOINT_TOLERANCE * radius).sqrt() / speed;
        if u + du >= 1.0 {
            break;
        }
        if u + 2.0 * du > 1.0 {
            let p = curve.eval(f64::midpoint(u, 1.0));
            out.push(Point::new(p.x, p.y));
            break;
        }
        u += du;
        let p = curve.eval(u);
        out.push(Point::new(p.x, p.y));
    }
    out
}

/// The closed polylines of `lines` as polygons: a subpath that returned
/// to its start without a close (an ellipse's arcs end that way) still
/// bounds a face; repeated points and polygons are dropped.
fn closed(lines: Vec<(Polygon, bool)>) -> Vec<Polygon> {
    let mut out: Vec<Polygon> = Vec::new();
    // The polygons kept, by a hash of their points.
    let mut kept: HashMap<u64, Vec<usize>> = HashMap::new();
    for (mut points, closed) in lines {
        if !closed && !returns_to_start(&points) {
            continue;
        }
        points.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9);
        // A curve's last point lands on the start only to within rounding:
        // kept, it is an edge of no length whose direction is noise, and a
        // bevel inset along it spikes across the face.
        if points.len() > 1 && returns_to_start(&points) {
            points.pop();
        }
        if points.len() < 3 {
            continue;
        }
        let same = kept.entry(points_hash(&points)).or_default();
        if !same.iter().any(|&at| out[at] == points) {
            same.push(out.len());
            out.push(points);
        }
    }
    out
}

/// A hash equal for points that are equal: 0 and -0 are one coordinate.
fn points_hash(points: &[(f64, f64)]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for (x, y) in points {
        ((x + 0.0).to_bits(), (y + 0.0).to_bits()).hash(&mut hasher);
    }
    hasher.finish()
}

fn returns_to_start(points: &[(f64, f64)]) -> bool {
    match (points.first(), points.last()) {
        (Some(a), Some(b)) if points.len() > 3 => {
            (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6
        }
        _ => false,
    }
}

/// `polygons` as one path of closed subpaths; `None` where none has a point.
pub fn path_of<'a>(
    polygons: impl IntoIterator<Item = &'a Polygon>,
) -> Result<Option<Path>, DrawError> {
    let mut builder = PathBuilder::new();
    let mut any = false;
    for poly in polygons {
        for (k, &(x, y)) in poly.iter().enumerate() {
            if k == 0 {
                builder.move_to(x, y);
            } else {
                builder.line_to(x, y);
            }
        }
        if !poly.is_empty() {
            builder.close();
            any = true;
        }
    }
    if any {
        builder.finish().map(Some)
    } else {
        Ok(None)
    }
}

/// Twice the signed area of a polygon: positive when its points run
/// clockwise on the page (`y` down).
pub fn signed_area2(poly: &[(f64, f64)]) -> f64 {
    let mut sum = 0.0;
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        sum += a.0 * b.1 - b.0 * a.1;
    }
    sum
}

/// `paths` combined into one path whose nonzero fill is their even-odd
/// fill: each closed subpath turned to run against the one it lies in, so
/// a subpath inside another cuts a hole and one inside that fills again.
/// Subpaths that cross each other keep their own directions' sum. `None` where finding which lies
/// in which takes more than `cutting` has left: the corners of every subpath around the start of
/// another are looked at, so the work goes with the subpaths times the corners.
pub fn even_odd(paths: &[&Path], cutting: &mut Cutting) -> Result<Option<Path>, DrawError> {
    let mut subpaths: Vec<Vec<PathEl>> = Vec::new();
    for path in paths {
        for el in path.elements() {
            if matches!(el, PathEl::MoveTo(_)) || subpaths.is_empty() {
                subpaths.push(Vec::new());
            }
            if let Some(last) = subpaths.last_mut() {
                last.push(*el);
            }
        }
    }
    let mut shapes: Vec<Polygon> = Vec::with_capacity(subpaths.len());
    for els in &subpaths {
        let Some(polygons) = polygons(&[&Path::new(els.clone())?], cutting)? else {
            return Ok(None);
        };
        shapes.push(polygons.into_iter().next().unwrap_or_default());
    }
    let reaches: Vec<Reach> = shapes.iter().map(|polygon| Reach::of(polygon)).collect();
    let mut out = Vec::new();
    for (k, els) in subpaths.iter().enumerate() {
        let polygon = &shapes[k];
        let mut depth = 0;
        if let Some(&start) = polygon.first() {
            if !cutting.steps.take(shapes.len() as u64) {
                return Ok(None);
            }
            for (j, other) in shapes.iter().enumerate() {
                if j == k || !reaches[j].holds(start) {
                    continue;
                }
                if !cutting.steps.take(other.len() as u64) {
                    return Ok(None);
                }
                depth += usize::from(contains(other, start));
            }
        }
        let area = signed_area(polygon);
        let want_positive = depth % 2 == 0;
        if area != 0.0 && (area > 0.0) != want_positive {
            out.extend(reversed(els));
        } else {
            out.extend_from_slice(els);
        }
    }
    Path::new(out).map(Some)
}

/// The box a polygon reaches over, its edges among it.
struct Reach {
    low: (f64, f64),
    high: (f64, f64),
}

impl Reach {
    fn of(polygon: &[(f64, f64)]) -> Self {
        let nothing = Self {
            low: (f64::INFINITY, f64::INFINITY),
            high: (f64::NEG_INFINITY, f64::NEG_INFINITY),
        };
        polygon.iter().fold(nothing, |all, p| Self {
            low: (all.low.0.min(p.0), all.low.1.min(p.1)),
            high: (all.high.0.max(p.0), all.high.1.max(p.1)),
        })
    }

    fn holds(&self, (x, y): (f64, f64)) -> bool {
        (self.low.0..=self.high.0).contains(&x) && (self.low.1..=self.high.1).contains(&y)
    }
}

fn signed_area(polygon: &Polygon) -> f64 {
    let n = polygon.len();
    (0..n)
        .map(|i| {
            let (a, b) = (polygon[i], polygon[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum::<f64>()
        / 2.0
}

/// Whether the point lies inside `polygon`, by the even-odd rule.
pub fn contains(polygon: &Polygon, (x, y): (f64, f64)) -> bool {
    let n = polygon.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + n - 1) % n]);
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    inside
}

/// One subpath run backwards, from its last point to its first, closed if
/// it was.
fn reversed(els: &[PathEl]) -> Vec<PathEl> {
    let closed = matches!(els.last(), Some(PathEl::Close));
    let mut points = Vec::new();
    let mut segments: Vec<PathEl> = Vec::new();
    let mut pen = Point::default();
    for el in els {
        match *el {
            PathEl::MoveTo(p) => {
                pen = p;
                points.push(p);
            }
            PathEl::LineTo(p) => {
                segments.push(PathEl::LineTo(pen));
                pen = p;
                points.push(p);
            }
            PathEl::QuadTo(c, p) => {
                segments.push(PathEl::QuadTo(c, pen));
                pen = p;
                points.push(p);
            }
            PathEl::CubicTo(c1, c2, p) => {
                segments.push(PathEl::CubicTo(c2, c1, pen));
                pen = p;
                points.push(p);
            }
            PathEl::Close => {}
        }
    }
    let Some(&end) = points.last() else {
        return els.to_vec();
    };
    let mut out = vec![PathEl::MoveTo(end)];
    out.extend(segments.into_iter().rev());
    if closed {
        out.push(PathEl::Close);
    }
    out
}

#[cfg(test)]
mod tests {
    use typecore_draw::kurbo::Ellipse;

    use super::*;

    /// The polygons of `paths`, whatever they take.
    fn polygons(paths: &[&Path]) -> Result<Vec<Polygon>, DrawError> {
        let cut = super::polygons(paths, &mut Cutting::new(u64::MAX))?;
        Ok(cut.expect("few enough lines"))
    }

    fn path(build: impl FnOnce(&mut PathBuilder)) -> Path {
        let mut b = PathBuilder::new();
        build(&mut b);
        b.finish().expect("a path")
    }

    #[test]
    fn a_rect_reads_as_its_four_corners() {
        let rect = path(|b| {
            b.move_to(2.0, 3.0)
                .line_to(12.0, 3.0)
                .line_to(12.0, 23.0)
                .line_to(2.0, 23.0)
                .close();
        });
        let polys = polygons(&[&rect]).expect("polygons");
        assert_eq!(polys.len(), 1);
        assert_eq!(polys[0].len(), 4, "{polys:?}");
        assert!(polys[0].contains(&(12.0, 23.0)));
    }

    #[test]
    fn an_ellipse_reads_as_a_ring_of_points_on_it() {
        let ellipse = Ellipse::new((50.0, 20.0), (50.0, 20.0), 0.0).to_path(0.1);
        let ellipse = Path::from_kurbo(&ellipse).expect("a path");
        let polys = polygons(&[&ellipse]).expect("polygons");
        assert_eq!(polys.len(), 1);
        assert!(polys[0].len() > 16);
        for &(x, y) in &polys[0] {
            let (u, v) = ((x - 50.0) / 50.0, (y - 20.0) / 20.0);
            let r = u * u + v * v;
            assert!((r - 1.0).abs() < 0.03, "({x}, {y})");
        }
    }

    #[test]
    fn a_path_keeps_its_closed_subpaths_and_drops_the_open_ones() {
        let p = path(|b| {
            b.move_to(0.0, 0.0)
                .line_to(10.0, 0.0)
                .line_to(10.0, 10.0)
                .close()
                .move_to(20.0, 0.0)
                .line_to(30.0, 0.0);
        });
        let polys = polygons(&[&p]).expect("polygons");
        assert_eq!(polys.len(), 1);
        assert_eq!(polys[0].len(), 3);
    }

    #[test]
    fn a_path_drawn_twice_is_read_once() {
        let p = path(|b| {
            b.move_to(0.0, 0.0)
                .line_to(10.0, 0.0)
                .line_to(10.0, 10.0)
                .close();
        });
        let polys = polygons(&[&p, &p]).expect("polygons");
        assert_eq!(polys.len(), 1);
    }

    #[test]
    fn a_triangle_drawn_clockwise_on_the_slide_has_a_positive_area() {
        let p = path(|b| {
            b.move_to(0.0, 0.0)
                .line_to(10.0, 0.0)
                .line_to(5.0, 8.0)
                .close();
        });
        let polys = polygons(&[&p]).expect("polygons");
        assert_eq!(polys, vec![vec![(0.0, 0.0), (10.0, 0.0), (5.0, 8.0)]]);
        assert!(signed_area2(&polys[0]) > 0.0, "clockwise on a y-down slide");
    }

    #[test]
    fn a_path_inside_another_cuts_a_hole_whichever_way_it_runs() {
        // A rectangle and a triangle inside it, both drawn clockwise: the
        // nonzero fill of the combined path leaves the triangle empty.
        let mut b = PathBuilder::new();
        b.move_to(0.0, 0.0)
            .line_to(100.0, 0.0)
            .line_to(100.0, 60.0)
            .line_to(0.0, 60.0)
            .close();
        let outer = b.finish().expect("a path");
        let mut b = PathBuilder::new();
        b.move_to(25.0, 15.0)
            .line_to(75.0, 15.0)
            .line_to(75.0, 45.0)
            .close();
        let inner = b.finish().expect("a path");
        let solid = even_odd(&[&outer, &inner], &mut Cutting::new(1 << 10))
            .expect("combined")
            .expect("few enough steps");
        let polys = polygons(&[&solid]).expect("polygons");
        assert_eq!(polys.len(), 2);
        assert!(
            signed_area2(&polys[0]) * signed_area2(&polys[1]) < 0.0,
            "{polys:?}"
        );
    }

    /// `count` triangles in rows of a hundred, none in another.
    fn triangles(count: usize) -> Path {
        path(|b| {
            for i in 0..count {
                let (x, y) = ((i % 100) as f64 * 10.0, (i / 100) as f64 * 10.0);
                b.move_to(x, y)
                    .line_to(x + 5.0, y)
                    .line_to(x, y + 5.0)
                    .close();
            }
        })
    }

    /// The steps [`even_odd`] takes over `path`; `None` where a million are too few.
    fn steps(paths: &[&Path]) -> Option<u64> {
        let mut cutting = Cutting::new(1 << 20);
        let combined = even_odd(paths, &mut cutting).expect("no error");
        combined.map(|_| (1 << 20) - cutting.left())
    }

    /// Subpaths apart from one another are told apart by their boxes; the corners of one are
    /// looked at for each that starts within its box, and past the steps none is.
    #[test]
    fn subpaths_are_looked_at_within_the_steps_there_are() {
        let small = triangles(400);
        let lines = 400 * 3 * STEPS_A_LINE;
        assert_eq!(steps(&[&small]), Some(lines + 400 * 400));
        // One outline of 1,600 corners around them all, its start in none of them.
        let around = path(|b| {
            b.move_to(-10.0, -10.0);
            for i in 1..1_599 {
                b.line_to(-10.0 + f64::from(i), if i % 2 == 0 { -10.0 } else { -11.0 });
            }
            b.line_to(1_600.0, 100.0).line_to(-10.0, 100.0).close();
        });
        let corners = 1_600 + 1;
        assert_eq!(
            steps(&[&around, &small]),
            Some(lines + corners * STEPS_A_LINE + 401 * 401 + 400 * corners)
        );
        assert_eq!(steps(&[&around, &triangles(2_000)]), None);
    }

    /// The paths of one outline share its lines: a hundred paths of as many curves as one may
    /// have are not cut one after another.
    #[test]
    fn the_paths_of_an_outline_are_cut_into_lines_together() {
        let r = 1e9;
        let at = Point::new;
        let wave = path(|b| {
            b.move_to(0.0, 0.0);
            for _ in 0..500 {
                b.quad_to(at(r, r), at(2.0 * r, 0.0))
                    .quad_to(at(r, -r), at(0.0, 0.0));
            }
            b.close();
        });
        let mut cutting = Cutting::new(u64::MAX);
        let one = super::polygons(&[&wave], &mut cutting).expect("no error");
        let lines = one.expect("one is few enough")[0].len();
        assert!(lines > OUTLINE_LINES / 100);
        assert!(cutting.lines < OUTLINE_LINES - lines / 2);
        let many = vec![&wave; 100];
        let mut cutting = Cutting::new(u64::MAX);
        assert_eq!(super::polygons(&many, &mut cutting), Ok(None));
    }
}
