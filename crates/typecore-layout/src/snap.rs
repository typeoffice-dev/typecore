//! Snap candidates for a dragged box: the edges and centres of the other boxes it lines up
//! with, and the gaps it would make equal to a gap beside it or between two others.
//!
//! [`SnapTargets`] is built once when a drag starts, from the boxes that stay put (the other
//! elements of the slide and the slide itself), and keeps their edges and the gaps between
//! neighbours. [`SnapTargets::snap`] is then asked on every pointer move with where the
//! dragged box would be and how near counts, and answers how far to move it on each axis and
//! the guides to draw. Lengths are in whatever unit the boxes are given in.
//!
//! Which of these PowerPoint shows, and how near it snaps, is a reading the editor's design
//! leaves open (`slideglance-editor` interactions.md, 「스마트 안내선」); the tolerance is the
//! caller's.

/// A box, from its top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SnapRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl SnapRect {
    fn span(&self, axis: SnapAxis) -> (f64, f64) {
        match axis {
            SnapAxis::X => (self.x, self.x + self.width),
            SnapAxis::Y => (self.y, self.y + self.height),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SnapAxis {
    X,
    Y,
}

impl SnapAxis {
    fn across(self) -> Self {
        match self {
            SnapAxis::X => SnapAxis::Y,
            SnapAxis::Y => SnapAxis::X,
        }
    }
}

/// Which line of a box lines up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// The left or top edge.
    Start,
    Centre,
    /// The right or bottom edge.
    End,
}

/// One guide to draw once the dragged box is moved by the snap.
#[derive(Debug, Clone, PartialEq)]
pub enum Guide {
    /// The dragged box's `moving` line lines up with a target's `target` line at `at` along
    /// the axis, the guide running from `from` to `to` across it, over both boxes.
    Align {
        at: f64,
        moving: Line,
        target: Line,
        from: f64,
        to: f64,
    },
    /// The dragged box sits `gap` from a neighbour, the same as the gaps `spans` mark: each
    /// a start and an end along the axis and a position across it to draw at, the dragged
    /// box's own gaps first.
    EqualGap {
        gap: f64,
        spans: Vec<(f64, f64, f64)>,
    },
}

/// How far to move the dragged box on one axis and what lines it up there.
#[derive(Debug, Clone, PartialEq)]
pub struct AxisSnap {
    pub delta: f64,
    pub guides: Vec<Guide>,
}

/// The snap on each axis; `None` on an axis nothing is near enough on.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Snap {
    pub x: Option<AxisSnap>,
    pub y: Option<AxisSnap>,
}

/// The gap between two boxes that overlap across an axis and have nothing between them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Gap {
    /// Where the first box ends and the second starts along the axis.
    start: f64,
    end: f64,
    /// The middle of the overlap across the axis, where the gap is drawn.
    across: f64,
}

/// The boxes a drag snaps to, with the gaps between neighbours, kept for the drag.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SnapTargets {
    rects: Vec<SnapRect>,
    gaps_x: Vec<Gap>,
    gaps_y: Vec<Gap>,
}

/// Two lengths within this of each other are one length: a gap measured in floating point.
const SAME: f64 = 1e-6;

impl SnapTargets {
    /// The targets `rects`. This finds the gaps between every pair of boxes that overlap
    /// across an axis with no third box between them: quadratic in the count, once a drag.
    #[must_use]
    pub fn new(rects: &[SnapRect]) -> Self {
        SnapTargets {
            rects: rects.to_vec(),
            gaps_x: gaps(rects, SnapAxis::X),
            gaps_y: gaps(rects, SnapAxis::Y),
        }
    }

    /// The snap for the dragged box at `moving`, each candidate within `tolerance` of where
    /// it is: on each axis the move that brings a line of it onto a target's line, or a gap
    /// beside it equal to the gap on its other side or to a gap between two targets,
    /// whichever is nearest, with every guide that move makes true. Linear in the targets
    /// and their gaps.
    #[must_use]
    pub fn snap(&self, moving: SnapRect, tolerance: f64) -> Snap {
        Snap {
            x: self.axis(moving, tolerance, SnapAxis::X),
            y: self.axis(moving, tolerance, SnapAxis::Y),
        }
    }

    fn axis(&self, moving: SnapRect, tolerance: f64, axis: SnapAxis) -> Option<AxisSnap> {
        let mut candidates: Vec<f64> = Vec::new();
        let (m0, m1) = moving.span(axis);
        let lines = |(a, b): (f64, f64)| {
            [
                (Line::Start, a),
                (Line::Centre, (a + b) / 2.0),
                (Line::End, b),
            ]
        };
        for r in &self.rects {
            for (ml, mv) in lines((m0, m1)) {
                for (tl, tv) in lines(r.span(axis)) {
                    if aligns(ml, tl) && (tv - mv).abs() <= tolerance {
                        candidates.push(tv - mv);
                    }
                }
            }
        }
        candidates.extend(
            self.gap_moves(moving, axis)
                .into_iter()
                .filter(|d| d.abs() <= tolerance),
        );
        let delta = candidates
            .into_iter()
            .min_by(|a, b| a.abs().total_cmp(&b.abs()).then(a.total_cmp(b)))?;
        let placed = shifted(moving, axis, delta);
        Some(AxisSnap {
            delta,
            guides: self.guides(placed, axis),
        })
    }

    /// The moves that make a gap beside the box equal: between its nearest neighbours on
    /// either side, and to a gap between two targets beside one neighbour.
    fn gap_moves(&self, moving: SnapRect, axis: SnapAxis) -> Vec<f64> {
        let (before, after) = self.neighbours(moving, axis);
        let (m0, m1) = moving.span(axis);
        let mut out = Vec::new();
        if let (Some(b), Some(a)) = (before, after) {
            // Centred between the two.
            let (b1, a0) = (b.span(axis).1, a.span(axis).0);
            out.push((b1 + a0 - (m1 - m0)) / 2.0 - m0);
        }
        for gap in self.gaps(axis) {
            let g = gap.end - gap.start;
            if let Some(b) = before {
                out.push(b.span(axis).1 + g - m0);
            }
            if let Some(a) = after {
                out.push(a.span(axis).0 - g - m1);
            }
        }
        out
    }

    fn gaps(&self, axis: SnapAxis) -> &[Gap] {
        match axis {
            SnapAxis::X => &self.gaps_x,
            SnapAxis::Y => &self.gaps_y,
        }
    }

    /// The nearest target ending before the box starts and the nearest starting after it ends,
    /// along `axis`, of those overlapping it across.
    fn neighbours(
        &self,
        moving: SnapRect,
        axis: SnapAxis,
    ) -> (Option<&SnapRect>, Option<&SnapRect>) {
        let (m0, m1) = moving.span(axis);
        let mut before: Option<&SnapRect> = None;
        let mut after: Option<&SnapRect> = None;
        for r in &self.rects {
            if !overlaps(r.span(axis.across()), moving.span(axis.across())) {
                continue;
            }
            let (r0, r1) = r.span(axis);
            if r1 <= m0 + SAME && before.is_none_or(|b| r1 > b.span(axis).1) {
                before = Some(r);
            }
            if r0 >= m1 - SAME && after.is_none_or(|a| r0 < a.span(axis).0) {
                after = Some(r);
            }
        }
        (before, after)
    }

    /// Every guide true of the box at `placed` on `axis`.
    fn guides(&self, placed: SnapRect, axis: SnapAxis) -> Vec<Guide> {
        let mut out = Vec::new();
        let (m0, m1) = placed.span(axis);
        let lines = |(a, b): (f64, f64)| {
            [
                (Line::Start, a),
                (Line::Centre, (a + b) / 2.0),
                (Line::End, b),
            ]
        };
        for r in &self.rects {
            for (ml, mv) in lines((m0, m1)) {
                for (tl, tv) in lines(r.span(axis)) {
                    if aligns(ml, tl) && (tv - mv).abs() <= SAME {
                        let (a, b) = (placed.span(axis.across()), r.span(axis.across()));
                        out.push(Guide::Align {
                            at: tv,
                            moving: ml,
                            target: tl,
                            from: a.0.min(b.0),
                            to: a.1.max(b.1),
                        });
                    }
                }
            }
        }
        let (before, after) = self.neighbours(placed, axis);
        let across = |r: &SnapRect| {
            let (a, b) = (placed.span(axis.across()), r.span(axis.across()));
            (a.0.max(b.0) + a.1.min(b.1)) / 2.0
        };
        let own: Vec<(f64, f64, f64)> = [
            before.map(|b| (b.span(axis).1, m0, across(b))),
            after.map(|a| (m1, a.span(axis).0, across(a))),
        ]
        .into_iter()
        .flatten()
        .collect();
        let equal = |g: f64, spans: &mut Vec<(f64, f64, f64)>| {
            spans.extend(
                self.gaps(axis)
                    .iter()
                    .filter(|gap| ((gap.end - gap.start) - g).abs() <= SAME)
                    .map(|gap| (gap.start, gap.end, gap.across)),
            );
        };
        match own.as_slice() {
            // Centred between its neighbours: one guide for both gaps and any equal to them.
            [a, b] if ((a.1 - a.0) - (b.1 - b.0)).abs() <= SAME => {
                let mut spans = vec![*a, *b];
                equal(a.1 - a.0, &mut spans);
                out.push(Guide::EqualGap {
                    gap: a.1 - a.0,
                    spans,
                });
            }
            _ => {
                for &gap in &own {
                    let mut spans = vec![gap];
                    equal(gap.1 - gap.0, &mut spans);
                    if spans.len() > 1 {
                        out.push(Guide::EqualGap {
                            gap: gap.1 - gap.0,
                            spans,
                        });
                    }
                }
            }
        }
        out
    }
}

/// Edges line up with edges and centres with centres.
fn aligns(a: Line, b: Line) -> bool {
    (a == Line::Centre) == (b == Line::Centre)
}

fn overlaps(a: (f64, f64), b: (f64, f64)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

fn shifted(r: SnapRect, axis: SnapAxis, by: f64) -> SnapRect {
    match axis {
        SnapAxis::X => SnapRect { x: r.x + by, ..r },
        SnapAxis::Y => SnapRect { y: r.y + by, ..r },
    }
}

/// The gaps along `axis` between every two boxes that overlap across it with no box between
/// them that overlaps both.
fn gaps(rects: &[SnapRect], axis: SnapAxis) -> Vec<Gap> {
    let mut out = Vec::new();
    for a in rects {
        for b in rects {
            let ((_, a1), (b0, _)) = (a.span(axis), b.span(axis));
            if b0 < a1 - SAME {
                continue;
            }
            let (ax, bx) = (a.span(axis.across()), b.span(axis.across()));
            if !overlaps(ax, bx) {
                continue;
            }
            let shared = (ax.0.max(bx.0), ax.1.min(bx.1));
            let blocked = rects.iter().any(|c| {
                let (c0, c1) = c.span(axis);
                c0 < b0 && c1 > a1 && overlaps(c.span(axis.across()), shared)
            });
            if !blocked && b0 - a1 > SAME {
                out.push(Gap {
                    start: a1,
                    end: b0,
                    across: (shared.0 + shared.1) / 2.0,
                });
            }
        }
    }
    out
}
