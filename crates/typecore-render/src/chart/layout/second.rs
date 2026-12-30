//! The axes of the second pair: the sides of the plot they stand on, the room they take there beside the
//! first pair's axes, and where the titles on those sides stand.

use typecore_model::chart::{AxisGroup, ChartAxis, ChartSeries, ChartType};

pub(super) use self::beside::FirstSide;
use self::beside::{Beside, Outward, SecondAxis};
use super::axes::labels_drawn;
use super::bands::{Bands, SecondBand, SideRoom, foot_band, side_band};
use super::names::set_names;
use super::sides::{SecondAxisSides, axis_sides, labels_along_side, second_axis_sides};
use crate::chart::cartesian::axes::{
    category_axis_inside_in, horizontal_bars, scatter_axes_inside,
};
use crate::chart::combo::second_is_layered_first;
use crate::chart::common::axis::{Names, axis_text};
use crate::chart::context::{Chart, Outside};
use crate::chart::layout_metrics::AXIS_TITLE_SHARE;
use crate::chart::scale::{Rect, axis_is_deleted};
use crate::error::RenderError;

mod beside;

/// Where the second pair's value axis stands up the plot, px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SecondAxisPlace {
    /// The line stands on the plot's right edge.
    pub right: bool,
    /// How far the line stands out from the plot's edge: as far as the first pair's axis reaches
    /// where its labels stand on the same side, else nothing.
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

/// What the axes of the second pair are laid out in.
pub(super) struct Ground<'x, 'd, 'e> {
    pub chart: &'x Chart<'d, 'e>,
    /// The pair as a chart of its own ([`second_pair`](crate::chart::combo::second_pair)), where its category axis
    /// is drawn or its bars lie.
    pub own: Option<&'x Chart<'x, 'e>>,
    pub frame: (f64, f64),
    /// What the title and the legend leave of the frame.
    pub outer: Rect,
}

impl<'x, 'e> Ground<'x, '_, 'e> {
    /// The pair's bars lie: its values run across the plot and its names up the side.
    pub(super) fn lies(&self) -> bool {
        self.own.is_some_and(|own| horizontal_bars(own))
    }

    /// The pair writes numbers across the plot: the values of bars that lie, or those of a scatter chart.
    pub(super) fn numbers_across(&self) -> bool {
        self.lies()
            || self
                .own
                .is_some_and(|own| own.chart_type == ChartType::Scatter)
    }

    /// The axis of the pair as a chart of its own that runs `up` the plot or across it, where it is drawn.
    fn axis(&self, up: bool) -> Option<(&'x Chart<'x, 'e>, &'x ChartAxis<'e>)> {
        let own = self.own?;
        let axis = if horizontal_bars(own) == up {
            own.data.category_axis.as_ref()
        } else {
            own.data.value_axis.as_ref()
        };
        let drawn = axis.filter(|axis| !axis_is_deleted(Some(*axis)))?;
        Some((own, drawn))
    }

    /// Gives the first and the last number the pair writes across the plot their room in `bands`.
    pub(super) fn end_numbers(&self, bands: &mut Bands) -> Result<(), RenderError> {
        let axis = self.axis(false).filter(|_| self.numbers_across());
        if let Some((own, axis)) = axis.filter(|(_, axis)| labels_drawn(Some(*axis))) {
            let (left, right) = own.end_value_reach(axis)?;
            bands.ends.left = bands.ends.left.max(left);
            bands.ends.right = bands.ends.right.max(right);
        }
        Ok(())
    }
}

/// The axes of the second pair in the layout of a chart.
#[derive(Default)]
pub(super) struct Second {
    /// Beside the first pair's axis up the plot, and beside the one across it.
    up: Beside,
    across: Beside,
    /// Its bars lie, and those of the first pair do.
    lies: bool,
    first_lies: bool,
    /// The names of its category axis.
    pub names: Option<Names>,
}

/// The boxes of the titles of the second pair's axes, and where those of the first pair's stand beside them: the left
/// edge of the one up the plot and the upper one of the one across it.
pub(super) struct SecondTitles {
    pub up: Option<Rect>,
    pub across: Option<Rect>,
    pub first_up: Option<f64>,
    pub first_across: Option<f64>,
}

impl Second {
    /// Stands the pair's axis up the plot beside `first`, with its room in `bands`: the values, or the names of
    /// bars that lie.
    pub(super) fn stand_up(
        &mut self,
        ground: &Ground<'_, '_, '_>,
        first: FirstSide,
        bands: &mut Bands,
    ) -> Result<(), RenderError> {
        self.lies = ground.lies();
        if self.lies {
            self.up = self.own_axis(ground, true, first, bands)?;
        } else if let Some(axis) = ground.chart.secondary_value_axis.as_ref() {
            let whole = bands.inner(ground.outer, true).w;
            self.up = Beside::of(&values_up(ground, axis)?, first, Some(whole));
        }
        self.take(bands);
        Ok(())
    }

    /// Stands the pair's axis across the plot beside `first`, with its room in `bands`: the names, the numbers
    /// of a scatter chart, or the values of bars that lie.
    pub(super) fn stand_across(
        &mut self,
        ground: &Ground<'_, '_, '_>,
        first: FirstSide,
        bands: &mut Bands,
    ) -> Result<(), RenderError> {
        self.lies = ground.lies();
        self.first_lies = horizontal_bars(ground.chart);
        self.across = self.own_axis(ground, false, first, bands)?;
        self.take(bands);
        Ok(())
    }

    /// An axis of the pair as a chart of its own, `up` the plot or across it, beside `first`.
    ///
    /// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `pairs`: the axis stands on the side of
    /// the plot it would stand on in a chart of its own, and beside the first pair's axis its line stands where that
    /// one's labels end, 34.89 pt out of the plot under names of 18 pt and 20.05 under those of 10, or a tick mark's
    /// length out where the first axis writes none.
    fn own_axis(
        &mut self,
        ground: &Ground<'_, '_, '_>,
        up: bool,
        first: FirstSide,
        bands: &mut Bands,
    ) -> Result<Beside, RenderError> {
        let Some((own, axis)) = ground.axis(up) else {
            return Ok(Beside::default());
        };
        let text = axis_text(own, Some(axis))?;
        let numbers = !up && ground.numbers_across();
        let inside = if !numbers {
            category_axis_inside_in(own)?
        } else if self.lies {
            false
        } else {
            scatter_axes_inside(own)?.1
        };
        let inside = inside && !labels_along_side(Some(axis));
        let band = if up { side_band } else { foot_band };
        let labelled = labels_drawn(Some(axis));
        let labels = if !labelled {
            0.0
        } else if numbers {
            let (widest, _) = own.side_label_extent(axis, true, true)?;
            band(&text, text.value_band_along(widest))
        } else {
            // The slots are those of a plot no name reaches past.
            let unreached = Bands {
                name_ends: (0.0, 0.0),
                name_ends_up: (0.0, 0.0),
                ..*bands
            };
            let set = set_names(own, axis, ground.frame, ground.outer, &unreached)?;
            let ends = if up {
                &mut bands.name_ends_up
            } else {
                &mut bands.name_ends
            };
            *ends = (ends.0.max(set.ends.0), ends.1.max(set.ends.1));
            let labels = band(&text, set.extent);
            self.names = Some(set);
            labels
        };
        let sides = axis_sides(own);
        let (line_far, labels_far) = if up {
            (sides.vertical_right, sides.labels_right)
        } else {
            (sides.horizontal_top, sides.labels_top)
        };
        let (w, h) = ground.frame;
        let title = match &axis.title {
            Some(title) => Some(own.side_title_extent(axis, title, ground.frame, up)?),
            None => None,
        };
        let most = AXIS_TITLE_SHARE * if up { w } else { h };
        let axis = SecondAxis {
            sides: SecondAxisSides {
                line_far,
                labels_far,
                inside: None,
                flush: inside,
            },
            labels: if inside { 0.0 } else { labels },
            mark: if labelled || numbers || inside {
                0.0
            } else {
                text.mark_length()
            },
            title,
            title_band: title.map_or(0.0, |(_, across)| across.min(most)),
            nearer: !up && second_is_layered_first(ground.chart),
        };
        Ok(Beside::of(&axis, first, None))
    }

    /// Gives the axes their rooms in `bands`.
    fn take(&self, bands: &mut Bands) {
        bands.second = SecondBand {
            left: self.up.near.room,
            right: self.up.far.room,
            foot: self.across.near.room,
            top: self.across.far.room,
            labels: SideRoom {
                left: self.up.near.labels,
                right: self.up.far.labels,
                foot: self.across.near.labels,
                top: self.across.far.labels,
            },
        };
    }

    /// Where the value axis up the plot stands; the default for bars that lie, whose values run across.
    pub(super) fn place(&self) -> SecondAxisPlace {
        if self.lies || !self.up.stands {
            return SecondAxisPlace::default();
        }
        let (sides, out) = (self.up.sides, self.up.outset());
        SecondAxisPlace {
            right: sides.line_far,
            step: out.line,
            labels_right: sides.labels_far,
            label_step: out.labels,
            inside: sides.inside,
        }
    }

    /// How far out of the plot the axes of the first pair and of the second stand.
    pub(super) fn outsides(&self) -> [Outside; 2] {
        let moved = self.across.first_outset();
        let first = if self.first_lies {
            Outside {
                value: moved,
                ..Outside::default()
            }
        } else {
            Outside {
                category: moved,
                ..Outside::default()
            }
        };
        let second = if self.lies {
            Outside {
                category: self.up.outset(),
                value: self.across.outset(),
            }
        } else {
            Outside {
                category: self.across.outset(),
                ..Outside::default()
            }
        };
        [first, second]
    }

    /// Where the titles stand around a plot at `plot`: those of the first pair, `first` across, the one up the
    /// plot first, where the second pair has an axis that runs the same way.
    pub(super) fn titles(&self, plot: Rect, first: (Option<f64>, Option<f64>)) -> SecondTitles {
        let titled = |beside: &Beside, first: Option<f64>| {
            first
                .filter(|_| beside.stands)
                .map(|band| (beside.first.far, band))
        };
        let (first_up, up) = self.up.stand_titles(
            [plot.x, plot.x + plot.w],
            Outward::Far,
            titled(&self.up, first.0),
        );
        let (first_across, across) = self.across.stand_titles(
            [plot.y + plot.h, plot.y],
            Outward::Near,
            titled(&self.across, first.1),
        );
        SecondTitles {
            up: up
                .zip(self.up.title)
                .map(|(x, (tw, th))| Rect::new(x, plot.y + ((plot.h - tw) / 2.0).max(0.0), th, tw)),
            across: across
                .zip(self.across.title)
                .map(|(y, (tw, th))| Rect::new(plot.x + (plot.w - tw) / 2.0, y, tw, th)),
            first_up,
            first_across,
        }
    }
}

/// The second pair's value axis up the plot, `axis`.
fn values_up(ground: &Ground<'_, '_, '_>, axis: &ChartAxis<'_>) -> Result<SecondAxis, RenderError> {
    let (chart, (w, h)) = (ground.chart, ground.frame);
    let title = match &axis.title {
        Some(title) => Some(chart.side_title_extent(axis, title, (w, h), true)?),
        None => None,
    };
    let mut labels = 0.0;
    if labels_drawn(Some(axis)) {
        let texts = chart.value_scale_texts(axis, false)?.unwrap_or_else(|| {
            let on_it = |s: &ChartSeries<'_>| s.axis_group == Some(AxisGroup::Secondary);
            chart.label_texts_of(axis, true, &on_it)
        });
        let (widest, _) = chart.label_extent_of(axis, &texts)?;
        let text = axis_text(chart, Some(axis))?;
        labels = side_band(&text, text.value_room_beside(widest).0);
    }
    Ok(SecondAxis {
        sides: second_axis_sides(chart, ground.own)?,
        labels,
        mark: 0.0,
        title,
        title_band: title.map_or(0.0, |(_, th)| th.min(AXIS_TITLE_SHARE * w)),
        nearer: false,
    })
}
