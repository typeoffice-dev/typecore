//! The guide paths of a `<a:prstTxWarp>` preset, evaluated for one shape
//! (SlideGlance 1's `text/warp_geometry.rs`).
//!
//! A preset states its paths in guide formulas over the shape's extent and
//! its adjust values ([`typecore_model::geometry::warp`]). Evaluating
//! them gives polylines in the shape's own pixel space, which the warp walks
//! by arc length: it bends glyph outlines between or along them.

use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, TAU};

use slideglance_font::text_model::TextWarp;
use typecore_model::geometry::{ArcSegment, PathCommand, warp};

/// EMU per pixel at 96 dpi. The guides are evaluated in EMU, the unit the
/// shape's extent is stated in.
const EMU_PER_PX: f64 = 9525.0;

/// Segments an arc is flattened into per quarter turn.
const ARC_STEPS_PER_QUARTER: f64 = 16.0;

/// Segments a quadratic or cubic Bézier is flattened into.
const BEZIER_STEPS: usize = 32;

/// The shortest path a warp runs text along or between, in pixels; one
/// shorter than this is the point a degenerate adjust value collapsed it to.
const MIN_PATH_LENGTH_PX: f64 = 1e-3;

/// One evaluated guide path: its points in pixels and the arc length up to
/// each of them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WarpPolyline {
    points: Vec<(f64, f64)>,
    lengths: Vec<f64>,
}

impl WarpPolyline {
    pub(crate) fn new(points: Vec<(f64, f64)>) -> Self {
        let mut lengths = Vec::with_capacity(points.len());
        let mut total = 0.0;
        let mut prev: Option<(f64, f64)> = None;
        for &(x, y) in &points {
            if let Some((px, py)) = prev {
                total += libm::hypot(x - px, y - py);
            }
            lengths.push(total);
            prev = Some((x, y));
        }
        Self { points, lengths }
    }

    /// The path's total arc length in pixels.
    pub(crate) fn length(&self) -> f64 {
        self.lengths.last().copied().unwrap_or(0.0)
    }

    /// The point `distance` pixels along the path and the unit tangent
    /// there. A distance before the start or past the end continues along
    /// the first or last segment's direction, so a line longer than the path
    /// runs on straight rather than piling up at its end.
    pub(crate) fn at_length(&self, distance: f64) -> ((f64, f64), (f64, f64)) {
        let n = self.points.len();
        let (Some(&first), Some(&last)) = (self.points.first(), self.points.last()) else {
            return ((0.0, 0.0), (1.0, 0.0));
        };
        if n < 2 {
            return (first, (1.0, 0.0));
        }
        // The segment holding `distance`: the last one whose start lies at
        // or before it, clamped to the path's own segments.
        let idx = self
            .lengths
            .partition_point(|&l| l <= distance)
            .saturating_sub(1)
            .min(n - 2);
        let (Some(&(x0, y0)), Some(&(x1, y1))) = (self.points.get(idx), self.points.get(idx + 1))
        else {
            return (last, (1.0, 0.0));
        };
        let start = self.lengths.get(idx).copied().unwrap_or(0.0);
        let seg = libm::hypot(x1 - x0, y1 - y0);
        if seg <= f64::EPSILON {
            return ((x0, y0), self.nearest_direction(idx));
        }
        let t = (distance - start) / seg;
        let dir = ((x1 - x0) / seg, (y1 - y0) / seg);
        ((x0 + (x1 - x0) * t, y0 + (y1 - y0) * t), dir)
    }

    /// The point at fraction `u` of the path's length.
    pub(crate) fn at_fraction(&self, u: f64) -> (f64, f64) {
        self.at_length(u * self.length()).0
    }

    /// The path `distance` pixels to the left of this one, left being the
    /// side of the direction of travel a line's top lies on, each point moved
    /// along the left normal of the path there. The offset path has its own
    /// arc length: one on the outside of an arc is longer than the arc and
    /// one on its inside shorter.
    pub(crate) fn offset(&self, distance: f64) -> Self {
        let count = self.points.len();
        let points = self
            .points
            .iter()
            .enumerate()
            .map(|(k, &(x, y))| {
                let before = self
                    .points
                    .get(k.saturating_sub(1))
                    .copied()
                    .unwrap_or((x, y));
                let after = self.points.get(k + 1).copied().unwrap_or((x, y));
                let (dx, dy) = (after.0 - before.0, after.1 - before.1);
                let len = libm::hypot(dx, dy);
                if len <= f64::EPSILON || count < 2 {
                    (x, y)
                } else {
                    (x + dy / len * distance, y - dx / len * distance)
                }
            })
            .collect();
        Self::new(points)
    }

    /// Whether the left of the direction of travel, the side a line's top
    /// lies on when the text runs along this path, faces the middle of the
    /// path's points: true of an arc travelled counter-clockwise on the page
    /// (`textArchDown`), false of one travelled clockwise (`textArchUp`,
    /// `textCircle`). A straight path faces neither way and answers false.
    pub(crate) fn left_faces_inward(&self) -> bool {
        let count = self.points.len();
        if count < 3 {
            return false;
        }
        let (sum_x, sum_y) = self
            .points
            .iter()
            .fold((0.0, 0.0), |(sx, sy), &(x, y)| (sx + x, sy + y));
        let (cx, cy) = (sum_x / count as f64, sum_y / count as f64);
        let ((px, py), (tx, ty)) = self.at_length(self.length() / 2.0);
        // The left normal in y-down space is `(ty, -tx)`.
        (cx - px) * ty - (cy - py) * tx > 0.0
    }

    /// The direction of the nearest segment with a length, from `idx` on.
    fn nearest_direction(&self, idx: usize) -> (f64, f64) {
        for pair in self
            .points
            .windows(2)
            .skip(idx)
            .chain(self.points.windows(2))
        {
            if let [(x0, y0), (x1, y1)] = pair {
                let seg = libm::hypot(x1 - x0, y1 - y0);
                if seg > f64::EPSILON {
                    return ((x1 - x0) / seg, (y1 - y0) / seg);
                }
            }
        }
        (1.0, 0.0)
    }
}

/// A preset's guide paths, evaluated for one shape.
#[derive(Clone, Debug)]
pub(crate) struct WarpGeometry {
    /// Every `<a:path>` of the preset, in the preset's order.
    pub paths: Vec<WarpPolyline>,
}

impl WarpGeometry {
    /// Evaluates `warp` over a `width` by `height` px shape, or `None` when
    /// the preset is not one the standard defines, the shape has no extent
    /// to warp into, or one of the preset's paths has no length at these
    /// adjust values (`textCircle` at its maximum sweeps no arc, and a
    /// `textArchUpPour` whose inner radius ratio is zero draws its inner path
    /// at the centre). PowerPoint 16.113 for Mac draws the text unwarped
    /// then, as SlideGlance 1's `wordart-warp` deck's slides 11 and 13 to 15
    /// show.
    pub(crate) fn evaluate(text_warp: &TextWarp, width: f64, height: f64) -> Option<Self> {
        let definition = warp(&text_warp.preset)?;
        let (w, h) = ((width * EMU_PER_PX).round(), (height * EMU_PER_PX).round());
        if !(w.is_finite() && h.is_finite()) || w <= 0.0 || h <= 0.0 {
            return None;
        }
        // The deck's adjust value, a whole number, replaces the preset's
        // default of the same name; a non-finite one takes the default.
        let adjust: BTreeMap<String, f64> = text_warp
            .adjust_values
            .iter()
            .filter(|(_, v)| v.is_finite())
            .map(|(name, v)| (name.clone(), v.round()))
            .collect();
        let paths: Vec<WarpPolyline> = definition
            .paths(w, h, &adjust)
            .iter()
            .map(|path| WarpPolyline::new(flatten(&path.commands)))
            .collect();
        if paths.is_empty() || paths.iter().any(|p| p.length() < MIN_PATH_LENGTH_PX) {
            return None;
        }
        Some(Self { paths })
    }

    /// Whether the text runs along the paths one line group each (an odd
    /// path count: `textArchUp`, `textCircle`, `textButton`) rather than
    /// filling the band between each pair of paths.
    pub(crate) fn is_along_path(&self) -> bool {
        self.paths.len() % 2 == 1
    }
}

/// The points one path's commands pass through, in pixels.
fn flatten(commands: &[PathCommand]) -> Vec<(f64, f64)> {
    let mut points: Vec<(f64, f64)> = Vec::new();
    let mut cur = (0.0, 0.0);
    let mut start = cur;
    for command in commands {
        match *command {
            PathCommand::MoveTo(x, y) => {
                cur = (x, y);
                start = cur;
                points.push(cur);
            }
            PathCommand::LineTo(x, y) => {
                cur = (x, y);
                points.push(cur);
            }
            PathCommand::QuadTo { control: c, end: e } => {
                let s = cur;
                for i in 1..=BEZIER_STEPS {
                    let t = i as f64 / BEZIER_STEPS as f64;
                    let mt = 1.0 - t;
                    cur = (
                        mt * mt * s.0 + 2.0 * mt * t * c.0 + t * t * e.0,
                        mt * mt * s.1 + 2.0 * mt * t * c.1 + t * t * e.1,
                    );
                    points.push(cur);
                }
            }
            PathCommand::CubicTo {
                control1: c1,
                control2: c2,
                end: e,
            } => {
                let s = cur;
                for i in 1..=BEZIER_STEPS {
                    let t = i as f64 / BEZIER_STEPS as f64;
                    let mt = 1.0 - t;
                    let (a, b, c, d) =
                        (mt * mt * mt, 3.0 * mt * mt * t, 3.0 * mt * t * t, t * t * t);
                    cur = (
                        a * s.0 + b * c1.0 + c * c2.0 + d * e.0,
                        a * s.1 + b * c1.1 + c * c2.1 + d * e.1,
                    );
                    points.push(cur);
                }
            }
            PathCommand::ArcTo(arc) => {
                arc_points(cur, &arc, &mut points);
                cur = arc.end;
            }
            PathCommand::Close => {
                cur = start;
                points.push(cur);
            }
        }
    }
    points
        .into_iter()
        .map(|(x, y)| (x / EMU_PER_PX, y / EMU_PER_PX))
        .collect()
}

/// The points of the elliptical arc `arc` from `from`, as SVG states one
/// (its end and radii; no rotation), sixteen steps to the quarter turn.
fn arc_points(from: (f64, f64), arc: &ArcSegment, points: &mut Vec<(f64, f64)>) {
    let (x1, y1) = from;
    let (x2, y2) = arc.end;
    let (mut rx, mut ry) = (arc.rx.abs(), arc.ry.abs());
    if rx <= f64::EPSILON || ry <= f64::EPSILON || (x1 == x2 && y1 == y2) {
        points.push(arc.end);
        return;
    }
    // The centre, from SVG's endpoint parameterisation (SVG 1.1 F.6.5).
    let (dx, dy) = ((x1 - x2) / 2.0, (y1 - y2) / 2.0);
    let reach = (dx * dx) / (rx * rx) + (dy * dy) / (ry * ry);
    if reach > 1.0 {
        rx *= reach.sqrt();
        ry *= reach.sqrt();
    }
    let num = (rx * rx * ry * ry - rx * rx * dy * dy - ry * ry * dx * dx).max(0.0);
    let den = rx * rx * dy * dy + ry * ry * dx * dx;
    let sign = if arc.large == arc.sweep { -1.0 } else { 1.0 };
    let coef = if den > 0.0 {
        sign * (num / den).sqrt()
    } else {
        0.0
    };
    let (cxp, cyp) = (coef * rx * dy / ry, -coef * ry * dx / rx);
    let (cx, cy) = (cxp + (x1 + x2) / 2.0, cyp + (y1 + y2) / 2.0);
    let theta = libm::atan2((dy - cyp) / ry, (dx - cxp) / rx);
    let mut sweep = libm::atan2((-dy - cyp) / ry, (-dx - cxp) / rx) - theta;
    if arc.sweep && sweep < 0.0 {
        sweep += TAU;
    } else if !arc.sweep && sweep > 0.0 {
        sweep -= TAU;
    }
    // DrawingML arc angles are visual angles, the direction of a point from
    // the centre, so the arc is cut into equal visual steps, as SlideGlance
    // 1 cut it: the first and last steps of a flat ellipse set the direction
    // a line along the path starts and ends in.
    let visual = |t: f64| libm::atan2(ry * libm::sin(t), rx * libm::cos(t));
    let start = visual(theta);
    let mut turn = visual(theta + sweep) - start;
    if sweep.abs() >= TAU - 1e-9 {
        turn = sweep;
    } else if sweep > 0.0 && turn < 0.0 {
        turn += TAU;
    } else if sweep < 0.0 && turn > 0.0 {
        turn -= TAU;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let steps = ((turn.abs() / FRAC_PI_2) * ARC_STEPS_PER_QUARTER)
        .ceil()
        .clamp(1.0, 256.0) as usize;
    for i in 1..steps {
        let a = start + turn * (i as f64) / (steps as f64);
        let t = unwrap_near(libm::atan2(rx * libm::sin(a), ry * libm::cos(a)), a);
        points.push((cx + rx * libm::cos(t), cy + ry * libm::sin(t)));
    }
    // The last point is the arc's own end, exactly.
    points.push(arc.end);
}

/// `t` moved by whole turns to lie within half a turn of `near`, so a sweep
/// past half a turn keeps going the way it was going.
fn unwrap_near(t: f64, near: f64) -> f64 {
    t + ((near - t) / TAU).round() * TAU
}

#[cfg(test)]
mod deterministic_tests {
    use super::*;

    /// FNV-1a over the bits of `values`.
    fn fnv(values: impl IntoIterator<Item = f64>) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for v in values {
            for byte in v.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        hash
    }

    #[test]
    fn a_warp_guide_takes_libms_bits() {
        // Lengths where macOS's own math library and libm give other bits
        // for `hypot`: a call that went back to std's float methods fails
        // the pin here. The proof that every target computes the same bits
        // is the consistency run (testing/consistency).
        let points: Vec<(f64, f64)> = (0..40)
            .map(|i| {
                let t = f64::from(i) * 0.37;
                (t * 31.0, libm::sin(t) * 47.0)
            })
            .collect();
        let line = WarpPolyline::new(points);
        let mut values = vec![line.length()];
        for k in 0..20 {
            let ((x, y), (dx, dy)) = line.at_length(f64::from(k) * 17.3);
            values.extend([x, y, dx, dy]);
        }
        let offset = line.offset(5.5);
        values.push(offset.length());
        assert_eq!(fnv(values), 0x233addac58a574ae, "the guide's bits moved");
    }
}
