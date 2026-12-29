//! The empty slots of a category axis: those before its first category and after its last that hold what a
//! chart draws past them, a trendline run past its points (`c:backward`, `c:forward`) and error bars along
//! the categories.
//!
//! PowerPoint 16 for Mac laid the eight categories of
//! `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slide 16, whose trendline forecasts
//! 2 periods, out in ten slots, the last two unlabelled. PowerPoint 16.114 laid four categories out so
//! (`testing/powerpoint-probes/chart-drawing`, `layers` and `errors`): what ended at 4.3 or 4.5, half way to
//! a fifth category, in four slots, at 4.6 or 5.5 in five and at 5.6 in six; what began at 0.4 in no slot
//! more, at -0.5 or -0.6 in one before the first and at -1 in two.

use typecore_model::chart::{ChartData, ChartType, MAX_FORECAST_CATEGORIES};

use super::axes::horizontal_bars;
use super::category_count;
use super::points::{category_points, numbers_along};
use crate::chart::combo::kind_of;
use crate::chart::context::Chart;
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

    /// Those of the category axis of `chart`, of a combination chart the axis all its charts share.
    pub(crate) fn of(chart: &ChartData<'_>) -> Self {
        let last = category_count(chart) as f64;
        let (mut low, mut high) = (1.0_f64, last);
        for (index, series) in chart.series.iter().enumerate() {
            let (kind, _) = kind_of(chart, series);
            if matches!(kind, ChartType::Scatter | ChartType::Bubble) {
                continue;
            }
            if !series.trendlines.is_empty() {
                let points = category_points(&series.values, &|i| i);
                let run = run_across(&series.trendlines, &points);
                (low, high) = widened((low, high), run);
            }
            if !series.error_bars.is_empty() {
                let numbers = numbers_along(chart, index, &|i| i);
                let axis = ErrorAxis::beside(!horizontal_bars(chart), &numbers, &|number| number);
                (low, high) = widened((low, high), reach(series, &axis));
            }
        }
        let most = MAX_FORECAST_CATEGORIES as f64;
        let slots = |past: f64| past.clamp(0.0, most) as usize;
        Self {
            before: slots(1.0 - low.ceil()),
            after: slots((high - 0.5).ceil() - last),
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
        category_count(self) + self.empty.both()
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
        let empty = EmptySlots::of(&chart);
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
