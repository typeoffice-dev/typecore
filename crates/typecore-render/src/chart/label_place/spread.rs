//! Where the labels of a pie stand that find no room inside their slices.
//!
//! A label alone stands [`GAP`] off the rim, its nearest corner on the middle line of its slice, or its
//! middle where that line runs within 15 degrees of straight up, down or across. Of two that would lie
//! over one another one stays there and the other is taken to the end of a leader line, whether or not
//! the line is drawn: along the middle of its slice, then level to the middle of its box's side. The one
//! that needs the shorter line is taken, and of two that need the same the one whose slice comes first;
//! where taking one helps no more, two are taken at once. Since a label moves along its own slice alone,
//! a row of narrow slices close under a title may keep a label over another.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-3d`: 134 labels of flat pies in `outside`
//! stand 1.0 pt (the median) from the place found here for a label alone. PowerPoint draws none of the 91
//! of `crowded` over another; which of two it takes from its slice varies from slide to slide. Here none
//! lies over another either, and they stand 7.7 pt from PowerPoint's on average, 4.2 pt the median; with
//! each at its place alone 30 pairs lie over one another.

use super::Rim;

/// From the rim to the box of a label that stands alone, px.
const GAP: f64 = 3.0;
/// What boxes keep from one another, and one at the end of a line from the rim, px.
const CLEAR: f64 = 3.5;
/// The level stroke a leader line ends in, px.
const LEVEL: f64 = 6.0;
/// The lengths a leader line is tried at, px: from the first on by a step up to the longest.
const FIRST: f64 = 8.0;
const STEP: f64 = 4.0;
const LONGEST: f64 = 200.0;
/// What a label at the end of a line keeps from the edge of the chart, px.
const EDGE: f64 = 5.0;
/// The sine of the 15 degrees within which a middle line counts as straight.
const STRAIGHT: f64 = 0.258_819;
/// The most boxes that are compared with one another, those of `taken` with them: in a pie of more each
/// label stays at its place alone.
const MOST: usize = 64;
/// The most times a place of one label is compared with that of another in a pie, under 5 ms of them: once
/// that many are, no further label is taken from its slice.
const COMPARED: usize = 60_000;
/// Less than this is no gain.
const LEAST: f64 = 1e-6;

/// What a place costs: a box over another by the share of the smaller one that is covered, one nearer
/// than [`CLEAR`] by what it lacks, a line through a box, two lines across one another, and a line for
/// itself and by its length, which decides between places that are clear.
const OVER: (f64, f64) = (40.0, 60.0);
const NEAR: f64 = 5.0;
const STRUCK: f64 = 40.0;
const CROSSED: f64 = 20.0;
const LINE: f64 = 1.0;
const LINE_PER_PX: f64 = 0.01;

/// The box of a label, px of the page: its middle, and half its width and its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LabelBox {
    pub middle: (f64, f64),
    pub half: (f64, f64),
}

/// What a label outside its slice stands against, px of the page.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Outside {
    /// The rims of the pie's two faces, which are one on a flat pie.
    pub rims: [Rim; 2],
    /// The rim at the middle of the slice.
    pub from: (f64, f64),
    /// The way the middle line of the slice runs there, one long.
    pub way: (f64, f64),
}

/// The way of a leader line: from the rim to the elbow and level to the side of the label's box.
pub(crate) type LeaderWay = [(f64, f64); 3];

/// A place a label may take.
#[derive(Clone, Copy, Debug)]
struct Place {
    at: LabelBox,
    line: Option<LeaderWay>,
    cost: f64,
    /// The least box round the label and its line: the corner at its upper left and the other one.
    reach: [(f64, f64); 2],
}

impl Place {
    fn of(at: LabelBox, line: Option<LeaderWay>, cost: f64) -> Self {
        let mut reach = [
            (at.middle.0 - at.half.0, at.middle.1 - at.half.1),
            (at.middle.0 + at.half.0, at.middle.1 + at.half.1),
        ];
        for point in line.into_iter().flatten() {
            reach[0] = (reach[0].0.min(point.0), reach[0].1.min(point.1));
            reach[1] = (reach[1].0.max(point.0), reach[1].1.max(point.1));
        }
        Self {
            at,
            line,
            cost,
            reach,
        }
    }

    /// Whether the label or its line comes as near to `other` as [`CLEAR`].
    fn meets(&self, other: &Self) -> bool {
        let apart = |low: f64, high: f64| low - high >= CLEAR;
        let ([low, high], [from, to]) = (self.reach, other.reach);
        !(apart(from.0, high.0)
            || apart(low.0, to.0)
            || apart(from.1, high.1)
            || apart(low.1, to.1))
    }

    /// What it costs that one label stands here and another at `other`.
    fn beside(&self, other: &Self) -> f64 {
        if !self.meets(other) {
            return 0.0;
        }
        beside(self.at, other.at)
            + struck(self.line, other.at)
            + struck(other.line, self.at)
            + crossed(self.line, other.line)
    }
}

impl Outside {
    /// How far `at` stands off the pie, px; below zero where it lies over it.
    fn gap(&self, at: LabelBox) -> f64 {
        self.rims
            .iter()
            .map(|rim| {
                let beside = |a: f64, b: f64, half: f64| ((a - b).abs() - half).max(0.0);
                let (x, y) = (
                    beside(at.middle.0, rim.middle.0, at.half.0),
                    beside(at.middle.1, rim.middle.1, at.half.1),
                );
                let share = libm::hypot(x / rim.half.0, y / rim.half.1);
                if share > 0.0 {
                    libm::hypot(x, y) * (1.0 - 1.0 / share)
                } else {
                    -rim.half.0.min(rim.half.1)
                }
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// The middle of the box, `half` its width and its height, of a label that stands alone.
    pub(crate) fn alone(&self, half: (f64, f64)) -> (f64, f64) {
        let along = |far: f64| {
            (
                self.from.0 + far * self.way.0,
                self.from.1 + far * self.way.1,
            )
        };
        if self.way.0.abs().min(self.way.1.abs()) >= STRAIGHT {
            let corner = along(GAP);
            return (
                corner.0 + half.0 * self.way.0.signum(),
                corner.1 + half.1 * self.way.1.signum(),
            );
        }
        let (mut near, mut far) = (0.0, 2.0 * (half.0 + half.1 + GAP));
        for _ in 0..32 {
            let middle = f64::midpoint(near, far);
            let at = LabelBox {
                middle: along(middle),
                half,
            };
            if self.gap(at) < GAP {
                near = middle;
            } else {
                far = middle;
            }
        }
        along(far)
    }

    /// The places in a chart of `frame` px of a label whose box is `alone` where nothing is in its way,
    /// that one first.
    fn places(&self, alone: LabelBox, frame: (f64, f64)) -> Vec<Place> {
        let half = alone.half;
        let mut out = vec![Place::of(alone, None, 0.0)];
        let side = if self.way.0 < 0.0 { -1.0 } else { 1.0 };
        let sides: &[f64] = if self.way.0.abs() < STRAIGHT {
            &[side, -side]
        } else {
            &[side]
        };
        let holds = |at: f64, half: f64, far: f64| at - half >= EDGE && at + half <= far - EDGE;
        for step in 0..=((LONGEST - FIRST) / STEP) as usize {
            let length = FIRST + step as f64 * STEP;
            let elbow = (
                self.from.0 + length * self.way.0,
                self.from.1 + length * self.way.1,
            );
            for side in sides {
                let end = (elbow.0 + side * LEVEL, elbow.1);
                let at = LabelBox {
                    middle: (end.0 + side * half.0, end.1),
                    half,
                };
                if holds(at.middle.0, half.0, frame.0)
                    && holds(at.middle.1, half.1, frame.1)
                    && self.gap(at) >= CLEAR
                {
                    let line = Some([self.from, elbow, end]);
                    out.push(Place::of(at, line, LINE + LINE_PER_PX * length));
                }
            }
        }
        out
    }
}

/// What it costs that two boxes lie over or close to one another.
fn beside(a: LabelBox, b: LabelBox) -> f64 {
    let over = |p: f64, q: f64, sum: f64| sum - (p - q).abs();
    let (x, y) = (
        over(a.middle.0, b.middle.0, a.half.0 + b.half.0),
        over(a.middle.1, b.middle.1, a.half.1 + b.half.1),
    );
    if x > 0.0 && y > 0.0 {
        let smaller = 4.0 * (a.half.0 * a.half.1).min(b.half.0 * b.half.1);
        return OVER.0 + OVER.1 * (x * y / smaller.max(1e-9)).min(1.0);
    }
    let apart = libm::hypot((-x).max(0.0), (-y).max(0.0));
    NEAR * (1.0 - apart / CLEAR).max(0.0)
}

/// What it costs that `line` runs through `at`.
fn struck(line: Option<LeaderWay>, at: LabelBox) -> f64 {
    let through = |from: (f64, f64), to: (f64, f64)| {
        let mut part = (0.0f64, 1.0f64);
        for (start, way, low, high) in [
            (
                from.0,
                to.0 - from.0,
                at.middle.0 - at.half.0,
                at.middle.0 + at.half.0,
            ),
            (
                from.1,
                to.1 - from.1,
                at.middle.1 - at.half.1,
                at.middle.1 + at.half.1,
            ),
        ] {
            if way.abs() < 1e-9 {
                if start <= low || start >= high {
                    return false;
                }
                continue;
            }
            let (a, b) = ((low - start) / way, (high - start) / way);
            part = (part.0.max(a.min(b)), part.1.min(a.max(b)));
        }
        part.0 < part.1
    };
    match line {
        Some([a, b, c]) if through(a, b) || through(b, c) => STRUCK,
        _ => 0.0,
    }
}

/// What it costs that two leader lines run across one another.
fn crossed(one: Option<LeaderWay>, other: Option<LeaderWay>) -> f64 {
    let (Some(one), Some(other)) = (one, other) else {
        return 0.0;
    };
    let side = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| {
        (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
    };
    let cross = one.windows(2).any(|p| {
        other.windows(2).any(|q| {
            side(p[0], p[1], q[0]) * side(p[0], p[1], q[1]) < 0.0
                && side(q[0], q[1], p[0]) * side(q[0], q[1], p[1]) < 0.0
        })
    });
    if cross { CROSSED } else { 0.0 }
}

/// A label among those of its pie.
struct Label {
    /// The place it has, and what that costs while the others stand where they do.
    stand: Place,
    now: f64,
    /// Every place it may take with what that costs; empty until one is looked for.
    places: Vec<(Place, f64)>,
}

/// A label's place in its pie, a place it may take and what that costs.
type Move = (usize, Place, f64);

/// The labels of a pie that found no room inside their slices.
struct Labels<'a> {
    alone: &'a [(Outside, LabelBox)],
    taken: Vec<Place>,
    frame: (f64, f64),
    all: Vec<Label>,
    /// How many comparisons were made.
    compared: usize,
}

impl<'a> Labels<'a> {
    /// Each label where it stands alone.
    fn of(alone: &'a [(Outside, LabelBox)], taken: &[LabelBox], frame: (f64, f64)) -> Self {
        let stand = |at: &LabelBox| Place::of(*at, None, 0.0);
        let mut labels = Self {
            alone,
            taken: taken.iter().map(stand).collect(),
            frame,
            all: alone
                .iter()
                .map(|(_, at)| Label {
                    stand: stand(at),
                    now: 0.0,
                    places: Vec::new(),
                })
                .collect(),
            compared: 0,
        };
        for index in 0..alone.len() {
            labels.all[index].now = labels.cost(index, &labels.all[index].stand);
        }
        labels
    }

    /// What `place` costs the label `index` while the others stand where they do.
    fn cost(&self, index: usize, place: &Place) -> f64 {
        let others = self
            .all
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .map(|(_, other)| &other.stand);
        place.cost
            + others
                .chain(&self.taken)
                .map(|there| place.beside(there))
                .sum::<f64>()
    }

    fn spent(&self) -> bool {
        self.compared >= COMPARED
    }

    /// Finds the places of the label `index`, where that was not done yet.
    fn look(&mut self, index: usize) {
        if !self.all[index].places.is_empty() || self.spent() {
            return;
        }
        let (outside, alone) = &self.alone[index];
        let places: Vec<_> = outside
            .places(*alone, self.frame)
            .into_iter()
            .map(|place| (place, self.cost(index, &place)))
            .collect();
        self.compared += places.len() * (self.all.len() + self.taken.len());
        self.all[index].places = places;
    }

    /// The label whose move takes the most off the cost, of those in the way of another.
    fn one(&mut self) -> Option<Move> {
        let mut best = (LEAST, None);
        for index in 0..self.all.len() {
            if self.all[index].now <= LEAST {
                continue;
            }
            self.look(index);
            let label = &self.all[index];
            for (place, cost) in &label.places {
                if label.now - cost > best.0 + LEAST {
                    best = (label.now - cost, Some((index, *place, *cost)));
                }
            }
        }
        best.1
    }

    /// The two labels whose moves together take the most off the cost, one of them over something.
    fn two(&mut self) -> Option<[Move; 2]> {
        let mut best = (LEAST, None);
        for index in 0..self.all.len() {
            if self.all[index].now - self.all[index].stand.cost < CROSSED {
                continue;
            }
            for other in (0..self.all.len()).filter(|other| *other != index) {
                self.look(other);
                let (one, two) = (&self.all[index], &self.all[other]);
                let now = one.now + two.now - one.stand.beside(&two.stand);
                // What a place costs its label but for the other one of the two.
                let without = |label: &Label, other: &Place| -> Vec<f64> {
                    label
                        .places
                        .iter()
                        .map(|(place, cost)| cost - place.beside(other))
                        .collect()
                };
                let (ones, twos) = (without(one, &two.stand), without(two, &one.stand));
                // The sums of the pairs that are no better by themselves cost little.
                self.compared += ones.len() + twos.len() + ones.len() * twos.len() / 64;
                for ((to, _), a) in one.places.iter().zip(&ones) {
                    for ((too, _), b) in two.places.iter().zip(&twos) {
                        if now - a - b <= best.0 + LEAST {
                            continue;
                        }
                        self.compared += 1;
                        let both = to.beside(too);
                        if now - a - b - both > best.0 + LEAST {
                            let first = (index, *to, a + to.beside(&two.stand));
                            best = (now - a - b - both, Some([first, (other, *too, b + both)]));
                        }
                    }
                }
                if self.spent() {
                    return best.1;
                }
            }
        }
        best.1
    }

    /// Takes the label `moved` to a place that costs `now`.
    fn take(&mut self, (moved, to, now): Move) {
        let from = self.all[moved].stand;
        (self.all[moved].stand, self.all[moved].now) = (to, now);
        for (index, label) in self.all.iter_mut().enumerate() {
            if index == moved {
                continue;
            }
            self.compared += 2 * (1 + label.places.len());
            let change = |place: &Place| place.beside(&to) - place.beside(&from);
            label.now += change(&label.stand);
            for (place, cost) in &mut label.places {
                *cost += change(place);
            }
        }
    }
}

/// The labels taken to the end of a leader line so that no two of `labels` lie over one another, nor
/// one over a box of `taken`, in a chart of `frame` px: for each label, its box where it stands alone,
/// the middle the box moves to and its line; none for one that stays.
///
/// One label is taken after the other, and two at once where no single one makes it better. A label that
/// finds no clear place inside the chart's edges takes the one that covers least, which may be the one it
/// has. Only labels in the way of another are given places to choose from; with more than [`MOST`] boxes
/// every label stays, and after [`COMPARED`] comparisons the ones not taken yet do.
pub(crate) fn spread(
    labels: &[(Outside, LabelBox)],
    taken: &[LabelBox],
    frame: (f64, f64),
) -> Vec<Option<((f64, f64), LeaderWay)>> {
    if labels.len() + taken.len() > MOST {
        return vec![None; labels.len()];
    }
    let mut labels = Labels::of(labels, taken, frame);
    while !labels.spent() {
        if let Some(one) = labels.one() {
            labels.take(one);
        } else if let Some(two) = labels.two() {
            two.into_iter().for_each(|one| labels.take(one));
        } else {
            break;
        }
    }
    labels
        .all
        .into_iter()
        .map(|label| label.stand.line.map(|line| (label.stand.at.middle, line)))
        .collect()
}

#[cfg(test)]
mod tests;
