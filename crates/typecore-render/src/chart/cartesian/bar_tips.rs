//! Where a bar chart's bars end, and the series lines that join them.

use slideglance_draw::Item;
use typecore_model::chart::ChartData;

use crate::chart::common::axis::{unstated_line_color, unstated_line_px};
use crate::chart::common::values::Stacking;
use crate::chart::context::Chart;
use crate::chart::paint::{line_or, segment};
use crate::error::RenderError;

/// Where each bar of a bar chart ends: its extent across the category axis and the position
/// of its tip along the value axis, by series and category, which the series lines join.
pub(crate) struct BarTips {
    tips: Vec<Vec<Option<(f64, f64, f64)>>>,
}

impl BarTips {
    /// Room for each series' own points, and none at all when the chart draws no series
    /// lines: the category count can be a date axis's slots or a trendline's forecast, far
    /// more than a series holds.
    pub(crate) fn new(chart: &ChartData<'_>, mode: Stacking) -> Self {
        if chart.series_lines.is_none() || mode == Stacking::None {
            return Self { tips: Vec::new() };
        }
        Self {
            tips: chart
                .series
                .iter()
                .map(|s| vec![None; s.values.len()])
                .collect(),
        }
    }

    /// Records the bar of series `s` in category `c`: it spans `lo` to `hi` across the
    /// category axis and ends at `tip` along the value axis.
    pub(crate) fn record(&mut self, s: usize, c: usize, lo: f64, hi: f64, tip: f64) {
        if let Some(slot) = self.tips.get_mut(s).and_then(|row| row.get_mut(c)) {
            *slot = Some((lo, hi, tip));
        }
    }

    /// `c:serLines`: from the end of each stacked bar to the end of the same series' bar in
    /// the next category, joining the bars' facing edges. Measured on
    /// `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slides 7 to 10: PowerPoint draws them
    /// on stacked and percent-stacked bars of both directions, in a stated outline or the
    /// chart's unstated line, and none on a clustered chart (slide 9). `horizontal` lays the
    /// category axis down the plot.
    pub(crate) fn series_lines(
        &self,
        chart: &Chart<'_, '_>,
        mode: Stacking,
        horizontal: bool,
    ) -> Result<Vec<Item>, RenderError> {
        let Some(lines) = chart.series_lines.as_ref() else {
            return Ok(Vec::new());
        };
        if mode == Stacking::None {
            return Ok(Vec::new());
        }
        let stated = chart.env.outline(lines.line)?;
        let line = line_or(
            stated.as_ref(),
            unstated_line_color(chart),
            unstated_line_px(chart),
        );
        let mut out = Vec::new();
        for row in &self.tips {
            for pair in row.windows(2) {
                let (Some(a), Some(b)) = (pair[0], pair[1]) else {
                    continue;
                };
                // The edge of each bar that faces the other.
                let (from, to) = if a.0 + a.1 <= b.0 + b.1 {
                    (a.1, b.0)
                } else {
                    (a.0, b.1)
                };
                let (x1, y1, x2, y2) = if horizontal {
                    (a.2, from, b.2, to)
                } else {
                    (from, a.2, to, b.2)
                };
                out.extend(
                    chart
                        .env
                        .path_item(segment(x1, y1, x2, y2)?, None, line.as_ref())?,
                );
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use typecore_model::chart::{ChartData, ChartLines, ChartSeries};

    use super::BarTips;
    use crate::chart::common::values::Stacking;

    /// The tips are kept only where series lines are drawn, one per point a series holds:
    /// a category count of 10,000 forecast or date slots over series of three, two and
    /// three points takes eight.
    #[test]
    fn bar_tips_hold_what_series_lines_join() {
        let series = |n: usize| ChartSeries {
            values: vec![1.0; n],
            ..ChartSeries::default()
        };
        let mut chart = ChartData {
            series: vec![series(3), series(2), series(3)],
            categories: vec![String::new(); 10_000],
            ..ChartData::default()
        };
        let held = |tips: &BarTips| tips.tips.iter().map(Vec::len).sum::<usize>();
        assert_eq!(held(&BarTips::new(&chart, Stacking::Stacked)), 0);
        chart.series_lines = Some(ChartLines::default());
        assert_eq!(held(&BarTips::new(&chart, Stacking::None)), 0);
        assert_eq!(held(&BarTips::new(&chart, Stacking::Stacked)), 8);
        assert_eq!(held(&BarTips::new(&chart, Stacking::Percent)), 8);
    }
}
