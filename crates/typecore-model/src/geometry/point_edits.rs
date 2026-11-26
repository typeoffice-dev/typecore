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
                        before: contour.handle(i, HandleSide::Before),
                        after: contour.handle(i, HandleSide::After),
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
        let [a, b, c, d, e, f] = at;
        let map = |p: Point| (a * p.0 + c * p.1 + e, b * p.0 + d * p.1 + f);
        self.parts
            .iter()
            .filter(|part| part.fill != PathFill::None)
            .flat_map(|part| part.contours.iter())
            .map(|contour| Contour {
                start: map(contour.start),
                segments: contour
                    .segments
                    .iter()
                    .map(|seg| match *seg {
                        Segment::Line { end } => Segment::Line { end: map(end) },
                        Segment::Curve {
                            control1,
                            control2,
                            end,
                        } => Segment::Curve {
                            control1: map(control1),
                            control2: map(control2),
                            end: map(end),
                        },
                    })
                    .collect(),
                kinds: contour.kinds.clone(),
                closed: contour.closed,
            })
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

    /// The handle on `side` of vertex `n` moved to `to`. On a smooth vertex the opposite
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
    /// kind; the new vertex is smooth on a curve and a corner on a line. Answers the new
    /// vertex.
    pub fn insert_node(&mut self, s: SegmentRef, t: f64) -> Result<NodeRef, EditError> {
        let c = self
            .contour_mut(s.part, s.contour)
            .ok_or(EditError::NotFound)?;
        let from = c.segment_start(s.segment).ok_or(EditError::NotFound)?;
        let seg = *c.segments.get(s.segment).ok_or(EditError::NotFound)?;
        let t = t.clamp(0.0, 1.0);
        let (first, second, kind) = match seg {
            Segment::Line { end } => {
                let m = lerp(from, end, t);
                (
                    Segment::Line { end: m },
                    Segment::Line { end },
                    NodeKind::Corner,
                )
            }
            Segment::Curve {
                control1,
                control2,
                end,
            } => {
                let (a, b, cc) = (
                    lerp(from, control1, t),
                    lerp(control1, control2, t),
                    lerp(control2, end, t),
                );
                let (d, e) = (lerp(a, b, t), lerp(b, cc, t));
                let m = lerp(d, e, t);
                (
                    Segment::Curve {
                        control1: a,
                        control2: d,
                        end: m,
                    },
                    Segment::Curve {
                        control1: e,
                        control2: cc,
                        end,
                    },
                    NodeKind::Smooth,
                )
            }
        };
        c.segments[s.segment] = first;
        c.segments.insert(s.segment + 1, second);
        c.kinds.insert(s.segment + 1, kind);
        Ok(NodeRef {
            part: s.part,
            contour: s.contour,
            node: s.segment + 1,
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

    /// Vertex `n` given `kind`. A smooth vertex turns its handles onto the line between them
    /// at their mean length; a straight one turns them onto that line keeping their lengths;
    /// a straight segment beside a vertex made smooth or straight becomes the curve that draws
    /// it, so the vertex has two handles to turn.
    pub fn set_kind(&mut self, n: NodeRef, kind: NodeKind) -> Result<(), EditError> {
        let c = self
            .contour_mut(n.part, n.contour)
            .ok_or(EditError::NotFound)?;
        let at = c.node(n.node).ok_or(EditError::NotFound)?;
        if kind != NodeKind::Corner {
            for index in [c.arriving(n.node), c.leaving(n.node)]
                .into_iter()
                .flatten()
            {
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

    /// Segment `s` drawn as `kind`: a line made curved takes its controls a third of the way
    /// from each end, so it draws the same line until a handle moves; a curve made straight
    /// drops its controls.
    pub fn set_segment(&mut self, s: SegmentRef, kind: SegmentKind) -> Result<(), EditError> {
        let c = self
            .contour_mut(s.part, s.contour)
            .ok_or(EditError::NotFound)?;
        let seg = *c.segments.get(s.segment).ok_or(EditError::NotFound)?;
        match kind {
            SegmentKind::Curved => curve_segment(c, s.segment),
            SegmentKind::Straight => {
                c.segments[s.segment] = Segment::Line { end: seg.end() };
            }
        }
        Ok(())
    }

    /// The closed contour of vertex `n` opened there: the vertex becomes the contour's two
    /// ends, both where it stood.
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
        let mut best: Option<(SegmentRef, f64, f64)> = None;
        for (pi, part) in self.parts.iter().enumerate() {
            for (ci, contour) in part.contours.iter().enumerate() {
                for (si, seg) in contour.segments.iter().enumerate() {
                    let Some(from) = contour.segment_start(si) else {
                        continue;
                    };
                    let (t, d) = nearest_on(seg, from, p);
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
