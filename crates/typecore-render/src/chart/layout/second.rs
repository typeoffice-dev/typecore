//! The second pair's value axis: the side it stands on, the room it takes there beside the first
//! pair's axis, and where the titles on that side stand.

use typecore_model::chart::{AxisGroup, BarDirection, ChartSeries};

use super::axes::labels_drawn;
use super::bands::{Bands, SecondBand};
use super::sides::{SecondAxisSides, second_axis_sides};
use crate::chart::common::axis::axis_text;
use crate::chart::context::Chart;
use crate::chart::layout_metrics::{
    AXIS_TITLE_SHARE, INSET, LABEL_TITLE_GAP, SECOND_AXIS_GAP, SIDE_LABEL_LEFT,
};
use crate::chart::scale::Rect;
use crate::error::RenderError;

/// Where the second pair's value axis stands, px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SecondAxisPlace {
    /// The line stands on the plot's right edge.
    pub right: bool,
    /// How far the line stands out from the plot's edge: the first pair's labels band and
    /// [`SECOND_AXIS_GAP`] where that axis stands on the same side with labels, else nothing.
    pub step: f64,
    /// The labels stand on the plot's right.
    pub labels_right: bool,
    /// How far out from the plot's edge the line the labels stand beside would stand.
    pub label_step: f64,
    /// How far across the plot, 0 to 1 from its left edge, the line stands when the axis
    /// crosses a category inside the plot.
    pub inside: Option<f64>,
}

impl Default for SecondAxisPlace {
    fn default() -> Self {
        Self {
            right: true,
            step: 0.0,
            labels_right: true,
            label_step: 0.0,
            inside: None,
        }
    }
}

/// What the first pair's value axis takes of the side it stands on.
#[derive(Debug, Clone, Copy)]
pub(super) struct FirstSide {
    /// Its labels band, without the gap a title adds.
    pub band: f64,
    /// It has a title.
    pub titled: bool,
}

/// What stands on one side of the plot beyond the first axis's own band.
struct SideStack {
    /// The first axis's labels band there, without its title's gap.
    first_labels: f64,
    /// The second axis's labels band there.
    labels: f64,
    /// Labels stand there, so a gap stands between each title and them.
    labelled: bool,
    /// All the room the second axis takes there.
    room: f64,
}

/// The second pair's value axis in the layout of a chart.
///
/// It lays its labels and its title out as the axis up the left does, on the side it stands on
/// ([`second_axis_sides`]): the title's box stands against the frame's inset, capped at a fifth
/// of the width, and the labels' band between it and the plot is the left one's. PowerPoint
/// 16.114 for Mac (`testing/powerpoint-probes/chart-plot-area`, `right-title` and
/// `right-title-narrow`) ended the plot 27.89 px before a 10 pt Calibri label band under titles
/// of 10 to 32 pt, as it started it after the same band up the left, against the title's box
/// where the axis drew no labels, and kept three 32 pt lines of a title of four, one of two in a
/// 480 px frame; a 72 pt line's box (121.2 px) stood its band at 96 px and ran past the frame.
///
/// Beside the first pair's value axis, on the same side, the second pair's stands between that
/// axis's labels and its own, and the two titles stand outside both, the second outermost
/// (`axis-readings`, `side-room` and `side-step`): the plot gave up the first axis's band, the
/// second one's and [`SECOND_AXIS_GAP`], and a title and its gap for each axis titled.
pub(super) struct Second {
    sides: SecondAxisSides,
    left: SideStack,
    right: SideStack,
    /// The labels bands of both axes and the gap between them, where they stand on one side.
    first_band: f64,
    /// The title, `(along the axis, across it)`, and what it takes across its side.
    title: Option<(f64, f64)>,
    title_band: f64,
    title_right: bool,
}

impl Second {
    /// The axis in a chart `w` by `h` px whose title and legend leave `outer`, beside a first
    /// value axis taking `first` of its own side.
    pub(super) fn of(
        chart: &Chart<'_, '_>,
        (w, h): (f64, f64),
        outer: Rect,
        bands: &Bands,
        first: FirstSide,
    ) -> Result<Self, RenderError> {
        let axis = chart.secondary_value_axis.as_ref();
        let title = match axis.and_then(|a| a.title.as_ref().map(|t| (a, t))) {
            Some((a, t)) => Some(chart.side_title_extent(a, t, (w, h), true)?),
            None => None,
        };
        let mut second_labels = 0.0;
        if let Some(axis) = axis.filter(|a| labels_drawn(Some(a))) {
            let bars = chart.bar_direction == Some(BarDirection::Bar);
            let length = if bars { outer.w } else { outer.h };
            let texts = chart
                .value_scale_texts(axis, length, bars)?
                .unwrap_or_else(|| {
                    let on_it = |s: &ChartSeries<'_>| s.axis_group == Some(AxisGroup::Secondary);
                    chart.label_texts_of(axis, true, &on_it)
                });
            let (lw, _) = chart.label_extent_of(axis, &texts)?;
            let text = axis_text(chart, Some(axis))?;
            second_labels =
                text.value_room_beside(lw).0 + SIDE_LABEL_LEFT - INSET + text.side_offset();
        }
        let sides = second_axis_sides(chart);
        let title_right = if sides.inside.is_some() {
            sides.labels_right
        } else {
            sides.line_right
        };
        let title_band = title.map_or(0.0, |(_, th)| th.min(AXIS_TITLE_SHARE * w));
        // What stands on one side of the plot, outward from it: the first axis's labels, the
        // second axis's labels (8 px further out where the first axis's stand there too), a gap
        // between each title and the labels inside it, and the titles, the first axis's nearer.
        // An axis crossing a category near the plot's low edge has its labels run past the edge:
        // the plot gives up what they overhang, a labels band and 1.5 pt less the line's distance
        // from the edge (`side-at`, `side-at2`: a crossing at 1.01 of five categories stood the
        // plot 19.7 pt in, 1.5 and further none).
        let first_beside_labels =
            axis.is_some() && bands.sides.labels_right == sides.labels_right && first.band > 0.0;
        let overhang = match sides.inside {
            Some(across) if second_labels > 0.0 => {
                let reach = second_labels
                    + if first_beside_labels {
                        SECOND_AXIS_GAP
                    } else {
                        0.0
                    };
                let along = if sides.labels_right {
                    1.0 - across
                } else {
                    across
                };
                let base_w = bands.inner(outer, true).w;
                ((reach - along * base_w) / (1.0 - along).max(f64::EPSILON)).max(0.0)
            }
            _ => 0.0,
        };
        let stack = |right: bool| {
            let first_labels = if axis.is_some() && bands.sides.labels_right == right {
                first.band
            } else {
                0.0
            };
            let labels_here = second_labels > 0.0
                && sides.labels_right == right
                && (sides.inside.is_none() || overhang > 0.0);
            let title_here = title.is_some() && title_right == right;
            let stacked = first_labels > 0.0 && labels_here;
            let labels = if !labels_here {
                0.0
            } else if sides.inside.is_some() {
                overhang
            } else {
                second_labels + if stacked { SECOND_AXIS_GAP } else { 0.0 }
            };
            let first_titled =
                axis.is_some() && bands.sides.vertical_right == right && first.titled;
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
                    + if title_here { title_band } else { 0.0 }
                    + gaps as f64 * LABEL_TITLE_GAP,
            }
        };
        let (left, right) = (stack(false), stack(true));
        Ok(Self {
            sides,
            left,
            right,
            first_band: first.band,
            title,
            title_band,
            title_right,
        })
    }

    /// The room the axis takes on each side of the plot.
    pub(super) fn band(&self) -> SecondBand {
        SecondBand {
            left: self.left.room,
            right: self.right.room,
            left_labels: self.left.labels,
            right_labels: self.right.labels,
        }
    }

    fn stack(&self, right: bool) -> &SideStack {
        if right { &self.right } else { &self.left }
    }

    /// Where the axis's line and its labels stand: the line the first axis's band out from the
    /// plot where its own labels stand there beside it; labels across the plot where a line that
    /// far out would have them.
    pub(super) fn place(&self) -> SecondAxisPlace {
        let sides = &self.sides;
        let first_step = |stack: &SideStack| {
            if stack.first_labels > 0.0 {
                self.first_band + SECOND_AXIS_GAP
            } else {
                0.0
            }
        };
        let on_edge = sides.inside.is_none() && !sides.flush;
        let step = if on_edge && sides.labels_right == sides.line_right {
            first_step(self.stack(sides.line_right))
        } else {
            0.0
        };
        let label_step = if on_edge {
            first_step(self.stack(sides.labels_right))
        } else {
            0.0
        };
        SecondAxisPlace {
            right: sides.line_right,
            step,
            labels_right: sides.labels_right,
            label_step,
            inside: sides.inside,
        }
    }

    /// Where the titles stand beside a plot at `plot`: the left edge of the first axis's box,
    /// `first_band` across on the side `first_right`, and the second axis's box.
    ///
    /// A title stands beyond its axis's labels, on whichever side the axis stands; a title up the
    /// left taller than its band stands at the band's outer edge and runs into the plot
    /// (`left-cap-narrow`: a 114.7 px box from 14.67 px, the plot from 110.67 px). Where the
    /// second pair's value axis stands on the same side, both titles stand outside both labels
    /// bands, the first axis's nearer the plot. A box taller than the band runs past the frame
    /// (`right-title-narrow`: a 121.2 px box from 369.33 px in a 480 px frame).
    pub(super) fn titles(
        &self,
        plot: Rect,
        first: Option<(bool, f64)>,
    ) -> (Option<f64>, Option<Rect>) {
        let mut cursors = [
            plot.x - self.left.first_labels - self.left.labels,
            plot.x + plot.w + self.right.first_labels + self.right.labels,
        ];
        // The box of a title `band` across on a side, past the titles already placed there.
        let mut stand = |right: bool, band: f64| {
            let gap = if self.stack(right).labelled {
                LABEL_TITLE_GAP
            } else {
                0.0
            };
            let cursor = &mut cursors[usize::from(right)];
            if right {
                *cursor += gap;
                let at = *cursor;
                *cursor += band;
                at
            } else {
                *cursor -= gap + band;
                *cursor
            }
        };
        let first_x = first.map(|(right, band)| stand(right, band));
        let title = self.title.map(|(tw, th)| {
            let x = stand(self.title_right, self.title_band);
            Rect::new(x, plot.y + (plot.h - tw) / 2.0, th, tw)
        });
        (first_x, title)
    }
}
