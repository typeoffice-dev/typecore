//! An outline moved into its solid as a bevel runs inward: where each of its edges goes, and where
//! one ends because its neighbours meet.
//!
//! PowerPoint 16.114 ends a bevel at the ridge where it meets the one across from it, at the tip
//! of an arm and round a corner tighter than the bevel is wide as well as along a narrow bar
//! (`testing/powerpoint-probes/three-d-kinds`, `bevels`, `lines` and `flats`).

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use super::body::normals;
use crate::polygons::Polygon;

type Place = (f64, f64);

/// How far apart two places stand that are one, in px, and how far short of opposite the
/// directions of two edges are that run against each other.
const SAME: f64 = 1e-9;

/// An edge between two distances from the outline over which its ends move evenly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Span {
    pub from: f64,
    pub to: f64,
    /// Its start and its end, at either distance.
    pub starts: (Place, Place),
    pub ends: (Place, Place),
}

impl Span {
    /// The edge `at` px from the outline.
    pub(super) fn at(&self, at: f64) -> (Place, Place) {
        let run = self.to - self.from;
        let f = if run > 0.0 {
            ((at - self.from) / run).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let between = |a: Place, b: Place| (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f);
        (
            between(self.starts.0, self.starts.1),
            between(self.ends.0, self.ends.1),
        )
    }
}

/// An outline on its way into the solid.
pub(super) struct Wave {
    /// The way of each edge, in the order of the outline.
    pub edges: Vec<Vec<Span>>,
    /// The outline where the way ends; empty where its edges met before.
    pub inner: Polygon,
}

/// A corner of the moving outline: where it was, how far in, and how it moves from there on.
#[derive(Clone, Copy)]
struct Corner {
    at: Place,
    since: f64,
    along: Place,
}

impl Corner {
    /// The corner between edges facing `before` and `after`, at `at` when the outline is `since`
    /// px in.
    fn new(at: Place, since: f64, before: Place, after: Place) -> Self {
        let apart = (1.0 + before.0 * after.0 + before.1 * after.1).max(SAME);
        Self {
            at,
            since,
            along: (-(before.0 + after.0) / apart, -(before.1 + after.1) / apart),
        }
    }

    fn place(&self, at: f64) -> Place {
        let by = at - self.since;
        (self.at.0 + self.along.0 * by, self.at.1 + self.along.1 * by)
    }
}

/// An edge whose neighbours meet, how far in they do, and how often it had got a new neighbour
/// when that was found.
struct Meeting {
    at: f64,
    edge: usize,
    turn: u32,
}

impl PartialEq for Meeting {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Meeting {}

impl PartialOrd for Meeting {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Meeting {
    /// The nearest first in a heap that gives its greatest.
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .at
            .total_cmp(&self.at)
            .then(other.edge.cmp(&self.edge))
    }
}

/// The edges still on their way.
struct Front<'a> {
    outward: &'a [Place],
    /// The corner each edge starts at; it ends at the next one's.
    corners: Vec<Corner>,
    before: Vec<usize>,
    after: Vec<usize>,
    turns: Vec<u32>,
    left: usize,
    /// Since when each edge has had the neighbours it has; `None` for one that has ended.
    since: Vec<Option<f64>>,
    spans: Vec<Vec<Span>>,
    meetings: BinaryHeap<Meeting>,
}

/// `outline`, which faces out of its solid on the left of its run, moved `width` px in.
pub(super) fn wave(outline: &Polygon, width: f64) -> Wave {
    let count = outline.len();
    let outward = normals(outline, 1.0);
    let runs = |edge: &usize| {
        let ((ax, ay), (bx, by)) = (outline[*edge], outline[(edge + 1) % count]);
        libm::hypot(bx - ax, by - ay) > SAME
    };
    let edges: Vec<usize> = (0..count).filter(runs).collect();
    let mut front = Front {
        outward: &outward,
        corners: vec![Corner::new((0.0, 0.0), 0.0, (1.0, 0.0), (1.0, 0.0)); count],
        before: vec![0; count],
        after: vec![0; count],
        turns: vec![0; count],
        left: edges.len(),
        since: vec![None; count],
        spans: vec![Vec::new(); count],
        meetings: BinaryHeap::new(),
    };
    if edges.len() < 3 {
        return Wave {
            edges: front.spans,
            inner: Vec::new(),
        };
    }
    for (&before, &edge) in edges.iter().zip(edges.iter().cycle().skip(1)) {
        front.after[before] = edge;
        front.before[edge] = before;
        front.corners[edge] = Corner::new(outline[edge], 0.0, outward[before], outward[edge]);
        front.since[edge] = Some(0.0);
    }
    for &edge in &edges {
        front.expect(edge, 0.0);
    }
    while let Some(next) = front.meetings.pop() {
        if next.at >= width {
            break;
        }
        if front.since[next.edge].is_some() && front.turns[next.edge] == next.turn {
            front.meet(next.edge, next.at);
        }
    }
    let inner = edges
        .iter()
        .filter(|edge| front.since[**edge].is_some())
        .map(|edge| front.corners[*edge].place(width))
        .collect();
    front.finish(width);
    Wave {
        edges: front.spans,
        inner,
    }
}

impl Front<'_> {
    /// The two ends of `edge`, `at` px in.
    fn ends(&self, edge: usize, at: f64) -> (Place, Place) {
        (
            self.corners[edge].place(at),
            self.corners[self.after[edge]].place(at),
        )
    }

    /// Finds how far in the neighbours of `edge` meet, `at` px in now.
    fn expect(&mut self, edge: usize, at: f64) {
        let ((sx, sy), (ex, ey)) = self.ends(edge, at);
        let (ox, oy) = self.outward[edge];
        // The way the edge runs, which has its outward side on the left.
        let along = (-oy, ox);
        let (from, to) = (
            self.corners[edge].along,
            self.corners[self.after[edge]].along,
        );
        let length = (ex - sx) * along.0 + (ey - sy) * along.1;
        let grows = (to.0 - from.0) * along.0 + (to.1 - from.1) * along.1;
        let meet = if length <= SAME {
            if grows > 0.0 {
                return;
            }
            at
        } else if grows < 0.0 {
            at - length / grows
        } else {
            return;
        };
        self.meetings.push(Meeting {
            at: meet,
            edge,
            turn: self.turns[edge],
        });
    }

    /// Ends the span `edge` is on, `at` px in, and starts another.
    fn turn(&mut self, edge: usize, at: f64) {
        self.close(edge, at);
        self.since[edge] = Some(at);
        self.turns[edge] += 1;
    }

    /// Ends `edge`, `at` px in.
    fn end(&mut self, edge: usize, at: f64) {
        self.close(edge, at);
        self.since[edge] = None;
        self.left -= 1;
    }

    fn close(&mut self, edge: usize, at: f64) {
        let Some(from) = self.since[edge] else {
            return;
        };
        if at - from > SAME {
            let (near, far) = (self.ends(edge, from), self.ends(edge, at));
            self.spans[edge].push(Span {
                from,
                to: at,
                starts: (near.0, far.0),
                ends: (near.1, far.1),
            });
        }
    }

    /// The neighbours of `edge` meet, `at` px in.
    fn meet(&mut self, edge: usize, at: f64) {
        let (before, after) = (self.before[edge], self.after[edge]);
        if self.left <= 3 {
            for edge in [before, edge, after] {
                self.end(edge, at);
            }
            return;
        }
        let place = self.corners[edge].place(at);
        self.turn(before, at);
        self.turn(after, at);
        self.end(edge, at);
        self.join(before, after, place, at);
    }

    /// Has `after` follow `before`, which meet at `place`, `at` px in.
    fn join(&mut self, before: usize, after: usize, place: Place, at: f64) {
        self.after[before] = after;
        self.before[after] = before;
        let (o, e) = (self.outward[before], self.outward[after]);
        self.corners[after] = Corner::new(place, at, o, e);
        if self.left >= 3 && o.0 * e.0 + o.1 * e.1 < SAME - 1.0 {
            self.fold(before, after, at);
            return;
        }
        self.expect(before, at);
        self.expect(after, at);
    }

    /// Ends the shorter of `before` and `after`, which run back along each other from where they
    /// meet `at` px in, and the other as far as they do.
    fn fold(&mut self, before: usize, after: usize, at: f64) {
        let length = |((ax, ay), (bx, by)): (Place, Place)| libm::hypot(bx - ax, by - ay);
        // The corner between them moves no further: it stands where it is.
        self.corners[after].along = (0.0, 0.0);
        let (first, second) = (length(self.ends(before, at)), length(self.ends(after, at)));
        let (outer, next) = (self.before[before], self.after[after]);
        if (first - second).abs() <= SAME.sqrt() {
            let place = self.corners[before].place(at);
            self.end(before, at);
            self.end(after, at);
            if self.left < 3 {
                self.finish(at);
                return;
            }
            self.turn(outer, at);
            self.turn(next, at);
            self.join(outer, next, place, at);
        } else if first < second {
            let place = self.corners[before].place(at);
            self.end(before, at);
            if self.left < 3 {
                self.finish(at);
                return;
            }
            self.turn(outer, at);
            self.join(outer, after, place, at);
        } else {
            let place = self.corners[next].place(at);
            self.end(after, at);
            if self.left < 3 {
                self.finish(at);
                return;
            }
            self.turn(next, at);
            self.join(before, next, place, at);
        }
    }

    /// Ends every edge that is left, `at` px in.
    fn finish(&mut self, at: f64) {
        for edge in 0..self.since.len() {
            if self.since[edge].is_some() {
                self.end(edge, at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Place, b: Place) -> bool {
        (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6
    }

    /// Whether the edges of `wave` cover what lies between `outline` and its inner outline once.
    fn covers(outline: &Polygon, wave: &Wave) {
        let area = |ring: &[Place]| {
            ring.iter()
                .zip(ring.iter().cycle().skip(1))
                .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
                .sum::<f64>()
                / 2.0
        };
        let strips: f64 = wave
            .edges
            .iter()
            .flatten()
            .map(|span| area(&[span.starts.0, span.ends.0, span.ends.1, span.starts.1]))
            .sum();
        let want = area(outline) - area(&wave.inner);
        assert!((strips - want).abs() < 1e-6, "{strips} for {want}");
    }

    fn rect(w: f64, h: f64) -> Polygon {
        vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
    }

    #[test]
    fn a_rectangle_wider_than_two_bevels_keeps_its_face() {
        let outline = rect(100.0, 60.0);
        let wave = wave(&outline, 10.0);
        assert_eq!(wave.inner.len(), 4);
        assert!(near(wave.inner[0], (10.0, 10.0)) && near(wave.inner[2], (90.0, 50.0)));
        assert!(wave.edges.iter().all(|spans| spans.len() == 1));
        covers(&outline, &wave);
    }

    #[test]
    fn a_narrow_bar_ends_in_a_ridge_halfway_across() {
        let outline = rect(100.0, 4.0);
        let wave = wave(&outline, 10.0);
        assert!(wave.inner.is_empty(), "{:?}", wave.inner);
        for spans in &wave.edges {
            let last = spans.last().expect("every edge runs");
            assert!((last.to - 2.0).abs() < 1e-6, "{spans:?}");
        }
        let top = wave.edges[0].last().expect("a long edge");
        assert!(near(top.starts.1, (2.0, 2.0)) && near(top.ends.1, (98.0, 2.0)));
        covers(&outline, &wave);
    }

    #[test]
    fn a_corner_cut_short_leaves_the_edges_beside_it_to_meet() {
        let outline = vec![
            (0.0, 0.0),
            (98.0, 0.0),
            (100.0, 2.0),
            (100.0, 60.0),
            (0.0, 60.0),
        ];
        let wave = wave(&outline, 10.0);
        assert_eq!(wave.inner.len(), 4);
        assert!(wave.inner.iter().any(|&at| near(at, (90.0, 10.0))));
        let cut = wave.edges[1].last().expect("the cut corner");
        assert!(cut.to < 10.0 && near(cut.starts.1, cut.ends.1));
        assert_eq!((wave.edges[0].len(), wave.edges[2].len()), (2, 2));
        covers(&outline, &wave);
    }

    #[test]
    fn an_arm_ends_in_a_ridge_where_the_rest_goes_on() {
        // An arm 6 px wide out of the right side of a square, nearer its top.
        let outline = vec![
            (0.0, 0.0),
            (60.0, 0.0),
            (60.0, 20.0),
            (100.0, 20.0),
            (100.0, 26.0),
            (60.0, 26.0),
            (60.0, 60.0),
            (0.0, 60.0),
        ];
        let wave = wave(&outline, 10.0);
        // The side the arm stood on runs on in line above and below it.
        assert_eq!(wave.inner.len(), 5, "{:?}", wave.inner);
        assert!(wave.inner.iter().any(|&at| near(at, (50.0, 50.0))));
        let end = wave.edges[3].last().expect("the end of the arm");
        assert!((end.to - 3.0).abs() < 1e-6 && near(end.starts.1, (97.0, 23.0)));
        covers(&outline, &wave);
    }

    #[test]
    fn an_arm_flush_with_a_side_leaves_the_longer_side_running() {
        // An arm 6 px wide whose upper side runs on into that of the square.
        let outline = vec![
            (0.0, 0.0),
            (100.0, 0.0),
            (100.0, 6.0),
            (60.0, 6.0),
            (60.0, 60.0),
            (0.0, 60.0),
        ];
        let wave = wave(&outline, 10.0);
        assert_eq!(wave.inner.len(), 4, "{:?}", wave.inner);
        assert!(near(wave.inner[0], (10.0, 10.0)));
        covers(&outline, &wave);
    }

    #[test]
    fn the_outline_of_a_hole_moves_away_from_it() {
        let mut hole = rect(20.0, 20.0);
        hole.reverse();
        let wave = wave(&hole, 5.0);
        assert_eq!(wave.inner.len(), 4);
        assert!(wave.inner.iter().any(|&at| near(at, (-5.0, -5.0))));
        covers(&hole, &wave);
    }

    #[test]
    fn an_edge_of_no_length_runs_nowhere() {
        let outline = vec![
            (0.0, 0.0),
            (50.0, 0.0),
            (50.0, 0.0),
            (50.0, 50.0),
            (0.0, 50.0),
        ];
        let wave = wave(&outline, 10.0);
        assert!(wave.edges[1].is_empty());
        assert_eq!(wave.inner.len(), 4);
        covers(&outline, &wave);
    }
}
