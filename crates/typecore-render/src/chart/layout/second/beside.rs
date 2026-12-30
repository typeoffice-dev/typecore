//! An axis of the second pair beside that of the first pair that runs the same way: what stands on the two sides
//! of the plot across them.

use crate::chart::context::Outset;
use crate::chart::layout::sides::SecondAxisSides;
use crate::chart::layout_metrics::{LABEL_TITLE_GAP, SECOND_AXIS_GAP};

/// What an axis of the first pair takes of the sides of the plot that stand across it: the near one, the left
/// or the foot, and the far one, the right or the top.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::chart::layout) struct FirstSide {
    /// Its labels band, without the gap a title adds.
    pub band: f64,
    /// What an axis beyond it stands clear of where it writes no labels: a tick mark's length of an axis of names.
    pub mark: f64,
    /// It has a title.
    pub titled: bool,
    /// Its line stands on the far side, and its labels do.
    pub far: bool,
    pub labels_far: bool,
}

/// An axis of the second pair before it stands beside the first pair's.
pub(super) struct SecondAxis {
    pub sides: SecondAxisSides,
    /// Its labels band, and the length of a tick mark of an axis of names that writes none.
    pub labels: f64,
    pub mark: f64,
    /// Its title, `(along the axis, across it)`, and what that takes across its side.
    pub title: Option<(f64, f64)>,
    pub title_band: f64,
    /// Its line stands nearer the plot than the first axis's.
    pub nearer: bool,
}

/// What stands on one side of the plot beyond the first axis's own band.
#[derive(Default)]
pub(super) struct SideStack {
    /// The first axis's labels band there, without its title's gap.
    first_labels: f64,
    /// The second axis's labels band there.
    pub labels: f64,
    /// Labels stand there, so a gap stands between each title and them.
    labelled: bool,
    /// All the room the second axis takes there.
    pub room: f64,
}

/// An axis of the second pair beside that of the first pair that runs the same way, on the two sides of the
/// plot across them.
///
/// It lays its labels and its title out as the first pair's does, on the side it stands on: the title's box
/// stands against the frame's inset, capped at a fifth of the frame, and the labels' band between it and the
/// plot. PowerPoint 16.114 for Mac (`testing/powerpoint-probes/chart-plot-area`, `right-title` and
/// `right-title-narrow`) ended the plot 27.89 px before a 10 pt Calibri label band under titles
/// of 10 to 32 pt, as it started it after the same band up the left, against the title's box
/// where the axis drew no labels, and kept three 32 pt lines of a title of four, one of two in a
/// 480 px frame; a 72 pt line's box (121.2 px) stood its band at 96 px and ran past the frame.
///
/// Beside the first pair's axis, on the same side, the second pair's stands between that
/// axis's labels and its own, and the two titles stand outside both, the second outermost
/// (`axis-readings`, `side-room` and `side-step`; `chart-drawing`, `pairs`): the plot gave up the first
/// axis's band, the second one's and [`SECOND_AXIS_GAP`], and a title and its gap for each axis titled. An
/// axis of names that writes none keeps a tick mark's length between the plot and the other axis, or
/// between that axis's labels and the edge of the frame's room.
#[derive(Default)]
pub(super) struct Beside {
    /// The axis is drawn.
    pub stands: bool,
    pub sides: SecondAxisSides,
    pub near: SideStack,
    pub far: SideStack,
    pub first: FirstSide,
    pub title: Option<(f64, f64)>,
    title_band: f64,
    title_far: bool,
    /// How far the second axis's labels reach from its line, and whether that stands nearer the plot than the
    /// first axis's.
    reach: f64,
    nearer: bool,
}

impl FirstSide {
    /// How far its labels, or the tick marks of an axis without any, reach from its line.
    fn reach(&self) -> f64 {
        reach_of(self.band, self.mark)
    }
}

/// How far an axis whose labels take `band` of its side, or without any its tick marks `mark`, reaches from its line.
fn reach_of(band: f64, mark: f64) -> f64 {
    if band > 0.0 {
        band + SECOND_AXIS_GAP
    } else {
        mark
    }
}

impl Beside {
    /// `axis` beside `first`. An axis up a plot `across` wide that crosses a category near the plot's edge has
    /// its labels run past the edge: the plot gives up what they overhang, a labels band and 1.5 pt less the
    /// line's distance from the edge (`side-at`, `side-at2`: a crossing at 1.01 of five categories stood the
    /// plot 19.7 pt in, 1.5 and further none). Those of an axis across the plot take no room.
    pub(super) fn of(axis: &SecondAxis, first: FirstSide, across: Option<f64>) -> Self {
        let sides = axis.sides;
        let title_far = if sides.inside.is_some() {
            sides.labels_far
        } else {
            sides.line_far
        };
        // What stands on one side of the plot, outward from it: the first axis's labels, the
        // second axis's labels (8 px further out where the first axis's stand there too), a gap
        // between each title and the labels inside it, and the titles, the first axis's nearer.
        let first_beside_labels = first.labels_far == sides.labels_far && first.band > 0.0;
        let overhang = match (sides.inside, across) {
            (Some(at), Some(whole)) if axis.labels > 0.0 => {
                let reach = axis.labels
                    + if first_beside_labels {
                        SECOND_AXIS_GAP
                    } else {
                        0.0
                    };
                let along = if sides.labels_far { 1.0 - at } else { at };
                ((reach - along * whole) / (1.0 - along).max(f64::EPSILON)).max(0.0)
            }
            _ => 0.0,
        };
        let stack = |far: bool| {
            let first_labels = if first.labels_far == far {
                first.band
            } else {
                0.0
            };
            let labels_here = axis.labels > 0.0
                && sides.labels_far == far
                && (sides.inside.is_none() || overhang > 0.0);
            let title_here = axis.title.is_some() && title_far == far;
            let stacked = first_labels > 0.0 && labels_here;
            let labels = if labels_here && sides.inside.is_some() {
                overhang
            } else if labels_here {
                let within = if first.labels_far == far {
                    first.mark
                } else {
                    0.0
                };
                axis.labels + if stacked { SECOND_AXIS_GAP } else { within }
            } else if first_labels > 0.0 && sides.labels_far == far && !sides.flush {
                axis.mark
            } else {
                0.0
            };
            let first_titled = first.far == far && first.titled;
            let titles = usize::from(title_here) + usize::from(first_titled);
            // The first axis's band holds its own title's gap.
            let held = usize::from(first_labels > 0.0 && first_titled);
            let labelled = labels_here || first_labels > 0.0;
            let gaps = if labelled {
                titles.saturating_sub(held)
            } else {
                0
            };
            SideStack {
                first_labels,
                labels,
                labelled,
                room: labels
                    + if title_here { axis.title_band } else { 0.0 }
                    + gaps as f64 * LABEL_TITLE_GAP,
            }
        };
        let (near, far) = (stack(false), stack(true));
        Self {
            stands: true,
            sides,
            near,
            far,
            first,
            title: axis.title,
            title_band: axis.title_band,
            title_far,
            reach: reach_of(axis.labels, axis.mark),
            nearer: axis.nearer,
        }
    }

    fn stack(&self, far: bool) -> &SideStack {
        if far { &self.far } else { &self.near }
    }

    /// How far out of the plot the second axis's line stands, and the line its labels stand beside: the first
    /// axis's band where its own labels stand there beside it; labels across the plot where a line that far out
    /// would have them.
    pub(super) fn outset(&self) -> Outset {
        let sides = &self.sides;
        let on_edge = sides.inside.is_none() && !sides.flush && !self.nearer;
        let step = if on_edge && self.first.labels_far == sides.labels_far {
            self.first.reach()
        } else {
            0.0
        };
        Outset {
            line: if sides.labels_far == sides.line_far {
                step
            } else {
                0.0
            },
            labels: step,
        }
    }

    /// The same of the first axis, which stands outside the second where that one stands nearer the plot.
    pub(super) fn first_outset(&self) -> Outset {
        let second = &self.sides;
        let beside = second.labels_far == self.first.labels_far;
        if !self.stands || !self.nearer || second.flush || !beside {
            return Outset::default();
        }
        Outset {
            line: if self.first.far == self.first.labels_far {
                self.reach
            } else {
                0.0
            },
            labels: self.reach,
        }
    }

    /// Where the titles stand on the sides whose `edges` are the near one's and the far one's: the low edge of
    /// the first axis's box, `first` across on the side it stands on, and that of the second axis's. The page's
    /// coordinates grow `outward` on the far side or on the near one.
    ///
    /// A title stands beyond its axis's labels, on whichever side the axis stands; a title up the
    /// left taller than its band stands at the band's outer edge and runs into the plot
    /// (`left-cap-narrow`: a 114.7 px box from 14.67 px, the plot from 110.67 px). Where the
    /// second pair's axis stands on the same side, both titles stand outside both labels
    /// bands, the first axis's nearer the plot. A box taller than the band runs past the frame
    /// (`right-title-narrow`: a 121.2 px box from 369.33 px in a 480 px frame).
    pub(super) fn stand_titles(
        &self,
        edges: [f64; 2],
        outward: Outward,
        first: Option<(bool, f64)>,
    ) -> (Option<f64>, Option<f64>) {
        let grows = |far: bool| far == (outward == Outward::Far);
        let from = |far: bool| {
            let (edge, stack) = (edges[usize::from(far)], self.stack(far));
            if grows(far) {
                edge + stack.first_labels + stack.labels
            } else {
                edge - stack.first_labels - stack.labels
            }
        };
        let mut cursors = [from(false), from(true)];
        // The box of a title `band` across on a side, past the titles already placed there.
        let mut stand = |far: bool, band: f64| {
            let gap = if self.stack(far).labelled {
                LABEL_TITLE_GAP
            } else {
                0.0
            };
            let cursor = &mut cursors[usize::from(far)];
            if grows(far) {
                *cursor += gap;
                let at = *cursor;
                *cursor += band;
                at
            } else {
                *cursor -= gap + band;
                *cursor
            }
        };
        let first = first.map(|(far, band)| stand(far, band));
        let second = self.title.map(|_| stand(self.title_far, self.title_band));
        (first, second)
    }
}

/// On which of the two sides of the plot the page's coordinates grow away from it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Outward {
    /// On the far one, the right.
    Far,
    /// On the near one, the foot.
    Near,
}
