//! A glyph outline bent through a warp's map: every straight edge and curve
//! cut into pieces short enough to bend with the warp before its points are
//! mapped (SlideGlance 1's `warp_outline` of `text/warp_path.rs`).

use slideglance_draw::{DrawError, Path, PathBuilder, Point};
use slideglance_font::OutlineCommand;

/// The longest straight piece of an unwarped outline, in pixels. A straight
/// edge bends under the warp, so it is cut into pieces this long before its
/// ends are mapped.
const MAX_PIECE_PX: f64 = 3.0;

/// The most warped points a text body is cut into. The pieces grow with the
/// font size and the count of glyphs, both the deck's, so past this many
/// each stretch is mapped whole: the drawing stays linear in the glyphs' own
/// outlines rather than 64 times that.
pub(crate) const MAX_WARP_POINTS: usize = 200_000;

/// How many pieces a stretch `length` pixels long is cut into, with `drawn`
/// points already warped in the body.
fn pieces(length: f64, drawn: usize) -> usize {
    if drawn >= MAX_WARP_POINTS {
        return 1;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (length / MAX_PIECE_PX).ceil().clamp(1.0, 64.0) as usize;
    n
}

/// `outline` mapped through `map`, every point it lands on added to
/// `points`; `None` for an outline with nothing to draw.
pub(crate) fn bend(
    outline: &[OutlineCommand],
    map: &dyn Fn(f64, f64) -> (f64, f64),
    points: &mut Vec<(f64, f64)>,
) -> Result<Option<Path>, DrawError> {
    if outline.is_empty() {
        return Ok(None);
    }
    let mut b = PathBuilder::new();
    let put = |x: f64, y: f64, points: &mut Vec<(f64, f64)>| {
        let (mx, my) = map(x, y);
        points.push((mx, my));
        Point::new(mx, my)
    };
    let mut cur = (0.0, 0.0);
    for command in outline {
        match *command {
            OutlineCommand::MoveTo(x, y) => {
                let p = put(x, y, points);
                b.move_to(p.x, p.y);
                cur = (x, y);
            }
            OutlineCommand::LineTo(x, y) => {
                let n = pieces(libm::hypot(x - cur.0, y - cur.1), points.len());
                for i in 1..=n {
                    let t = i as f64 / n as f64;
                    let p = put(cur.0 + (x - cur.0) * t, cur.1 + (y - cur.1) * t, points);
                    b.line_to(p.x, p.y);
                }
                cur = (x, y);
            }
            OutlineCommand::QuadTo(cx, cy, x, y) => {
                let n = pieces(
                    libm::hypot(cx - cur.0, cy - cur.1) + libm::hypot(x - cx, y - cy),
                    points.len(),
                );
                let s = cur;
                for i in 0..n {
                    let (t0, t1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
                    let (c, e) = quad_piece(s, (cx, cy), (x, y), t0, t1);
                    let c = put(c.0, c.1, points);
                    let e = put(e.0, e.1, points);
                    b.quad_to(c, e);
                }
                cur = (x, y);
            }
            OutlineCommand::CubicTo(ax, ay, bx, by, x, y) => {
                let n = pieces(
                    libm::hypot(ax - cur.0, ay - cur.1)
                        + libm::hypot(bx - ax, by - ay)
                        + libm::hypot(x - bx, y - by),
                    points.len(),
                );
                let s = cur;
                for i in 0..n {
                    let (t0, t1) = (i as f64 / n as f64, (i + 1) as f64 / n as f64);
                    let (c1, c2, e) = cubic_piece(s, (ax, ay), (bx, by), (x, y), t0, t1);
                    let c1 = put(c1.0, c1.1, points);
                    let c2 = put(c2.0, c2.1, points);
                    let e = put(e.0, e.1, points);
                    b.cubic_to(c1, c2, e);
                }
                cur = (x, y);
            }
            OutlineCommand::Close => {
                b.close();
            }
        }
    }
    b.finish().map(Some)
}

/// The control and end points of the part of a quadratic Bézier from `t0`
/// to `t1`.
fn quad_piece(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    t0: f64,
    t1: f64,
) -> ((f64, f64), (f64, f64)) {
    let at = |t: f64| {
        let mt = 1.0 - t;
        (
            mt * mt * p0.0 + 2.0 * mt * t * p1.0 + t * t * p2.0,
            mt * mt * p0.1 + 2.0 * mt * t * p1.1 + t * t * p2.1,
        )
    };
    let deriv = |t: f64| {
        (
            2.0 * ((1.0 - t) * (p1.0 - p0.0) + t * (p2.0 - p1.0)),
            2.0 * ((1.0 - t) * (p1.1 - p0.1) + t * (p2.1 - p1.1)),
        )
    };
    let start = at(t0);
    let d0 = deriv(t0);
    let h = (t1 - t0) / 2.0;
    ((start.0 + d0.0 * h, start.1 + d0.1 * h), at(t1))
}

/// The two control points and the end of the part of a cubic Bézier from
/// `t0` to `t1`.
fn cubic_piece(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    t0: f64,
    t1: f64,
) -> ((f64, f64), (f64, f64), (f64, f64)) {
    let at = |t: f64| {
        let mt = 1.0 - t;
        let (a, b, c, d) = (mt * mt * mt, 3.0 * mt * mt * t, 3.0 * mt * t * t, t * t * t);
        (
            a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
            a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
        )
    };
    let deriv = |t: f64| {
        let mt = 1.0 - t;
        (
            3.0 * (mt * mt * (p1.0 - p0.0) + 2.0 * mt * t * (p2.0 - p1.0) + t * t * (p3.0 - p2.0)),
            3.0 * (mt * mt * (p1.1 - p0.1) + 2.0 * mt * t * (p2.1 - p1.1) + t * t * (p3.1 - p2.1)),
        )
    };
    let (s, e) = (at(t0), at(t1));
    let (d0, d1) = (deriv(t0), deriv(t1));
    let h = (t1 - t0) / 3.0;
    (
        (s.0 + d0.0 * h, s.1 + d0.1 * h),
        (e.0 - d1.0 * h, e.1 - d1.1 * h),
        e,
    )
}
