//! Point editing (PowerPoint's 「점 편집」) of a geometry's paths: the vertices, the kind of
//! every segment and the Bézier handles a geometry shows once its points are edited, the
//! edits a vertex, a handle and a segment take, and the edited paths written back as a custom
//! geometry (`a:custGeom`).
//!
//! An [`EditPath`] is a geometry's paths evaluated at the shape's size, in the units the size
//! is given in (EMU for a shape): every path a list of contours, every contour a start and its
//! segments, each a line or a cubic Bézier. A preset's or a custom geometry's quadratic curve
//! is raised to the cubic that draws it, and an elliptical arc is split where its parametric
//! angle crosses a quarter turn, each piece the cubic of the standard four-thirds tangent rule,
//! so an ellipse shows a vertex at the middle of each side; PowerPoint 16.114 writes a rounded
//! rectangle's corner arcs, once its points are edited, as these same cubics
//! (`testing/powerpoint-probes/shape-editing`). A closed contour ends where it
//! starts: a contour whose last point stands off its start gains the straight segment its
//! close draws.
//!
//! A custom geometry states no kind of vertex, so the kind a vertex shows is read from its
//! handles ([`NodeKind::of_handles`]) when the path is made, a custom geometry's vertex on the
//! box bounding its vertices shown as a corner as PowerPoint shows it, and is kept with the path
//! through the edits that follow; a handle moved on a smooth or a straight vertex moves its
//! opposite as the kind says.
//!
//! Every answer here is a pure function of the one path: an edit's cost grows with the
//! path's own points and with nothing else on the slide.

use std::collections::BTreeMap;
use std::f64::consts::FRAC_PI_2;

use super::formula::{drawn_arc, parametric, resolve_value};
use super::{Cmd, Definition, PathFill};

/// A point in the units the path was evaluated in.
pub type Point = (f64, f64);

/// One segment of a contour, from the end of the one before it (or the contour's start).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Segment {
    Line {
        end: Point,
    },
    Curve {
        control1: Point,
        control2: Point,
        end: Point,
    },
}

impl Segment {
    /// Where the segment ends.
    #[must_use]
    pub fn end(&self) -> Point {
        match *self {
            Segment::Line { end } | Segment::Curve { end, .. } => end,
        }
    }

    pub(super) fn end_mut(&mut self) -> &mut Point {
        match self {
            Segment::Line { end } | Segment::Curve { end, .. } => end,
        }
    }

    /// The segment with every point mapped by `f`.
    pub(super) fn mapped(&self, f: &impl Fn(Point) -> Point) -> Segment {
        match *self {
            Segment::Line { end } => Segment::Line { end: f(end) },
            Segment::Curve {
                control1,
                control2,
                end,
            } => Segment::Curve {
                control1: f(control1),
                control2: f(control2),
                end: f(end),
            },
        }
    }

    /// The point `t` of the way along the segment from `from`.
    #[must_use]
    pub fn point_at(&self, from: Point, t: f64) -> Point {
        match *self {
            Segment::Line { end } => lerp(from, end, t),
            Segment::Curve {
                control1,
                control2,
                end,
            } => {
                let (a, b, c) = (
                    lerp(from, control1, t),
                    lerp(control1, control2, t),
                    lerp(control2, end, t),
                );
                let (d, e) = (lerp(a, b, t), lerp(b, c, t));
                lerp(d, e, t)
            }
        }
    }
}

/// What a segment is drawn as: PowerPoint's 「직선 구간」 and 「곡선 구간」.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentKind {
    Straight,
    Curved,
}

/// How a vertex's two handles move together: PowerPoint's 「부드러운 점」 (both on one line
/// through the vertex and equally long), 「직선 점」 (on one line, each its own length) and
/// 「꼭짓점」 (each its own way).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Smooth,
    Straight,
    Corner,
}

/// How far, as a fraction of the shorter handle, a handle may stand off the line through the
/// vertex and the other handle and still count as on it; and how far the two handles' lengths
/// may differ, as a fraction of the longer, and still count as equal.
const KIND_TOLERANCE: f64 = 1e-3;

impl NodeKind {
    /// The kind a vertex at `at` with the handles `before` and `after` shows: smooth when the
    /// handles point opposite ways along one line at equal lengths, straight when they point
    /// opposite ways at different lengths, a corner otherwise, and a corner where either side
    /// has no handle or a handle stands on the vertex.
    #[must_use]
    pub fn of_handles(at: Point, before: Option<Point>, after: Option<Point>) -> NodeKind {
        let (Some(b), Some(a)) = (before, after) else {
            return NodeKind::Corner;
        };
        let (u, v) = (sub(b, at), sub(a, at));
        let (lu, lv) = (len(u), len(v));
        if lu == 0.0 || lv == 0.0 {
            return NodeKind::Corner;
        }
        let off = (u.0 * v.1 - u.1 * v.0).abs() / (lu * lv);
        let opposite = u.0 * v.0 + u.1 * v.1 < 0.0;
        if off > KIND_TOLERANCE || !opposite {
            return NodeKind::Corner;
        }
        if (lu - lv).abs() <= KIND_TOLERANCE * lu.max(lv) {
            NodeKind::Smooth
        } else {
            NodeKind::Straight
        }
    }
}

/// One contour: a start, its segments and the kind of each vertex. Vertex `i` is the start for
/// `i == 0` and the end of segment `i - 1` after it; a closed contour's last segment ends on
/// its start, which is vertex 0, so it has as many vertices as segments, and an open one has
/// one more.
#[derive(Debug, Clone, PartialEq)]
pub struct Contour {
    pub start: Point,
    pub segments: Vec<Segment>,
    pub kinds: Vec<NodeKind>,
    pub closed: bool,
}

/// One path of a geometry as edited, with the attributes its `a:path` carries.
#[derive(Debug, Clone, PartialEq)]
pub struct EditPart {
    pub contours: Vec<Contour>,
    pub fill: PathFill,
    pub stroke: bool,
    pub extrusion_ok: bool,
}

/// A geometry's paths as point editing shows them, at `width` by `height`.
#[derive(Debug, Clone, PartialEq)]
pub struct EditPath {
    pub width: f64,
    pub height: f64,
    pub parts: Vec<EditPart>,
}

/// A vertex: its path, contour and index in the contour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeRef {
    pub part: usize,
    pub contour: usize,
    pub node: usize,
}

/// A segment: its path, contour and index in the contour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SegmentRef {
    pub part: usize,
    pub contour: usize,
    pub segment: usize,
}

/// Which handle of a vertex: the one of the segment that arrives at it or the one of the
/// segment that leaves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleSide {
    Before,
    After,
}

/// A vertex as the editor draws it: where it stands, its kind and its handles
/// ([`Contour::drawn_handle`]); a handle is `None` where there is no segment on that side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NodeView {
    pub at: NodeRef,
    pub point: Point,
    pub kind: NodeKind,
    pub before: Option<Point>,
    pub after: Option<Point>,
}

/// Why an edit was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditError {
    /// No vertex, segment or handle at the reference given.
    NotFound,
    /// The edit would leave a closed contour with fewer than two vertices or an open one with
    /// fewer than two, which point editing does not draw.
    TooFewNodes,
    /// The contour is already open or already closed.
    AlreadyThere,
}

impl Contour {
    /// The contour with every point mapped by `f`, its kinds kept.
    pub(super) fn mapped(&self, f: &impl Fn(Point) -> Point) -> Contour {
        Contour {
            start: f(self.start),
            segments: self.segments.iter().map(|s| s.mapped(f)).collect(),
            kinds: self.kinds.clone(),
            closed: self.closed,
        }
    }

    /// How many vertices the contour has.
    #[must_use]
    pub fn node_count(&self) -> usize {
        if self.closed {
            self.segments.len()
        } else {
            self.segments.len() + 1
        }
    }

    /// Where vertex `i` stands.
    #[must_use]
    pub fn node(&self, i: usize) -> Option<Point> {
        if i >= self.node_count() {
            return None;
        }
        Some(if i == 0 {
            self.start
        } else {
            self.segments[i - 1].end()
        })
    }

    /// The segment that arrives at vertex `i`, by index.
    pub(super) fn arriving(&self, i: usize) -> Option<usize> {
        if i > 0 {
            Some(i - 1)
        } else if self.closed {
            self.segments.len().checked_sub(1)
        } else {
            None
        }
    }

    /// The segment that leaves vertex `i`, by index.
    pub(super) fn leaving(&self, i: usize) -> Option<usize> {
        (i < self.segments.len()).then_some(i)
    }

    /// The vertex on `side` of vertex `i`: around a closed contour, and at an end of an open one
    /// the end itself.
    pub(super) fn beside(&self, i: usize, side: HandleSide) -> usize {
        let count = self.node_count();
        match (side, self.closed) {
            (HandleSide::Before, true) => (i + count - 1) % count,
            (HandleSide::Before, false) => i.saturating_sub(1),
            (HandleSide::After, true) => (i + 1) % count,
            (HandleSide::After, false) => (i + 1).min(count.saturating_sub(1)),
        }
    }

    /// The handle on `side` of vertex `i`, where that segment is curved.
    #[must_use]
    pub fn handle(&self, i: usize, side: HandleSide) -> Option<Point> {
        match side {
            HandleSide::Before => match self.segments.get(self.arriving(i)?)? {
                Segment::Curve { control2, .. } => Some(*control2),
                Segment::Line { .. } => None,
            },
            HandleSide::After => match self.segments.get(self.leaving(i)?)? {
                Segment::Curve { control1, .. } => Some(*control1),
                Segment::Line { .. } => None,
            },
        }
    }

    /// The handle point editing draws on `side` of vertex `i`: the curve's own, and on a straight
    /// segment a third of the way along it from the vertex (PowerPoint 16.114 draws both for a
    /// rectangle's corner); `None` where no segment is.
    #[must_use]
    pub fn drawn_handle(&self, i: usize, side: HandleSide) -> Option<Point> {
        let index = match side {
            HandleSide::Before => self.arriving(i)?,
            HandleSide::After => self.leaving(i)?,
        };
        let Segment::Line { end } = *self.segments.get(index)? else {
            return self.handle(i, side);
        };
        let from = self.segment_start(index)?;
        Some(match side {
            HandleSide::Before => lerp(end, from, 1.0 / 3.0),
            HandleSide::After => lerp(from, end, 1.0 / 3.0),
        })
    }

    pub(super) fn handle_mut(&mut self, i: usize, side: HandleSide) -> Option<&mut Point> {
        let index = match side {
            HandleSide::Before => self.arriving(i)?,
            HandleSide::After => self.leaving(i)?,
        };
        match (self.segments.get_mut(index)?, side) {
            (Segment::Curve { control2, .. }, HandleSide::Before) => Some(control2),
            (Segment::Curve { control1, .. }, HandleSide::After) => Some(control1),
            (Segment::Line { .. }, _) => None,
        }
    }

    pub(super) fn set_node(&mut self, i: usize, p: Point) {
        if i == 0 {
            self.start = p;
            if self.closed
                && let Some(last) = self.segments.last_mut()
            {
                *last.end_mut() = p;
            }
        } else if let Some(seg) = self.segments.get_mut(i - 1) {
            *seg.end_mut() = p;
        }
    }

    /// Where segment `s` starts.
    pub(super) fn segment_start(&self, s: usize) -> Option<Point> {
        self.node(s)
    }

    pub(super) fn infer_kinds(&mut self) {
        self.kinds = (0..self.node_count())
            .map(|i| {
                let at = self.node(i).unwrap_or(self.start);
                NodeKind::of_handles(
                    at,
                    self.handle(i, HandleSide::Before),
                    self.handle(i, HandleSide::After),
                )
            })
            .collect();
    }
}

impl Definition {
    /// The geometry's paths as point editing shows them at `w` by `h` with the adjust values
    /// `adjust` (the defaults where it names none): every path stretched to the box when it is
    /// written against a size of its own, quadratic curves raised to cubics and arcs split into
    /// quarter-turn cubics.
    #[must_use]
    pub fn edit_path(&self, w: f64, h: f64, adjust: &BTreeMap<String, f64>) -> EditPath {
        let vars = self.guides(w, h, adjust);
        let v = |t: &str| finite(resolve_value(t, &vars));
        let mut parts = Vec::with_capacity(self.paths.len());
        for path in &self.paths {
            let sx = if path.w > 0.0 { w / path.w } else { 1.0 };
            let sy = if path.h > 0.0 { h / path.h } else { 1.0 };
            let at = |x: f64, y: f64| (x * sx, y * sy);
            let mut builder = Builder::default();
            // The pen in the path's own units, which an arc's radii are stated in.
            let mut pen = (0.0, 0.0);
            let mut start = (0.0, 0.0);
            for cmd in &path.cmds {
                match cmd {
                    Cmd::Move(x, y) => {
                        pen = (v(x), v(y));
                        start = pen;
                        builder.move_to(at(pen.0, pen.1));
                    }
                    Cmd::Line(x, y) => {
                        pen = (v(x), v(y));
                        builder.line_to(at(pen.0, pen.1));
                    }
                    Cmd::Quad(p) => {
                        let pts = points(p, &v);
                        if let [c, e] = pts.as_slice() {
                            let from = pen;
                            pen = *e;
                            // The cubic that draws a quadratic: its controls two thirds of
                            // the way from each end to the quadratic's control.
                            let c1 = lerp(from, *c, 2.0 / 3.0);
                            let c2 = lerp(*e, *c, 2.0 / 3.0);
                            builder.curve_to(at(c1.0, c1.1), at(c2.0, c2.1), at(e.0, e.1));
                        } else if let Some(e) = pts.last() {
                            pen = *e;
                            builder.line_to(at(e.0, e.1));
                        }
                    }
                    Cmd::Cubic(p) => {
                        let pts = points(p, &v);
                        if let [c1, c2, e] = pts.as_slice() {
                            pen = *e;
                            builder.curve_to(at(c1.0, c1.1), at(c2.0, c2.1), at(e.0, e.1));
                        } else if let Some(e) = pts.last() {
                            pen = *e;
                            builder.line_to(at(e.0, e.1));
                        }
                    }
                    Cmd::Arc(wr, hr, st, sw) => {
                        for [c1, c2, e] in arc_cubics(pen, v(wr), v(hr), v(st), v(sw)) {
                            builder.curve_to(at(c1.0, c1.1), at(c2.0, c2.1), at(e.0, e.1));
                            pen = e;
                        }
                    }
                    Cmd::Close => {
                        builder.close();
                        pen = start;
                    }
                }
            }
            let mut contours = builder.finish();
            if self.name.is_empty() {
                corners_on_bounds(&mut contours);
            }
            parts.push(EditPart {
                contours,
                fill: path.fill,
                stroke: path.stroke,
                extrusion_ok: path.extrusion_ok,
            });
        }
        EditPath {
            width: w,
            height: h,
            parts,
        }
    }
}

/// A custom geometry's vertices that stand on the box bounding the path's vertices made corners:
/// PowerPoint 16.114 shows such a vertex as 「꼭짓점」 whatever its handles, a smooth or a straight
/// one inside the box as its handles say (`testing/powerpoint-probes/shape-editing`, vertex
/// kinds). A preset's vertices keep the kinds their handles give, as PowerPoint shows an
/// ellipse's four smooth vertices on its box.
fn corners_on_bounds(contours: &mut [Contour]) {
    let nodes: Vec<Point> = contours
        .iter()
        .flat_map(|c| (0..c.node_count()).filter_map(move |i| c.node(i)))
        .collect();
    let Some(&(x0, y0)) = nodes.first() else {
        return;
    };
    let (mut l, mut t, mut r, mut b) = (x0, y0, x0, y0);
    for &(x, y) in &nodes {
        l = l.min(x);
        t = t.min(y);
        r = r.max(x);
        b = b.max(y);
    }
    let on = |v: f64, edge: f64| (v - edge).abs() <= 1e-6 * (1.0 + edge.abs());
    for c in contours {
        for i in 0..c.node_count() {
            if let Some((x, y)) = c.node(i)
                && (on(x, l) || on(x, r) || on(y, t) || on(y, b))
                && let Some(k) = c.kinds.get_mut(i)
            {
                *k = NodeKind::Corner;
            }
        }
    }
}

/// The most quarter-turn pieces an arc is split into: a full turn from an angle off the quarter
/// turns crosses four of them and so draws five pieces.
const MOST_PIECES: usize = 5;

/// The cubics an `a:arcTo` from `pen` draws, split where the parametric angle crosses a
/// quarter turn: each piece's controls stand along the ellipse's tangents at four thirds of
/// the tangent of a quarter of the piece's sweep, the angles held as PowerPoint draws them
/// ([`drawn_arc`]): a swing past a full turn is one full turn, so an arc draws at most
/// [`MOST_PIECES`] pieces.
fn arc_cubics(pen: Point, wr: f64, hr: f64, st: f64, sw: f64) -> Vec<[Point; 3]> {
    let Some((st, sw)) = drawn_arc(wr, hr, st, sw) else {
        return Vec::new();
    };
    let t1 = parametric(st, wr, hr);
    let t2 = parametric(st + sw, wr, hr);
    let centre = (pen.0 - wr * libm::cos(t1), pen.1 - hr * libm::sin(t1));
    let at = |t: f64| (centre.0 + wr * libm::cos(t), centre.1 + hr * libm::sin(t));
    let tangent = |t: f64| (-wr * libm::sin(t), hr * libm::cos(t));
    // The quarter-turn angles strictly between the ends, in the sweep's direction.
    let mut cuts = vec![t1];
    let forward = t2 > t1;
    let mut q = if forward {
        libm::floor(t1 / FRAC_PI_2) + 1.0
    } else {
        libm::ceil(t1 / FRAC_PI_2) - 1.0
    };
    while cuts.len() < MOST_PIECES {
        let t = q * FRAC_PI_2;
        let inside = if forward {
            t < t2 - 1e-9
        } else {
            t > t2 + 1e-9
        };
        if !inside {
            break;
        }
        if (t - t1).abs() > 1e-9 {
            cuts.push(t);
        }
        q += if forward { 1.0 } else { -1.0 };
    }
    cuts.push(t2);
    cuts.windows(2)
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let k = 4.0 / 3.0 * libm::tan((b - a) / 4.0);
            let (p0, p3) = (at(a), at(b));
            let (d0, d3) = (tangent(a), tangent(b));
            [
                (p0.0 + k * d0.0, p0.1 + k * d0.1),
                (p3.0 - k * d3.0, p3.1 - k * d3.1),
                p3,
            ]
        })
        .collect()
}

fn points(p: &[String], v: &impl Fn(&str) -> f64) -> Vec<Point> {
    p.chunks(2)
        .map(|c| (v(&c[0]), v(c.get(1).map_or("0", String::as_str))))
        .collect()
}

/// Gathers commands into contours.
#[derive(Default)]
struct Builder {
    contours: Vec<Contour>,
    open: Option<Contour>,
}

impl Builder {
    fn move_to(&mut self, p: Point) {
        self.flush();
        self.open = Some(Contour {
            start: p,
            segments: Vec::new(),
            kinds: Vec::new(),
            closed: false,
        });
    }

    fn current(&mut self) -> &mut Contour {
        self.open.get_or_insert_with(|| Contour {
            start: (0.0, 0.0),
            segments: Vec::new(),
            kinds: Vec::new(),
            closed: false,
        })
    }

    fn line_to(&mut self, end: Point) {
        self.current().segments.push(Segment::Line { end });
    }

    fn curve_to(&mut self, control1: Point, control2: Point, end: Point) {
        self.current().segments.push(Segment::Curve {
            control1,
            control2,
            end,
        });
    }

    fn close(&mut self) {
        if let Some(mut c) = self.open.take() {
            close_contour(&mut c);
            let start = c.start;
            self.contours.push(c);
            // A command after a close draws on from the start, as a new contour.
            self.open = Some(Contour {
                start,
                segments: Vec::new(),
                kinds: Vec::new(),
                closed: false,
            });
        }
    }

    fn flush(&mut self) {
        if let Some(c) = self.open.take()
            && !c.segments.is_empty()
        {
            self.contours.push(c);
        }
    }

    fn finish(mut self) -> Vec<Contour> {
        self.flush();
        for c in &mut self.contours {
            c.infer_kinds();
        }
        self.contours
    }
}

/// Marks `c` closed, adding the straight segment its close draws when its last point stands
/// off its start.
pub(super) fn close_contour(c: &mut Contour) {
    let end = c.segments.last().map_or(c.start, Segment::end);
    if c.segments.is_empty() || !same(end, c.start) {
        c.segments.push(Segment::Line { end: c.start });
    } else if let Some(last) = c.segments.last_mut() {
        *last.end_mut() = c.start;
    }
    c.closed = true;
}

pub(super) fn finite(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

/// `v` rounded to a whole unit, as a path coordinate is written.
pub(super) fn whole(v: f64) -> i64 {
    if v.is_finite() { v.round() as i64 } else { 0 }
}

pub(super) fn same(a: Point, b: Point) -> bool {
    (a.0 - b.0).abs() <= 1e-6 && (a.1 - b.1).abs() <= 1e-6
}

pub(super) fn lerp(a: Point, b: Point, t: f64) -> Point {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

pub(super) fn sub(a: Point, b: Point) -> Point {
    (a.0 - b.0, a.1 - b.1)
}

pub(super) fn add(a: Point, b: Point) -> Point {
    (a.0 + b.0, a.1 + b.1)
}

pub(super) fn len(v: Point) -> f64 {
    libm::hypot(v.0, v.1)
}
