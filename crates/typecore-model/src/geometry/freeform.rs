//! A freeform drawn with the pointer (PowerPoint's 「자유형: 도형」 and 「자유형: 자유 곡선」): the
//! pointer's samples turned into a custom geometry and the frame bounding it.
//!
//! A polygon is the clicked points joined by straight segments, and a curve (「곡선」) passes them
//! along the line between the points beside each. A freeform mixes points clicked and scribbles
//! dragged ([`Stroke`]). A scribble is simplified on the
//! screen, as PowerPoint draws it, by a [`ScribbleRule`] in device pixels: each sample is taken
//! on the whole pixel nearest it, a sample nearer than the rule's spacing to the last one kept is
//! dropped, and the samples are cut at every turn sharper than the rule's corner angle. Each run
//! between corners is fitted with cubic Béziers to within the rule's tolerance (Schneider's
//! method, Graphics Gems I, "An Algorithm for Automatically Fitting Digitized Curves"): a run of
//! three samples or more lying within the rule's straightness of its chord is a line, any other
//! run is fitted by least squares on its chord-length parameters, a fit whose worst sample
//! strays past the tolerance is refined by Newton steps and, failing that, split at its worst
//! sample with a common tangent there.
//!
//! The rule's values are read from PowerPoint 16.114 on a display of two pixels to the screen
//! point (`testing/powerpoint-probes/shape-editing`, freeform speeds and zooms): one scribble of
//! 131 samples became 77 vertices drawn at 86 screen points to the inch and 42 at 43, the same at
//! 15 and 40 ms between pointer moves. Its vertices stand on half screen points, the pixel grid,
//! at least 3.6 screen points apart, and its curves are smooth everywhere but at the scribble's
//! right angle, where the vertex one pixel off the corner turns 84 degrees.
//! [`ScribbleRule::powerpoint`] keeps samples 8 pixels apart, fits to a tenth of a pixel and
//! draws only exactly straight runs as lines, which writes 77 and 41 vertices for that scribble
//! and turns 87 degrees at the right angle; PowerPoint writes 10 and 5 of its segments as lines
//! where this rule writes 22 and 2. The frame is the box bounding the curves and an open scribble
//! fills nothing, as PowerPoint writes it.

use super::PathFill;
use super::outline::framed;
use super::point_edits::fit_segment;
use super::points::{Contour, EditPath, Point, Segment};

/// How a scribble is simplified, in device pixels: PowerPoint draws a scribble on the screen, so
/// how much it keeps depends on the zoom it was drawn at and the display's pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScribbleRule {
    /// The samples' units in one device pixel at the zoom the scribble is drawn at; a sample is
    /// taken on the whole pixel nearest it.
    pub pixel: f64,
    /// The least distance between samples kept, in pixels: a sample nearer the last one kept is
    /// dropped.
    pub spacing: f64,
    /// The farthest a fitted curve may stray from a sample, in pixels.
    pub tolerance: f64,
    /// The farthest a sample may stand off the chord of its run, in pixels, for the run to be
    /// drawn as a line.
    pub straight: f64,
    /// The sharpest turn between consecutive samples, in radians, that does not cut the
    /// scribble at a corner.
    pub corner: f64,
}

impl ScribbleRule {
    /// The rule PowerPoint 16.114 draws a scribble by, for samples in units of which `pixel` make
    /// one device pixel at the zoom it is drawn at.
    #[must_use]
    pub fn powerpoint(pixel: f64) -> Self {
        ScribbleRule {
            pixel,
            spacing: SCRIBBLE_SPACING,
            tolerance: SCRIBBLE_TOLERANCE,
            straight: SCRIBBLE_STRAIGHT,
            corner: SCRIBBLE_CORNER,
        }
    }
}

/// The least distance, in pixels, between the samples a scribble keeps (read: see the module).
pub const SCRIBBLE_SPACING: f64 = 8.0;

/// How far, in pixels, a scribble's curves stray from its samples (read: see the module).
pub const SCRIBBLE_TOLERANCE: f64 = 0.1;

/// How far, in pixels, a sample may stand off a chord that is drawn as a line (read: see the
/// module).
pub const SCRIBBLE_STRAIGHT: f64 = 0.0;

/// The sharpest turn between samples, in radians, a scribble keeps smooth (read: see the module).
pub const SCRIBBLE_CORNER: f64 = std::f64::consts::FRAC_PI_4;

/// Newton refinements of the parameters a fit tries before it splits.
const REFINEMENTS: usize = 4;

/// A fit straying less than this many times the tolerance is refined before it is split.
const REFINABLE: f64 = 4.0;

/// The polygon through `points`, closed when `closed`: the frame's corner and the path against
/// it. `None` for fewer than two distinct points.
#[must_use]
pub fn polygon(points: &[Point], closed: bool) -> Option<(Point, EditPath)> {
    let pts = distinct(points);
    let (&start, rest) = pts.split_first()?;
    if rest.is_empty() {
        return None;
    }
    let mut c = Contour {
        start,
        segments: rest.iter().map(|&end| Segment::Line { end }).collect(),
        kinds: Vec::new(),
        closed: false,
    };
    if closed {
        c.segments.push(Segment::Line { end: start });
        c.closed = true;
    }
    framed(vec![c], fill(closed), true)
}

/// The curve through `points`, closed when `closed`: the frame's corner and the path against it.
/// Every segment bends as [`EditPath::set_segment`] curves one. `None` for fewer than two distinct
/// points.
#[must_use]
pub fn curve(points: &[Point], closed: bool) -> Option<(Point, EditPath)> {
    let pts = distinct(points);
    let (&start, rest) = pts.split_first()?;
    if rest.is_empty() {
        return None;
    }
    let mut c = Contour {
        start,
        segments: rest.iter().map(|&end| Segment::Line { end }).collect(),
        kinds: Vec::new(),
        closed,
    };
    if closed {
        c.segments.push(Segment::Line { end: start });
    }
    for index in 0..c.segments.len() {
        fit_segment(&mut c, index);
    }
    framed(vec![c], fill(closed), true)
}

/// One run of a freeform drawn with clicks and drags, from where the run before it ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Stroke {
    /// Straight to a point clicked.
    To(Point),
    /// Along the pointer's samples of a drag.
    Along(Vec<Point>),
}

/// The freeform from `start` along `strokes`, its drags simplified by `rule` as a scribble is,
/// closed when `closed`: the frame's corner and the path against it. `None` where nothing is
/// drawn.
#[must_use]
pub fn freeform(
    start: Point,
    strokes: &[Stroke],
    rule: &ScribbleRule,
    closed: bool,
) -> Option<(Point, EditPath)> {
    let mut c = Contour {
        start,
        segments: Vec::new(),
        kinds: Vec::new(),
        closed,
    };
    for stroke in strokes {
        let at = c.segments.last().map_or(start, Segment::end);
        match stroke {
            Stroke::To(end) if *end == at => {}
            Stroke::To(end) => c.segments.push(Segment::Line { end: *end }),
            Stroke::Along(samples) => {
                let along: Vec<Point> = [at].into_iter().chain(samples.iter().copied()).collect();
                if let Some((_, segments)) = simplified(&along, rule) {
                    c.segments.extend(segments);
                }
            }
        }
    }
    if c.segments.last()?.end() != start && closed {
        c.segments.push(Segment::Line { end: start });
    }
    framed(vec![c], fill(closed), true)
}

/// The scribble through `samples` simplified by `rule`, closed when `closed`: the frame's
/// corner and the path against it. `None` for fewer than two distinct samples.
#[must_use]
pub fn scribble(samples: &[Point], rule: &ScribbleRule, closed: bool) -> Option<(Point, EditPath)> {
    let (start, segments) = simplified(samples, rule)?;
    let mut c = Contour {
        start,
        segments,
        kinds: Vec::new(),
        closed: false,
    };
    if closed {
        c.segments.push(Segment::Line { end: start });
        c.closed = true;
    }
    framed(vec![c], fill(closed), true)
}

/// Where the scribble through `samples` starts and its segments, simplified by `rule`; `None` for
/// fewer than two distinct samples.
fn simplified(samples: &[Point], rule: &ScribbleRule) -> Option<(Point, Vec<Segment>)> {
    if !(rule.pixel.is_finite() && rule.pixel > 0.0) {
        return None;
    }
    // On the pixel grid, in pixels.
    let on_grid: Vec<Point> = samples
        .iter()
        .map(|p| (libm::round(p.0 / rule.pixel), libm::round(p.1 / rule.pixel)))
        .collect();
    let pts = spaced(&distinct(&on_grid), rule.spacing);
    if pts.len() < 2 {
        return None;
    }
    let mut segments = Vec::new();
    for run in corner_runs(&pts, rule.corner) {
        let t1 = unit(sub(run[1], run[0]));
        let t2 = unit(sub(run[run.len() - 2], run[run.len() - 1]));
        fit(run, t1, t2, rule, &mut segments);
    }
    let unit = rule.pixel;
    let back = |p: Point| (p.0 * unit, p.1 * unit);
    let segments: Vec<Segment> = segments
        .into_iter()
        .map(|seg| match seg {
            Segment::Line { end } => Segment::Line { end: back(end) },
            Segment::Curve {
                control1,
                control2,
                end,
            } => Segment::Curve {
                control1: back(control1),
                control2: back(control2),
                end: back(end),
            },
        })
        .collect();
    Some((back(pts[0]), segments))
}

/// An open freeform states no fill, as PowerPoint draws one: a line.
fn fill(closed: bool) -> PathFill {
    if closed {
        PathFill::Norm
    } else {
        PathFill::None
    }
}

/// `points` without a point repeating the one before it.
fn distinct(points: &[Point]) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(points.len());
    for &p in points {
        if !(p.0.is_finite() && p.1.is_finite()) {
            continue;
        }
        if out.last().is_none_or(|q| q.0 != p.0 || q.1 != p.1) {
            out.push(p);
        }
    }
    out
}

/// `pts` without a point nearer than `spacing` to the last one kept; the last point is always
/// kept, in place of a kept one too near it.
fn spaced(pts: &[Point], spacing: f64) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(pts.len());
    for (i, &p) in pts.iter().enumerate() {
        let far = out.last().is_none_or(|q| len(sub(p, *q)) >= spacing);
        if far {
            out.push(p);
        } else if i == pts.len() - 1 {
            if out.len() > 1 {
                out.pop();
            }
            out.push(p);
        }
    }
    out
}

/// The runs between the corners of `pts`, each sharing its end point with the next.
fn corner_runs(pts: &[Point], corner: f64) -> Vec<&[Point]> {
    let mut cuts = vec![0];
    for i in 1..pts.len() - 1 {
        let (u, v) = (sub(pts[i], pts[i - 1]), sub(pts[i + 1], pts[i]));
        let turn = libm::atan2(cross(u, v), dot(u, v)).abs();
        if turn > corner {
            cuts.push(i);
        }
    }
    cuts.push(pts.len() - 1);
    cuts.windows(2).map(|w| &pts[w[0]..=w[1]]).collect()
}

/// Cubics fitted to `pts` leaving along `t1` and arriving along the reverse of `t2`, pushed
/// onto `out`.
fn fit(pts: &[Point], t1: Point, t2: Point, rule: &ScribbleRule, out: &mut Vec<Segment>) {
    let tolerance = rule.tolerance;
    let (first, last) = (pts[0], pts[pts.len() - 1]);
    // A run whose samples all lie within the tolerance of its chord is a straight segment, as
    // PowerPoint writes a scribble's straight stretches.
    if pts.len() > 2
        && pts
            .iter()
            .all(|p| off_chord(*p, first, last) <= rule.straight)
    {
        out.push(Segment::Line { end: last });
        return;
    }
    if pts.len() == 2 {
        let d = len(sub(last, first)) / 3.0;
        out.push(Segment::Curve {
            control1: add(first, scale(t1, d)),
            control2: add(last, scale(t2, d)),
            end: last,
        });
        return;
    }
    let mut u = chord_parameters(pts);
    let mut curve = generate(pts, &u, t1, t2);
    let (mut err, mut split) = max_error(pts, &curve, &u);
    if err < tolerance {
        out.push(curve.segment());
        return;
    }
    if err < tolerance * REFINABLE {
        for _ in 0..REFINEMENTS {
            u = reparameterize(pts, &u, &curve);
            curve = generate(pts, &u, t1, t2);
            (err, split) = max_error(pts, &curve, &u);
            if err < tolerance {
                out.push(curve.segment());
                return;
            }
        }
    }
    let split = split.clamp(1, pts.len() - 2);
    let centre = unit(sub(pts[split - 1], pts[split + 1]));
    fit(&pts[..=split], t1, centre, rule, out);
    fit(&pts[split..], scale(centre, -1.0), t2, rule, out);
}

#[derive(Clone, Copy)]
struct Cubic([Point; 4]);

impl Cubic {
    fn at(&self, t: f64) -> Point {
        let [p0, p1, p2, p3] = self.0;
        let s = 1.0 - t;
        let (a, b, c, d) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
        (
            a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0,
            a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1,
        )
    }

    fn d1(&self, t: f64) -> Point {
        let [p0, p1, p2, p3] = self.0;
        let s = 1.0 - t;
        let (a, b, c) = (3.0 * s * s, 6.0 * s * t, 3.0 * t * t);
        (
            a * (p1.0 - p0.0) + b * (p2.0 - p1.0) + c * (p3.0 - p2.0),
            a * (p1.1 - p0.1) + b * (p2.1 - p1.1) + c * (p3.1 - p2.1),
        )
    }

    fn d2(&self, t: f64) -> Point {
        let [p0, p1, p2, p3] = self.0;
        let s = 1.0 - t;
        (
            6.0 * s * (p2.0 - 2.0 * p1.0 + p0.0) + 6.0 * t * (p3.0 - 2.0 * p2.0 + p1.0),
            6.0 * s * (p2.1 - 2.0 * p1.1 + p0.1) + 6.0 * t * (p3.1 - 2.0 * p2.1 + p1.1),
        )
    }

    fn segment(&self) -> Segment {
        Segment::Curve {
            control1: self.0[1],
            control2: self.0[2],
            end: self.0[3],
        }
    }
}

/// Each sample's parameter: its distance along the polyline over the polyline's length.
fn chord_parameters(pts: &[Point]) -> Vec<f64> {
    let mut u = Vec::with_capacity(pts.len());
    let mut total = 0.0;
    u.push(0.0);
    for w in pts.windows(2) {
        total += len(sub(w[1], w[0]));
        u.push(total);
    }
    if total > 0.0 {
        for v in &mut u {
            *v /= total;
        }
    }
    u
}

/// The cubic from the first to the last sample along the given tangents whose handle lengths
/// fit the samples at parameters `u` by least squares; where the system is singular or a
/// length comes out not positive, the handles stand a third of the chord along the tangents.
fn generate(pts: &[Point], u: &[f64], t1: Point, t2: Point) -> Cubic {
    let (first, last) = (pts[0], pts[pts.len() - 1]);
    let (mut c00, mut c01, mut c11, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (p, &t) in pts.iter().zip(u) {
        let s = 1.0 - t;
        let (b0, b1, b2, b3) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
        let (a1, a2) = (scale(t1, b1), scale(t2, b2));
        c00 += dot(a1, a1);
        c01 += dot(a1, a2);
        c11 += dot(a2, a2);
        let base = add(scale(first, b0 + b1), scale(last, b2 + b3));
        let rest = sub(*p, base);
        x0 += dot(a1, rest);
        x1 += dot(a2, rest);
    }
    let det = c00 * c11 - c01 * c01;
    let chord = len(sub(last, first));
    let fallback = chord / 3.0;
    let (mut l1, mut l2) = if det.abs() > 1e-12 * chord.max(1.0) {
        ((x0 * c11 - x1 * c01) / det, (c00 * x1 - c01 * x0) / det)
    } else {
        (fallback, fallback)
    };
    let least = 1e-6 * chord;
    if l1 < least || l2 < least {
        (l1, l2) = (fallback, fallback);
    }
    Cubic([
        first,
        add(first, scale(t1, l1)),
        add(last, scale(t2, l2)),
        last,
    ])
}

/// The farthest sample from the cubic at its parameter, and its index.
fn max_error(pts: &[Point], curve: &Cubic, u: &[f64]) -> (f64, usize) {
    let mut worst = (0.0, pts.len() / 2);
    for (i, (p, &t)) in pts.iter().zip(u).enumerate() {
        let d = len(sub(curve.at(t), *p));
        if d > worst.0 {
            worst = (d, i);
        }
    }
    worst
}

/// Each parameter moved one Newton step toward the point of the cubic nearest its sample.
fn reparameterize(pts: &[Point], u: &[f64], curve: &Cubic) -> Vec<f64> {
    pts.iter()
        .zip(u)
        .map(|(p, &t)| {
            let d = sub(curve.at(t), *p);
            let (q1, q2) = (curve.d1(t), curve.d2(t));
            let num = dot(d, q1);
            let den = dot(q1, q1) + dot(d, q2);
            if den.abs() < 1e-12 {
                t
            } else {
                (t - num / den).clamp(0.0, 1.0)
            }
        })
        .collect()
}

/// How far `p` lies from the segment `a` to `b`.
fn off_chord(p: Point, a: Point, b: Point) -> f64 {
    let d = sub(b, a);
    let l2 = dot(d, d);
    let t = if l2 > 0.0 {
        (dot(sub(p, a), d) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    len(sub(p, add(a, scale(d, t))))
}

fn sub(a: Point, b: Point) -> Point {
    (a.0 - b.0, a.1 - b.1)
}

fn add(a: Point, b: Point) -> Point {
    (a.0 + b.0, a.1 + b.1)
}

fn scale(a: Point, s: f64) -> Point {
    (a.0 * s, a.1 * s)
}

fn dot(a: Point, b: Point) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

fn cross(a: Point, b: Point) -> f64 {
    a.0 * b.1 - a.1 * b.0
}

fn len(a: Point) -> f64 {
    libm::hypot(a.0, a.1)
}

fn unit(a: Point) -> Point {
    let l = len(a);
    if l > 0.0 {
        (a.0 / l, a.1 / l)
    } else {
        (0.0, 0.0)
    }
}
