//! Geometry on paths: elliptical arcs as cubic curves, paths flattened into
//! polylines, and the outline a stroke covers, computed with `kurbo`.
//!
//! `slideglance-render` needs all three while it builds items: the model's
//! geometry states SVG endpoint arcs, a compound line's bands and a 3D
//! extrusion's faces are built from flattened outlines, and a band is the
//! area between two stroke outlines. They live here, beside [`Path`], so
//! the conversion between a display list path and `kurbo`'s is written once,
//! and the raster backend, whose `vello_cpu` draws `kurbo` paths, uses the
//! same one.

use core::f64::consts::PI;

use kurbo::{Arc, BezPath, Cap, Join, SvgArc, Vec2};

use crate::error::{DrawError, positive};
use crate::geom::Point;
use crate::path::{Path, PathBuilder, PathEl};
use crate::style::{LineCap, LineJoin, Stroke};

/// How far an arc's cubic curves may stray from the ellipse, as a fraction
/// of its larger radius. A ten-thousandth keeps the error under a tenth of
/// a pixel on an ellipse a thousand pixels across at any zoom the slide is
/// drawn at, and splits a whole ellipse into five curves.
const ARC_TOLERANCE: f64 = 1e-4;

/// One subpath of a flattened path: its points in order, and whether it
/// closes back to its first point.
#[derive(Clone, Debug, PartialEq)]
pub struct Polyline {
    /// The points, the subpath's start first.
    pub points: Vec<Point>,
    /// True when the subpath ends with a close.
    pub closed: bool,
}

impl PathBuilder {
    /// An elliptical arc from the pen to `end`, as SVG's `A` command
    /// states it: radii `rx` and `ry`, the ellipse's x axis turned
    /// `x_rotation` degrees, and the flags choosing one of the four arcs
    /// through both points. The arc is added as cubic curves.
    ///
    /// SVG's rules for an arc that cannot be drawn as asked apply: a zero
    /// radius draws a line to `end`, an end at the pen draws nothing, and
    /// radii too small to reach `end` are scaled up until they do. With no
    /// pen yet the arc is a line, which [`PathBuilder::finish`] refuses
    /// as a path not starting with a move.
    pub fn arc_to(
        &mut self,
        radii: (f64, f64),
        x_rotation: f64,
        large_arc: bool,
        sweep: bool,
        end: Point,
    ) -> &mut Self {
        let Some(pen) = self.pen() else {
            return self.line_to(end.x, end.y);
        };
        let svg = SvgArc {
            from: to_kurbo_point(pen),
            to: to_kurbo_point(end),
            radii: Vec2::new(radii.0, radii.1),
            x_rotation: x_rotation * PI / 180.0,
            large_arc,
            sweep,
        };
        match Arc::from_svg_arc(&svg) {
            Some(arc) => {
                let tolerance = arc.radii.x.max(arc.radii.y) * ARC_TOLERANCE;
                arc.to_cubic_beziers(tolerance, |c1, c2, e| {
                    self.cubic_to(
                        from_kurbo_point(c1),
                        from_kurbo_point(c2),
                        from_kurbo_point(e),
                    );
                });
                self
            }
            None if pen == end => self,
            None => self.line_to(end.x, end.y),
        }
    }
}

impl Path {
    /// The path as `kurbo` states it, for a caller computing on curves
    /// (the raster backend's `vello_cpu`).
    #[must_use]
    pub fn to_kurbo(&self) -> BezPath {
        let mut out = BezPath::new();
        for el in self.elements() {
            match *el {
                PathEl::MoveTo(p) => out.move_to(to_kurbo_point(p)),
                PathEl::LineTo(p) => out.line_to(to_kurbo_point(p)),
                PathEl::QuadTo(c, e) => out.quad_to(to_kurbo_point(c), to_kurbo_point(e)),
                PathEl::CubicTo(c1, c2, e) => {
                    out.curve_to(to_kurbo_point(c1), to_kurbo_point(c2), to_kurbo_point(e));
                }
                PathEl::Close => out.close_path(),
            }
        }
        out
    }

    /// The path `kurbo` states.
    ///
    /// # Errors
    ///
    /// The errors of [`Path::new`]: a `kurbo` path may be empty, start
    /// without a move, or hold a coordinate that is not finite.
    pub fn from_kurbo(path: &BezPath) -> Result<Self, DrawError> {
        Self::new(
            path.elements()
                .iter()
                .map(|el| from_kurbo_el(*el))
                .collect(),
        )
    }

    /// The path as polylines, every curve replaced by straight pieces that
    /// stray from it by at most `tolerance` px, one polyline per subpath.
    ///
    /// # Errors
    ///
    /// [`DrawError::NotPositive`] or [`DrawError::NotFinite`] when
    /// `tolerance` is not a length above zero.
    pub fn flatten(&self, tolerance: f64) -> Result<Vec<Polyline>, DrawError> {
        positive(tolerance, "a flattening tolerance")?;
        let mut out: Vec<Polyline> = Vec::new();
        kurbo::flatten(self.to_kurbo(), tolerance, |el| match el {
            kurbo::PathEl::MoveTo(p) => out.push(Polyline {
                points: vec![from_kurbo_point(p)],
                closed: false,
            }),
            kurbo::PathEl::LineTo(p) => {
                if let Some(line) = out.last_mut() {
                    line.points.push(from_kurbo_point(p));
                }
            }
            kurbo::PathEl::ClosePath => {
                if let Some(line) = out.last_mut() {
                    line.closed = true;
                }
            }
            // `flatten` emits moves, lines and closes only.
            kurbo::PathEl::QuadTo(..) | kurbo::PathEl::CurveTo(..) => {}
        });
        Ok(out)
    }

    /// The area `stroke` covers when it draws this path, as a path filled
    /// with the non-zero rule: its width, caps, joins, miter limit and
    /// dashes applied, curves kept within `tolerance` px of the exact
    /// outline. Half the width either side of the path is the path's
    /// offset outward and inward, which a compound line's bands and a 3D
    /// contour are built from.
    ///
    /// # Errors
    ///
    /// [`DrawError::NotPositive`] or [`DrawError::NotFinite`] when
    /// `tolerance` is not a length above zero, and [`DrawError::EmptyPath`]
    /// when the stroke covers nothing (a path of a single point with butt
    /// caps).
    pub fn stroke_outline(&self, stroke: &Stroke, tolerance: f64) -> Result<Self, DrawError> {
        positive(tolerance, "a stroke tolerance")?;
        let cap = match stroke.cap {
            LineCap::Butt => Cap::Butt,
            LineCap::Round => Cap::Round,
            LineCap::Square => Cap::Square,
        };
        let join = match stroke.join {
            LineJoin::Miter => Join::Miter,
            LineJoin::Round => Join::Round,
            LineJoin::Bevel => Join::Bevel,
        };
        let mut style = kurbo::Stroke::new(stroke.width())
            .with_caps(cap)
            .with_join(join)
            .with_miter_limit(stroke.miter_limit());
        if let Some(dash) = &stroke.dash {
            // kurbo turns dash and gap in turn whatever the list's length,
            // so an odd list repeats with dash and gap swapped, as SVG
            // reads it.
            style = style.with_dashes(dash.offset(), dash.lengths());
        }
        let outline = kurbo::stroke(
            self.to_kurbo(),
            &style,
            &kurbo::StrokeOpts::default(),
            tolerance,
        );
        Self::from_kurbo(&outline)
    }
}

fn to_kurbo_point(p: Point) -> kurbo::Point {
    kurbo::Point::new(p.x, p.y)
}

fn from_kurbo_point(p: kurbo::Point) -> Point {
    Point::new(p.x, p.y)
}

fn from_kurbo_el(el: kurbo::PathEl) -> PathEl {
    match el {
        kurbo::PathEl::MoveTo(p) => PathEl::MoveTo(from_kurbo_point(p)),
        kurbo::PathEl::LineTo(p) => PathEl::LineTo(from_kurbo_point(p)),
        kurbo::PathEl::QuadTo(c, e) => PathEl::QuadTo(from_kurbo_point(c), from_kurbo_point(e)),
        kurbo::PathEl::CurveTo(c1, c2, e) => PathEl::CubicTo(
            from_kurbo_point(c1),
            from_kurbo_point(c2),
            from_kurbo_point(e),
        ),
        kurbo::PathEl::ClosePath => PathEl::Close,
    }
}

#[cfg(test)]
mod tests {
    use slideglance_color::{ResolvedColor, Rgb};

    use super::*;
    use crate::geom::Rect;
    use crate::paint::Paint;
    use crate::style::Dash;

    /// Points along every curve of `path` (the cubics' midpoints and ends),
    /// for checking where a curve lies without flattening it.
    fn samples(path: &Path) -> Vec<Point> {
        let mut out = Vec::new();
        let mut pen = Point::default();
        let mut start = Point::default();
        for el in path.elements() {
            match *el {
                PathEl::MoveTo(p) => {
                    out.push(p);
                    pen = p;
                    start = p;
                }
                PathEl::LineTo(p) => {
                    out.push(p);
                    pen = p;
                }
                PathEl::CubicTo(c1, c2, e) => {
                    let mid = |a: f64, b: f64, c: f64, d: f64| (a + 3.0 * b + 3.0 * c + d) / 8.0;
                    out.push(Point::new(
                        mid(pen.x, c1.x, c2.x, e.x),
                        mid(pen.y, c1.y, c2.y, e.y),
                    ));
                    out.push(e);
                    pen = e;
                }
                PathEl::QuadTo(_, e) => {
                    out.push(e);
                    pen = e;
                }
                PathEl::Close => pen = start,
            }
        }
        out
    }

    fn distance(a: Point, b: Point) -> f64 {
        libm::hypot(a.x - b.x, a.y - b.y)
    }

    fn all_at(points: &[Point], centre: Point, radius: f64, within: f64) -> bool {
        points
            .iter()
            .all(|p| (distance(*p, centre) - radius).abs() <= within)
    }

    fn arc(radii: (f64, f64), rotation: f64, large: bool, sweep: bool, end: Point) -> Path {
        PathBuilder::new()
            .move_to(10.0, 0.0)
            .arc_to(radii, rotation, large, sweep, end)
            .finish()
            .expect("valid")
    }

    #[test]
    fn an_arc_lies_on_its_circle_and_the_flags_pick_the_centre() {
        let end = Point::new(0.0, 10.0);
        // From (10, 0) to (0, 10) a circle of radius 10 has two centres:
        // the origin and (10, 10). The sweep flag picks one, the large-arc
        // flag the other with it.
        let small_cw = arc((10.0, 10.0), 0.0, false, true, end);
        let small_ccw = arc((10.0, 10.0), 0.0, false, false, end);
        let large_cw = arc((10.0, 10.0), 0.0, true, true, end);
        let origin = Point::new(0.0, 0.0);
        let corner = Point::new(10.0, 10.0);
        assert!(all_at(&samples(&small_cw), origin, 10.0, 1e-3));
        assert!(all_at(&samples(&small_ccw), corner, 10.0, 1e-3));
        assert!(all_at(&samples(&large_cw), corner, 10.0, 1e-3));
        assert!(!all_at(&samples(&small_cw), corner, 10.0, 1e-3));
        // Every arc ends where it was asked to.
        for path in [&small_cw, &small_ccw, &large_cw] {
            let last = samples(path).last().copied().expect("points");
            assert!(distance(last, end) < 1e-9, "{last:?}");
        }
        // A large arc goes three quarters round, so it takes more curves.
        assert!(large_cw.elements().len() > small_cw.elements().len());
    }

    #[test]
    fn an_arc_turns_its_ellipse_by_degrees() {
        // An ellipse 20 by 10 turned a quarter turn stands 10 wide and 20
        // tall: from (10, 0), a half arc to (10, 40) has its centre at
        // (10, 20) and reaches 10 px to the side of it at its middle.
        let path = PathBuilder::new()
            .move_to(10.0, 0.0)
            .arc_to((20.0, 10.0), 90.0, false, true, Point::new(10.0, 40.0))
            .finish()
            .expect("valid");
        let bounds = path.control_bounds();
        let widest = samples(&path)
            .iter()
            .map(|p| (p.x - 10.0).abs())
            .fold(0.0, f64::max);
        assert!((widest - 10.0).abs() < 1e-3, "{widest} {bounds:?}");
    }

    #[test]
    fn an_arc_that_cannot_be_drawn_as_asked_follows_svg() {
        // Radii too small to reach the end grow until they do: a half
        // circle of radius 5 between points 10 apart.
        let grown = PathBuilder::new()
            .move_to(0.0, 0.0)
            .arc_to((1.0, 1.0), 0.0, false, true, Point::new(10.0, 0.0))
            .finish()
            .expect("valid");
        assert!(all_at(&samples(&grown), Point::new(5.0, 0.0), 5.0, 1e-3));
        // A zero radius is a line, an end at the pen is nothing.
        let line = arc((0.0, 5.0), 0.0, false, true, Point::new(0.0, 10.0));
        assert_eq!(
            line.elements(),
            &[
                PathEl::MoveTo(Point::new(10.0, 0.0)),
                PathEl::LineTo(Point::new(0.0, 10.0))
            ]
        );
        let nothing = arc((5.0, 5.0), 0.0, false, true, Point::new(10.0, 0.0));
        assert_eq!(nothing.elements().len(), 1);
        // With no pen there is nothing to start from.
        let unstarted = PathBuilder::new()
            .arc_to((5.0, 5.0), 0.0, false, true, Point::new(1.0, 1.0))
            .finish();
        assert_eq!(unstarted, Err(DrawError::PathStartsWithoutMove));
    }

    #[test]
    fn an_arc_after_a_close_starts_where_the_subpath_started() {
        // After the close the pen is back at (0, 0), not at (10, 10), so a
        // half circle to (0, 20) is centred on (0, 10).
        let path = PathBuilder::new()
            .move_to(0.0, 0.0)
            .line_to(10.0, 0.0)
            .line_to(10.0, 10.0)
            .close()
            .arc_to((10.0, 10.0), 0.0, false, true, Point::new(0.0, 20.0))
            .finish()
            .expect("valid");
        let arc_points: Vec<Point> = samples(&path).into_iter().skip(3).collect();
        assert!(all_at(&arc_points, Point::new(0.0, 10.0), 10.0, 1e-3));
    }

    #[test]
    fn a_path_goes_to_kurbo_and_back_unchanged() {
        let path = PathBuilder::new()
            .move_to(0.0, 0.0)
            .line_to(10.0, 0.0)
            .quad_to(Point::new(15.0, 5.0), Point::new(10.0, 10.0))
            .cubic_to(
                Point::new(8.0, 12.0),
                Point::new(2.0, 12.0),
                Point::new(0.0, 10.0),
            )
            .close()
            .finish()
            .expect("valid");
        assert_eq!(Path::from_kurbo(&path.to_kurbo()), Ok(path));
        assert_eq!(Path::from_kurbo(&BezPath::new()), Err(DrawError::EmptyPath));
    }

    #[test]
    fn a_flattened_circle_stays_within_the_tolerance_of_it() {
        let circle = PathBuilder::new()
            .move_to(20.0, 10.0)
            .arc_to((10.0, 10.0), 0.0, false, true, Point::new(0.0, 10.0))
            .arc_to((10.0, 10.0), 0.0, false, true, Point::new(20.0, 10.0))
            .close()
            .move_to(100.0, 100.0)
            .line_to(110.0, 100.0)
            .finish()
            .expect("valid");
        let lines = circle.flatten(0.01).expect("valid");
        assert_eq!(lines.len(), 2, "one polyline per subpath");
        let ring = &lines[0];
        assert!(ring.closed);
        assert!(ring.points.len() > 16, "{} points", ring.points.len());
        // The vertices lie on the circle; the chords between them stray
        // inward by at most the tolerance.
        assert!(all_at(&ring.points, Point::new(10.0, 10.0), 10.0, 1e-3));
        for pair in ring.points.windows(2) {
            let mid = Point::new((pair[0].x + pair[1].x) / 2.0, (pair[0].y + pair[1].y) / 2.0);
            assert!(10.0 - distance(mid, Point::new(10.0, 10.0)) <= 0.0101);
        }
        assert_eq!(
            lines[1],
            Polyline {
                points: vec![Point::new(100.0, 100.0), Point::new(110.0, 100.0)],
                closed: false
            }
        );
        assert!(circle.flatten(0.0).is_err());
        assert!(circle.flatten(f64::NAN).is_err());
    }

    fn line(length: f64) -> Path {
        PathBuilder::new()
            .move_to(0.0, 0.0)
            .line_to(length, 0.0)
            .finish()
            .expect("valid")
    }

    fn pen(width: f64) -> Stroke {
        Stroke::new(
            Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0))),
            width,
        )
        .expect("valid")
    }

    fn subpaths(path: &Path) -> usize {
        path.elements()
            .iter()
            .filter(|el| matches!(el, PathEl::MoveTo(_)))
            .count()
    }

    #[test]
    fn a_stroke_outline_covers_half_the_width_either_side_and_its_caps() {
        let butt = line(100.0).stroke_outline(&pen(10.0), 0.01).expect("valid");
        assert_eq!(butt.control_bounds(), Rect::new(0.0, -5.0, 100.0, 10.0));
        let mut square = pen(10.0);
        square.cap = LineCap::Square;
        let capped = line(100.0).stroke_outline(&square, 0.01).expect("valid");
        assert_eq!(capped.control_bounds(), Rect::new(-5.0, -5.0, 110.0, 10.0));
        assert!(line(100.0).stroke_outline(&pen(10.0), 0.0).is_err());
        let dot = Path::new(vec![PathEl::MoveTo(Point::new(1.0, 1.0))]).expect("valid");
        assert_eq!(
            dot.stroke_outline(&pen(10.0), 0.01),
            Err(DrawError::EmptyPath)
        );
    }

    #[test]
    fn a_dashed_stroke_outline_repeats_an_odd_pattern_as_svg_does() {
        // SVG reads 10 5 5 as 10 5 5 10 5 5: along 60 px the dashes are
        // 0-10, 15-20, 30-35, 40-50 and 55-60.
        let mut dashed = pen(2.0);
        dashed.dash = Some(Dash::new(vec![10.0, 5.0, 5.0], 0.0).expect("valid"));
        let outline = line(60.0).stroke_outline(&dashed, 0.01).expect("valid");
        assert_eq!(subpaths(&outline), 5);
        let mut even = pen(2.0);
        even.dash = Some(Dash::new(vec![10.0, 10.0], 0.0).expect("valid"));
        let outline = line(100.0).stroke_outline(&even, 0.01).expect("valid");
        assert_eq!(subpaths(&outline), 5);
    }
}
