//! The empty slots of a category axis: those before its first category and after its last that hold what a
//! chart draws past them, a trendline run past its points (`c:backward`, `c:forward`) and error bars along
//! the categories.
//!
//! PowerPoint 16 for Mac laid the eight categories of
//! `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slide 16, whose trendline forecasts
//! 2 periods, out in ten slots, the last two unlabelled. PowerPoint 16.114 laid four categories out so
//! (`testing/powerpoint-probes/chart-drawing`, `layers` and `errors`): what ended at 4.3 or 4.5, half way to
//! a fifth category, in four slots, at 4.6 or 5.5 in five and at 5.6 in six; what began at 0.4 in no slot
//! more, at -0.5 or -0.6 in one before the first and at -1 in two. Along a date axis the slots count from that
//! of the first day in the unit the axis counts, and the empty ones are named by their days (`forecasts`).

use std::borrow::Cow;

use typecore_model::chart::{ChartData, ChartType, MAX_FORECAST_CATEGORIES};

use super::axes::horizontal_bars;
use super::points::{category_points, numbers_along};
use crate::chart::combo::kind_of;
use crate::chart::context::Chart;
use crate::chart::dates::{DateAxis, category_of, held_slots, pair_index};
use crate::chart::error_bars::{ErrorAxis, reach};
use crate::chart::trendline::run_across;

/// How many empty slots a category axis has before its first category and after its last.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct EmptySlots {
    pub before: usize,
    pub after: usize,
}

impl EmptySlots {
    /// The first and the last of the `count` slots of the axis that hold a category.
    pub(crate) fn ends(self, count: usize) -> (usize, usize) {
        (self.before, count.saturating_sub(1 + self.after))
    }

    /// Those of the category axes of `chart`, of a combination chart as many before and after for each pair of axes.
    /// The series of the first pair stand along the first of `dates`, those of the second along the second, where
    /// those are date axes.
    pub(crate) fn of(chart: &ChartData<'_>, dates: [Option<&DateAxis>; 2]) -> Self {
        // The first and the last number, that one counted from the last category.
        let (mut low, mut past) = (1.0_f64, 0.0_f64);
        for (index, series) in chart.series.iter().enumerate() {
            let (kind, pair) = kind_of(chart, series);
            if matches!(kind, ChartType::Scatter | ChartType::Bubble) {
                continue;
            }
            let dates = dates[pair_index(pair)];
            let last = held_slots(chart, dates) as f64;
            let category_of = |point| category_of(dates, point);
            let mut high = last;
            if !series.trendlines.is_empty() {
                let points = category_points(&series.values, &category_of);
                let run = run_across(&series.trendlines, &points);
                (low, high) = widened((low, high), run);
            }
            if !series.error_bars.is_empty() {
                let numbers = numbers_along(chart, index, &category_of);
                let axis = ErrorAxis::beside(!horizontal_bars(chart), &numbers, &|number| number);
                (low, high) = widened((low, high), reach(series, &axis));
            }
            past = past.max(high - last);
        }
        let most = MAX_FORECAST_CATEGORIES as f64;
        let slots = |past: f64| past.clamp(0.0, most) as usize;
        Self {
            before: slots(1.0 - low.ceil()),
            after: slots((past - 0.5).ceil()),
        }
    }

    /// How many there are at both ends.
    pub(crate) const fn both(self) -> usize {
        self.before + self.after
    }
}

impl Chart<'_, '_> {
    /// How many slots its category axis has, the empty ones among them.
    pub(crate) fn slots(&self) -> usize {
        held_slots(self, self.dates) + self.empty.both()
    }

    /// The slot the point `point` of a series stands in, the empty ones before the first category counted.
    pub(crate) fn slot_of(&self, point: usize) -> usize {
        self.empty.before + self.category_of(point)
    }

    /// The labels of its category axis, one for each of its slots: the names of the categories, none in an empty
    /// slot, or the days a date axis writes at the step the layout chose, none in the slots between.
    pub(crate) fn slot_labels(&self) -> Cow<'_, [String]> {
        if let Some(dates) = self.dates {
            let labels = dates.labels(&self.env.numbers, self.date_step(), self.empty);
            return Cow::Owned(labels);
        }
        let count = self.slots();
        if self.categories.len() == count {
            return Cow::Borrowed(&self.categories);
        }
        let mut labels = vec![String::new(); self.empty.before];
        labels.extend_from_slice(&self.categories);
        labels.resize(count, String::new());
        Cow::Owned(labels)
    }
}

/// `span` with `other` in it.
pub(super) fn widened(span: (f64, f64), other: Option<(f64, f64)>) -> (f64, f64) {
    other.map_or(span, |(low, high)| (span.0.min(low), span.1.max(high)))
}

#[cfg(test)]
mod tests {
    use typecore_model::chart::{
        ChartErrorBars, ChartSeries, ChartTrendline, ErrorBarDirection, ErrorValueType,
    };

    use super::*;

    /// The empty slots of a line chart of four categories whose one series is `series`.
    fn slots(series: ChartSeries<'_>) -> (usize, usize) {
        let chart = ChartData {
            categories: ["A", "B", "C", "D"].map(str::to_owned).to_vec(),
            series: vec![ChartSeries {
                values: vec![1.0, 2.0, 3.0, 4.0],
                ..series
            }],
            ..ChartData::default()
        };
        let empty = EmptySlots::of(&chart, [None; 2]);
        (empty.before, empty.after)
    }

    #[test]
    fn a_trendline_takes_the_slots_its_ends_stand_in() {
        let run = |backward, forward| {
            slots(ChartSeries {
                trendlines: vec![ChartTrendline {
                    backward: Some(backward),
                    forward: Some(forward),
                    ..ChartTrendline::default()
                }],
                ..ChartSeries::default()
            })
        };
        for (forward, after) in [(0.3, 0), (0.5, 0), (0.6, 1), (1.5, 1), (2.0, 2)] {
            assert_eq!(run(0.0, forward), (0, after), "forward {forward}");
        }
        for (backward, before) in [(0.3, 0), (0.5, 0), (0.6, 0), (1.5, 1)] {
            assert_eq!(run(backward, 0.0), (before, 0), "backward {backward}");
        }
        assert_eq!(
            run(1e300, 1e300),
            (MAX_FORECAST_CATEGORIES, MAX_FORECAST_CATEGORIES)
        );
    }

    #[test]
    fn error_bars_along_the_categories_take_the_slots_their_ends_stand_in() {
        let bars = |direction, value| {
            slots(ChartSeries {
                error_bars: vec![ChartErrorBars {
                    direction,
                    value_type: Some(ErrorValueType::FixedValue),
                    value: Some(value),
                    ..ChartErrorBars::default()
                }],
                ..ChartSeries::default()
            })
        };
        let along = Some(ErrorBarDirection::X);
        for (value, taken) in [
            (0.3, (0, 0)),
            (0.5, (0, 0)),
            (0.6, (0, 1)),
            (1.5, (1, 1)),
            (1.6, (1, 2)),
        ] {
            assert_eq!(bars(along, value), taken, "{value}");
        }
        // Those up the plot take none.
        assert_eq!(bars(None, 1.6), (0, 0));
        assert_eq!(bars(Some(ErrorBarDirection::Y), 1.6), (0, 0));
    }
}
