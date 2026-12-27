//! A shape's outline as closed polygons: what a bevel is inset from and an
//! extrusion swept along.
//!
//! The polygons come from the paths the geometry already drew, flattened,
//! rather than from a second statement of every preset's outline.

use typecore_draw::kurbo::{CubicBez, ParamCurve, ParamCurveDeriv, Point as CurvePoint, QuadBez};
use typecore_draw::{DrawError, Path, PathBuilder, PathEl, Point};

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

/// One closed outline, its points in order and without the closing
/// repeat.
pub type Polygon = Vec<(f64, f64)>;

/// Every closed outline `paths` draw. Open subpaths draw no face and are
/// left out; a path drawn several times (once filled, once stroked, or
/// under several fill modes) is read once.
pub fn polygons(paths: &[&Path]) -> Result<Vec<Polygon>, DrawError> {
    polygons_within(paths, TOLERANCE)
}

/// [`polygons`] with each curve flattened within `tolerance` px.
pub fn polygons_within(paths: &[&Path], tolerance: f64) -> Result<Vec<Polygon>, DrawError> {
    let mut lines = Vec::new();
    for path in paths {
        for line in path.flatten(tolerance)? {
            lines.push((
                line.points.iter().map(|p| (p.x, p.y)).collect(),
                line.closed,
            ));
        }
    }
    Ok(closed(lines))
}

/// Every closed outline `paths` draw, each curve flattened as `PowerPoint`
/// flattens it: from its start, steps whose chord strays
/// [`POWERPOINT_TOLERANCE`] from the curve at the radius where the step
/// starts, the last two equal where one more full step would overshoot
/// the curve's end. Straight lines keep their ends alone. A
/// `legacyWireframe` draws an edge from every one of these points.
pub fn powerpoint_polygons(paths: &[&Path]) -> Result<Vec<Polygon>, DrawError> {
    let mut lines: Vec<(Polygon, bool)> = Vec::new();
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
                    for p in march(&curve, &curve.deriv(), &curve.deriv().deriv()) {
                        push(&mut lines, start, p);
                    }
                    push(&mut lines, start, e);
                    pen = e;
                }
                PathEl::CubicTo(c1, c2, e) => {
                    let curve = CubicBez::new(kp(pen), kp(c1), kp(c2), kp(e));
                    for p in march(&curve, &curve.deriv(), &curve.deriv().deriv()) {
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
/// puts a vertex (see [`powerpoint_polygons`]).
fn march<C, D, E>(curve: &C, first: &D, second: &E) -> Vec<Point>
where
    C: ParamCurve,
    D: ParamCurve,
    E: ParamCurve,
{
    let mut out = Vec::new();
    let mut u = 0.0;
    // A curve of no length or no bend has no inner vertex; the guard on the
    // count keeps a degenerate curve from looping.
    while out.len() < 10_000 {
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
        if points.len() >= 3 && !out.contains(&points) {
            out.push(points);
        }
    }
    out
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
/// Subpaths that cross each other keep their own directions' sum.
pub fn even_odd(paths: &[&Path]) -> Result<Path, DrawError> {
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
    let shapes = subpaths
        .iter()
        .map(|els| {
            let polygon = polygons(&[&Path::new(els.clone())?])?
                .into_iter()
                .next()
                .unwrap_or_default();
            Ok(polygon)
        })
        .collect::<Result<Vec<Polygon>, DrawError>>()?;
    let mut out = Vec::new();
    for (k, els) in subpaths.iter().enumerate() {
        let polygon = &shapes[k];
        let depth = polygon.first().map_or(0, |&p| {
            shapes
                .iter()
                .enumerate()
                .filter(|&(j, other)| j != k && contains(other, p))
                .count()
        });
        let area = signed_area(polygon);
        let want_positive = depth % 2 == 0;
        if area != 0.0 && (area > 0.0) != want_positive {
            out.extend(reversed(els));
        } else {
            out.extend_from_slice(els);
        }
    }
    Path::new(out)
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
    use typecore_draw::kurbo::{Ellipse, Point, Shape as _};

    use super::*;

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
        let ellipse = Ellipse::new(Point::new(50.0, 20.0), (50.0, 20.0), 0.0).to_path(0.1);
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
        let solid = even_odd(&[&outer, &inner]).expect("combined");
        let polys = polygons(&[&solid]).expect("polygons");
        assert_eq!(polys.len(), 2);
        assert!(
            signed_area2(&polys[0]) * signed_area2(&polys[1]) < 0.0,
            "{polys:?}"
        );
    }
}
