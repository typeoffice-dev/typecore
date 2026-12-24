//! The edits point editing takes: a vertex, a handle or a segment moved or changed, a vertex
//! added or deleted, a contour opened or closed, and the segment nearest a point.

use super::PathFill;
use super::points::{
    Contour, EditError, EditPath, HandleSide, NodeKind, NodeRef, NodeView, Point, Segment,
    SegmentKind, SegmentRef, add, close_contour, len, lerp, same, sub,
};

impl EditPath {
    fn contour(&self, part: usize, contour: usize) -> Option<&Contour> {
        self.parts.get(part)?.contours.get(contour)
    }

    fn contour_mut(&mut self, part: usize, contour: usize) -> Option<&mut Contour> {
        self.parts.get_mut(part)?.contours.get_mut(contour)
    }

    /// Every vertex in path, contour and vertex order, with its handles.
    #[must_use]
    pub fn nodes(&self) -> Vec<NodeView> {
        let mut out = Vec::new();
        for (p, part) in self.parts.iter().enumerate() {
            for (c, contour) in part.contours.iter().enumerate() {
                for i in 0..contour.node_count() {
                    let Some(point) = contour.node(i) else {
                        continue;
                    };
                    out.push(NodeView {
                        at: NodeRef {
                            part: p,
                            contour: c,
                            node: i,
                        },
                        point,
                        kind: contour.kinds.get(i).copied().unwrap_or(NodeKind::Corner),
                        before: contour.drawn_handle(i, HandleSide::Before),
                        after: contour.drawn_handle(i, HandleSide::After),
                    });
                }
            }
        }
        out
    }

    /// The contours of every path that fills, mapped by the affine `at` (`[a, b, c, d, e, f]`:
    /// a point `(x, y)` goes to `(a x + c y + e, b x + d y + f)`), as a merge takes a shape.
    #[must_use]
    pub fn filled_contours(&self, at: [f64; 6]) -> Vec<Contour> {
        let map = |p: Point| mapped(at, p);
        self.parts
            .iter()
            .filter(|part| part.fill != PathFill::None)
            .flat_map(|part| part.contours.iter())
            .map(|contour| contour.mapped(&map))
            .collect()
    }

    /// The kind of segment `s`.
    #[must_use]
    pub fn segment_kind(&self, s: SegmentRef) -> Option<SegmentKind> {
        match self.contour(s.part, s.contour)?.segments.get(s.segment)? {
            Segment::Line { .. } => Some(SegmentKind::Straight),
            Segment::Curve { .. } => Some(SegmentKind::Curved),
        }
    }

    /// Vertex `n` moved to `to`, its handles moved with it; a straight segment on one side of a
    /// vertex with a curve on the other becomes the curve that draws it before the move.
    pub fn move_node(&mut self, n: NodeRef, to: Point) -> Result<(), EditError> {
        let c = self
            .contour_mut(n.part, n.contour)
            .ok_or(EditError::NotFound)?;
        let from = c.node(n.node).ok_or(EditError::NotFound)?;
        let d = sub(to, from);
        // A straight segment beside a curve at the vertex bends with it: PowerPoint 16.114 drew a
        // rounded rectangle's top edge as a curve once the vertex between it and a corner's arc
        // was dragged, the edge's handles a third of the way along it and the one at the vertex
        // moved with it (`testing/powerpoint-probes/shape-editing`); between two straight
        // segments, as at a rectangle's corner, both stay straight.
        let sides = [c.arriving(n.node), c.leaving(n.node)];
        let curved = |s: Option<usize>| {
            s.and_then(|i| c.segments.get(i))
                .is_some_and(|seg| matches!(seg, Segment::Curve { .. }))
        };
        if curved(sides[0]) != curved(sides[1]) {
            for index in sides.into_iter().flatten() {
                curve_segment(c, index);
            }
        }
        for side in [HandleSide::Before, HandleSide::After] {
            if let Some(h) = c.handle_mut(n.node, side) {
                *h = add(*h, d);
            }
        }
        c.set_node(n.node, to);
        Ok(())
    }

    /// The handle on `side` of vertex `n` moved to `to`, a straight segment there first made the
    /// curve that draws it. On a smooth vertex the opposite
    /// handle turns to the opposite direction at the same length; on a straight vertex it
    /// turns to the opposite direction and keeps its own length; a corner's other handle stays.
    pub fn move_handle(
        &mut self,
        n: NodeRef,
        side: HandleSide,
        to: Point,
    ) -> Result<(), EditError> {
        let c = self
            .contour_mut(n.part, n.contour)
            .ok_or(EditError::NotFound)?;
        let at = c.node(n.node).ok_or(EditError::NotFound)?;
        let kind = c.kinds.get(n.node).copied().unwrap_or(NodeKind::Corner);
        let index = match side {
            HandleSide::Before => c.arriving(n.node),
            HandleSide::After => c.leaving(n.node),
        };
        curve_segment(c, index.ok_or(EditError::NotFound)?);
        *c.handle_mut(n.node, side).ok_or(EditError::NotFound)? = to;
        let other = match side {
            HandleSide::Before => HandleSide::After,
            HandleSide::After => HandleSide::Before,
        };
        let d = sub(to, at);
        let ld = len(d);
        if let Some(h) = c.handle_mut(n.node, other)
            && ld > 0.0
        {
            let length = match kind {
                NodeKind::Smooth => ld,
                NodeKind::Straight => len(sub(*h, at)),
                NodeKind::Corner => return Ok(()),
            };
            *h = (at.0 - d.0 / ld * length, at.1 - d.1 / ld * length);
        }
        Ok(())
    }

    /// A vertex added on segment `s`, `t` of the way along it, splitting it in two of its own
    /// kind; the new vertex is smooth on a curve and a corner on a line. A curve bends anew about
    /// it: the new vertex, the one after it and the near side of the one before it take the
    /// handles [`bend`] gives, as PowerPoint 16.114 wrote an ellipse with a vertex added. Answers
    /// the new vertex.
    pub fn insert_node(&mut self, s: SegmentRef, t: f64) -> Result<NodeRef, EditError> {
        let c = self
            .contour_mut(s.part, s.contour)
            .ok_or(EditError::NotFound)?;
        let from = c.segment_start(s.segment).ok_or(EditError::NotFound)?;
        let seg = *c.segments.get(s.segment).ok_or(EditError::NotFound)?;
        let node = s.segment + 1;
        let place = seg.point_at(from, t.clamp(0.0, 1.0));
        let (first, kind) = match seg {
            Segment::Line { .. } => (Segment::Line { end: place }, NodeKind::Corner),
            Segment::Curve { control1, .. } => (
                Segment::Curve {
                    control1,
                    control2: place,
                    end: place,
                },
                NodeKind::Smooth,
            ),
        };
        c.segments[s.segment] = first;
        c.segments.insert(node, seg);
        c.kinds.insert(node, kind);
        if kind == NodeKind::Smooth {
            bend(c, s.segment, &[HandleSide::After]);
            bend(c, node, &BOTH);
            let next = c.beside(node, HandleSide::After);
            bend(c, next, &BOTH);
        }
        Ok(NodeRef {
            part: s.part,
            contour: s.contour,
            node,
        })
    }

    /// Vertex `n` deleted: an end of an open contour takes its segment with it; any other
    /// vertex joins its two segments into one, a line where both were lines and otherwise a
    /// curve keeping the outer handles.
    pub fn delete_node(&mut self, n: NodeRef) -> Result<(), EditError> {
        let c = self
            .contour_mut(n.part, n.contour)
            .ok_or(EditError::NotFound)?;
        let count = c.node_count();
        if n.node >= count {
            return Err(EditError::NotFound);
        }
        if count <= 2 {
            return Err(EditError::TooFewNodes);
        }
        if !c.closed && n.node == 0 {
            let first = c.segments.remove(0);
            c.start = first.end();
            c.kinds.remove(0);
            return Ok(());
        }
        if !c.closed && n.node == count - 1 {
            c.segments.pop();
            c.kinds.pop();
            return Ok(());
        }
        let mut node = n.node;
        if c.closed && node == 0 {
            // The start of a closed contour: the contour is made to start at the vertex after
            // it, which leaves the deleted vertex its last.
            rotate(c, 1);
            node = count - 1;
        }
        let arriving = c.arriving(node).ok_or(EditError::NotFound)?;
        let leaving = c.leaving(node).ok_or(EditError::NotFound)?;
        let from = c.segment_start(arriving).ok_or(EditError::NotFound)?;
        let (before, after) = (c.segments[arriving], c.segments[leaving]);
        let end = after.end();
        let joined = match (before, after) {
            (Segment::Line { .. }, Segment::Line { .. }) => Segment::Line { end },
            _ => Segment::Curve {
                control1: match before {
                    Segment::Curve { control1, .. } => control1,
                    Segment::Line { .. } => from,
                },
                control2: match after {
                    Segment::Curve { control2, .. } => control2,
                    Segment::Line { .. } => end,
                },
                end,
            },
        };
        c.segments[arriving] = joined;
        c.segments.remove(leaving);
        c.kinds.remove(node);
        if c.closed
            && let Some(last) = c.segments.last_mut()
        {
            *last.end_mut() = c.start;
        }
        Ok(())
    }

    /// Segment `s`, pressed `t` of the way along it, dragged there by `by`: a vertex is added at the
    /// place and moved. On a curve it keeps its handles, moved with it, and the vertex before it
    /// takes the handles [`bend`] gives with the added one at its new place. On a straight segment
    /// the half before the vertex becomes the curve that drew it and the half after stays
    /// straight. PowerPoint 16.114 wrote an ellipse and a rectangle's top edge so. Answers the new
    /// vertex.
    pub fn pull_segment(&mut self, s: SegmentRef, t: f64, by: Point) -> Result<NodeRef, EditError> {
        let straight = self.segment_kind(s) == Some(SegmentKind::Straight);
        let added = self.insert_node(s, t)?;
        let c = self
            .contour_mut(s.part, s.contour)
            .ok_or(EditError::NotFound)?;
        let to = add(c.node(added.node).ok_or(EditError::NotFound)?, by);
        if !straight {
            c.set_node(added.node, to);
            bend(c, added.node, &BOTH);
            bend(c, s.segment, &BOTH);
            return Ok(added);
        }
        curve_segment(c, s.segment);
        if let Some(h) = c.handle_mut(added.node, HandleSide::Before) {
            *h = add(*h, by);
        }
        c.set_node(added.node, to);
        Ok(added)
    }

    /// The segment that leaves vertex `n`.
    #[must_use]
    pub fn segment_after(&self, n: NodeRef) -> Option<SegmentRef> {
        let segment = self.contour(n.part, n.contour)?.leaving(n.node)?;
        Some(SegmentRef {
            part: n.part,
            contour: n.contour,
            segment,
        })
    }

    /// Segment `s` of a closed contour taken out: the contour opens at the vertex the segment
    /// leaves ([`EditPath::open_at`]) and starts at the one it led to. An open contour keeps its
    /// segments (PowerPoint 16.114 dims the row on one).
    pub fn delete_segment(&mut self, s: SegmentRef) -> Result<(), EditError> {
        let c = self.contour(s.part, s.contour).ok_or(EditError::NotFound)?;
        if s.segment >= c.segments.len() {
            return Err(EditError::NotFound);
        }
        if c.closed && c.segments.len() < 2 {
            return Err(EditError::TooFewNodes);
        }
        self.open_at(NodeRef {
            part: s.part,
            contour: s.contour,
            node: s.segment,
        })?;
        let c = self
            .contour_mut(s.part, s.contour)
            .ok_or(EditError::NotFound)?;
        c.start = c.segments.remove(0).end();
        c.kinds.remove(0);
        Ok(())
    }

    /// Vertex `n` given `kind`. A smooth vertex turns its handles onto the line between them
    /// at their mean length, a straight segment beside it first curved as
    /// [`EditPath::set_segment`] curves one; a straight vertex turns them onto that line keeping
    /// their lengths, a straight segment beside a curve becoming the curve that draws it, and
    /// between two straight segments leaves both as they are.
    pub fn set_kind(&mut self, n: NodeRef, kind: NodeKind) -> Result<(), EditError> {
        let c = self
            .contour_mut(n.part, n.contour)
            .ok_or(EditError::NotFound)?;
        let at = c.node(n.node).ok_or(EditError::NotFound)?;
        let sides = [c.arriving(n.node), c.leaving(n.node)];
        let straight = |s: Option<usize>| {
            s.and_then(|i| c.segments.get(i))
                .is_some_and(|seg| matches!(seg, Segment::Line { .. }))
        };
        let turned = match kind {
            NodeKind::Corner => false,
            NodeKind::Smooth => true,
            NodeKind::Straight => !sides.into_iter().all(straight),
        };
        if turned {
            if kind == NodeKind::Smooth {
                // Both read the vertices alone, so one curved does not change the other.
                for index in sides.into_iter().flatten() {
                    fit_segment(c, index);
                }
            }
            for index in sides.into_iter().flatten() {
                curve_segment(c, index);
            }
            let (Some(b), Some(a)) = (
                c.handle(n.node, HandleSide::Before),
                c.handle(n.node, HandleSide::After),
            ) else {
                // An end of an open contour has one handle and nothing to turn.
                set_kind_only(c, n.node, kind);
                return Ok(());
            };
            let dir = sub(a, b);
            let ld = len(dir);
            if ld > 0.0 {
                let u = (dir.0 / ld, dir.1 / ld);
                let (lb, la) = (len(sub(b, at)), len(sub(a, at)));
                let (lb, la) = match kind {
                    NodeKind::Smooth => ((lb + la) / 2.0, (lb + la) / 2.0),
                    _ => (lb, la),
                };
                if let Some(h) = c.handle_mut(n.node, HandleSide::Before) {
                    *h = (at.0 - u.0 * lb, at.1 - u.1 * lb);
                }
                if let Some(h) = c.handle_mut(n.node, HandleSide::After) {
                    *h = (at.0 + u.0 * la, at.1 + u.1 * la);
                }
            }
        }
        set_kind_only(c, n.node, kind);
        Ok(())
    }

    /// Segment `s` drawn as `kind`: a line made curved bends through its ends along the line
    /// between the vertices beside each, its controls a sixth of that line from the end
    /// (PowerPoint 16.114 wrote a rectangle's top edge so); a curve made straight drops its
    /// controls.
    pub fn set_segment(&mut self, s: SegmentRef, kind: SegmentKind) -> Result<(), EditError> {
        let c = self
            .contour_mut(s.part, s.contour)
            .ok_or(EditError::NotFound)?;
        let seg = *c.segments.get(s.segment).ok_or(EditError::NotFound)?;
        match kind {
            SegmentKind::Curved => fit_segment(c, s.segment),
            SegmentKind::Straight => {
                c.segments[s.segment] = Segment::Line { end: seg.end() };
            }
        }
        Ok(())
    }

    /// The closed contour of vertex `n` opened there: the vertex becomes the contour's two ends,
    /// the first where it stood and the last [`OPENED_BY`] right of it and below it, so the two
    /// can be told apart. The segment that leads to the last keeps its controls where it was a
    /// curve, and becomes one whose control there stands on it where it was a line, as PowerPoint
    /// 16.114 wrote an ellipse and a rectangle opened.
    pub fn open_at(&mut self, n: NodeRef) -> Result<(), EditError> {
        let c = self
            .contour_mut(n.part, n.contour)
            .ok_or(EditError::NotFound)?;
        if !c.closed {
            return Err(EditError::AlreadyThere);
        }
        if n.node >= c.node_count() {
            return Err(EditError::NotFound);
        }
        rotate(c, n.node);
        c.closed = false;
        if let Some(last) = c.segments.len().checked_sub(1) {
            let line = matches!(c.segments[last], Segment::Line { .. });
            curve_segment(c, last);
            if let Segment::Curve { control2, end, .. } = &mut c.segments[last] {
                *end = add(*end, (OPENED_BY, OPENED_BY));
                if line {
                    *control2 = *end;
                }
            }
        }
        let k = c.kinds.first().copied().unwrap_or(NodeKind::Corner);
        c.kinds.push(k);
        Ok(())
    }

    /// The open contour of `n` closed: its ends joined by a straight segment, or made one
    /// vertex where they already meet.
    pub fn close(&mut self, part: usize, contour: usize) -> Result<(), EditError> {
        let c = self.contour_mut(part, contour).ok_or(EditError::NotFound)?;
        if c.closed {
            return Err(EditError::AlreadyThere);
        }
        let end = c.segments.last().map_or(c.start, Segment::end);
        close_contour(c);
        if same(end, c.start) {
            c.kinds.pop();
        }
        Ok(())
    }

    /// The segment nearest `p` within `tolerance`, with how far along it the nearest point
    /// lies and the distance to it; `None` where no segment comes that near.
    #[must_use]
    pub fn nearest_segment(&self, p: Point, tolerance: f64) -> Option<(SegmentRef, f64, f64)> {
        self.nearest_segment_on(IDENTITY, p, tolerance)
    }

    /// [`EditPath::nearest_segment`] of the paths as the affine `at` maps them, `p` and
    /// `tolerance` in the space it maps to; how far along the segment holds in the path's own
    /// units too, an affine keeping a Bézier curve's parameter.
    #[must_use]
    pub fn nearest_segment_on(
        &self,
        at: [f64; 6],
        p: Point,
        tolerance: f64,
    ) -> Option<(SegmentRef, f64, f64)> {
        let map = |q: Point| mapped(at, q);
        let mut best: Option<(SegmentRef, f64, f64)> = None;
        for (pi, part) in self.parts.iter().enumerate() {
            for (ci, contour) in part.contours.iter().enumerate() {
                for (si, seg) in contour.segments.iter().enumerate() {
                    let Some(from) = contour.segment_start(si) else {
                        continue;
                    };
                    let (t, d) = nearest_on(&seg.mapped(&map), map(from), p);
                    if d <= tolerance && best.is_none_or(|b| d < b.2) {
                        best = Some((
                            SegmentRef {
                                part: pi,
                                contour: ci,
                                segment: si,
                            },
                            t,
                            d,
                        ));
                    }
                }
            }
        }
        best
    }
}

/// The affine that maps every point to itself.
const IDENTITY: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `p` mapped by the affine `[a, b, c, d, e, f]`: `(a x + c y + e, b x + d y + f)`.
fn mapped([a, b, c, d, e, f]: [f64; 6], p: Point) -> Point {
    (a * p.0 + c * p.1 + e, b * p.0 + d * p.1 + f)
}

/// The closed contour `c` made to start at its vertex `k`; it draws the same.
fn rotate(c: &mut Contour, k: usize) {
    if let Some(at) = c.node(k) {
        c.segments.rotate_left(k);
        c.kinds.rotate_left(k);
        c.start = at;
    }
}

fn set_kind_only(c: &mut Contour, i: usize, kind: NodeKind) {
    if let Some(k) = c.kinds.get_mut(i) {
        *k = kind;
    }
}

/// Segment `index` of `c` made a curve, its controls a third of the way from each end when it
/// was a line.
fn curve_segment(c: &mut Contour, index: usize) {
    let Some(from) = c.segment_start(index) else {
        return;
    };
    if let Some(seg) = c.segments.get_mut(index)
        && let Segment::Line { end } = *seg
    {
        *seg = Segment::Curve {
            control1: lerp(from, end, 1.0 / 3.0),
            control2: lerp(from, end, 2.0 / 3.0),
            end,
        };
    }
}

const BOTH: [HandleSide; 2] = [HandleSide::Before, HandleSide::After];

/// How far from vertex `i` of `c` its handles stand where it bends along the line between the
/// vertices beside it: a sixth of that line. At an end of an open contour the end itself is the
/// vertex beside it.
fn bent(c: &Contour, i: usize) -> Option<Point> {
    let before = c.node(c.beside(i, HandleSide::Before))?;
    let after = c.node(c.beside(i, HandleSide::After))?;
    let along = sub(after, before);
    Some((along.0 / 6.0, along.1 / 6.0))
}

/// Vertex `i` of `c` made to bend along the line between the vertices beside it, on the `sides`
/// where its segment is a curve.
fn bend(c: &mut Contour, i: usize, sides: &[HandleSide]) {
    let (Some(at), Some(by)) = (c.node(i), bent(c, i)) else {
        return;
    };
    for &side in sides {
        if let Some(h) = c.handle_mut(i, side) {
            *h = match side {
                HandleSide::Before => sub(at, by),
                HandleSide::After => add(at, by),
            };
        }
    }
}

/// Segment `index` of `c`, a line, made the curve that bends at its ends along the line between
/// the vertices beside each ([`bent`]).
pub(super) fn fit_segment(c: &mut Contour, index: usize) {
    let (Some(&Segment::Line { end }), Some(from)) =
        (c.segments.get(index), c.segment_start(index))
    else {
        return;
    };
    let to = c.beside(index, HandleSide::After);
    let (Some(leaves), Some(arrives)) = (bent(c, index), bent(c, to)) else {
        return;
    };
    c.segments[index] = Segment::Curve {
        control1: add(from, leaves),
        control2: sub(end, arrives),
        end,
    };
}

/// How far, in EMU on each axis, the last end of an opened contour stands from the first
/// (PowerPoint 16.114: a tenth of an inch).
const OPENED_BY: f64 = 91_440.0;

/// How finely a curve is sampled before the nearest sample is refined.
const NEAREST_SAMPLES: usize = 32;

/// Refinements of the nearest sample's interval, each halving it.
const NEAREST_REFINEMENTS: usize = 24;

/// How far along `seg` from `from` the point nearest `p` lies, and its distance.
fn nearest_on(seg: &Segment, from: Point, p: Point) -> (f64, f64) {
    if let Segment::Line { end } = *seg {
        let d = sub(end, from);
        let l2 = d.0 * d.0 + d.1 * d.1;
        let t = if l2 > 0.0 {
            (((p.0 - from.0) * d.0 + (p.1 - from.1) * d.1) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        return (t, len(sub(lerp(from, end, t), p)));
    }
    let dist = |t: f64| len(sub(seg.point_at(from, t), p));
    let step = 1.0 / NEAREST_SAMPLES as f64;
    let mut best = (0.0, dist(0.0));
    for i in 1..=NEAREST_SAMPLES {
        let t = i as f64 * step;
        let d = dist(t);
        if d < best.1 {
            best = (t, d);
        }
    }
    let mut half = step;
    for _ in 0..NEAREST_REFINEMENTS {
        half /= 2.0;
        for t in [best.0 - half, best.0 + half] {
            if (0.0..=1.0).contains(&t) {
                let d = dist(t);
                if d < best.1 {
                    best = (t, d);
                }
            }
        }
    }
    best
}
