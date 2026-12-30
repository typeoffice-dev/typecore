//! What a chart draws at a blank: a point its caches hold no value for, or one of a cell holding
//! `#N/A`.
//!
//! PowerPoint 16.114 drew every chart kind under each `c:dispBlanksAs` as [`settle`] and [`joined`]
//! say (`testing/powerpoint-probes/chart-blank-cells`). A chart that states none draws zeros, the
//! schema's default. A stacked line or area and a 3D area or surface draw a blank as zero whatever
//! the chart states, and a filled radar does unless the chart states `span`, which leaves the point
//! out of its outline. An `#N/A` is left out of a line, which joins the points beside it, unless
//! `c16r3:dispNaAsBlank` has it drawn as a blank.

use std::mem;

use typecore_model::chart::{
    ChartData, ChartGrouping, ChartSeries, ChartType, DisplayBlanksAs, RadarStyle,
};

use super::numbers::Numbers;
use crate::chart::cartesian::category_count;
use crate::chart::dates::cells::settle_categories;

/// The kind and the grouping `series` is drawn with: its sub-chart's in a combination.
fn drawn_as(data: &ChartData<'_>, series: &ChartSeries<'_>) -> (ChartType, Option<ChartGrouping>) {
    let kind = series.sub_chart_type.unwrap_or(data.chart_type);
    let grouping = data
        .sub_charts
        .iter()
        .find(|sub| {
            sub.chart_type == kind
                && series
                    .axis_group
                    .is_none_or(|group| group == sub.axis_group)
        })
        .map_or(data.grouping, |sub| sub.grouping);
    (kind, grouping)
}

/// Whether the point `index` of `series` is of a cell holding `#N/A` that `data` draws as one.
pub(crate) fn not_available(data: &ChartData<'_>, series: &ChartSeries<'_>, index: usize) -> bool {
    data.not_available_as_blank != Some(true) && series.not_available.binary_search(&index).is_ok()
}

/// Gives `data` what its chart draws where the document leaves it to the chart: zero in place of each blank drawn
/// there, those left being drawn as no point, the axes that count days and the names of the categories
/// ([`settle_categories`], [`number_categories`]), those that are numbers written with `numbers`.
pub(crate) fn settle(data: &mut ChartData<'_>, numbers: &Numbers) {
    number_categories(data);
    settle_categories(data, numbers);
    settle_blanks(data);
}

/// Names the categories of a chart that names none by their numbers from 1, as PowerPoint 16.114 for Mac
/// labels the axis of line, column, bar, area and stock charts whose series state no `c:cat`
/// (`testing/powerpoint-probes/chart-drawing`, `layers`).
fn number_categories(data: &mut ChartData<'_>) {
    let by_value = matches!(data.chart_type, ChartType::Scatter | ChartType::Bubble);
    if by_value || !data.categories.is_empty() || !data.category_levels.is_empty() {
        return;
    }
    let numbers = 1..=category_count(data);
    data.categories = numbers.map(|number| number.to_string()).collect();
}

/// Puts zero in place of each blank of `data` its chart draws there. The blanks left are drawn as
/// no point.
fn settle_blanks(data: &mut ChartData<'_>) {
    let policy = data.display_blanks_as.unwrap_or(DisplayBlanksAs::Zero);
    let mut all = mem::take(&mut data.series);
    for series in &mut all {
        let (kind, grouping) = drawn_as(data, series);
        let stacked = matches!(
            grouping,
            Some(ChartGrouping::Stacked | ChartGrouping::PercentStacked)
        );
        let area = matches!(kind, ChartType::Area);
        // Drawn as one sheet, in which no point is left out.
        let whole = matches!(kind, ChartType::Surface)
            || (area && data.three_d)
            || (matches!(kind, ChartType::Radar)
                && data.radar_style == Some(RadarStyle::Filled)
                && policy != DisplayBlanksAs::Span)
            || (stacked && matches!(kind, ChartType::Area | ChartType::Line));
        let zero = |index: usize, series: &ChartSeries<'_>| {
            let kept_out = not_available(data, series, index);
            whole
                || match policy {
                    DisplayBlanksAs::Zero => area || !kept_out,
                    DisplayBlanksAs::Span => area,
                    DisplayBlanksAs::Gap => false,
                }
        };
        for index in 0..series.values.len() {
            if series.values[index].is_nan() && zero(index, series) {
                series.values[index] = 0.0;
            }
        }
        for index in 0..series.x_values.as_ref().map_or(0, Vec::len) {
            let zero = zero(index, series);
            if zero
                && let Some(x) = series.x_values.as_mut().and_then(|xs| xs.get_mut(index))
                && x.is_nan()
            {
                *x = 0.0;
            }
        }
    }
    data.series = all;
}

/// Whether the line of `series` runs past its blank point `index`, from the point before it to the
/// one after, instead of ending there.
pub(crate) fn joined(data: &ChartData<'_>, series: &ChartSeries<'_>, index: usize) -> bool {
    if data.three_d {
        return false;
    }
    // A line chart with a data table joined its points under `gap` too.
    let tabled = data.data_table.is_some() && matches!(data.chart_type, ChartType::Line);
    tabled
        || data.display_blanks_as == Some(DisplayBlanksAs::Span)
        || not_available(data, series, index)
}

/// Each of a series' values, `None` where it draws no point.
pub(crate) fn held(values: &[f64]) -> Vec<Option<f64>> {
    values.iter().map(|v| v.is_finite().then_some(*v)).collect()
}

/// The sum of a series' values, its blanks adding nothing.
pub(crate) fn total(values: &[f64]) -> f64 {
    values.iter().filter(|v| v.is_finite()).sum()
}

/// Points a line runs through without a break: each point's index and its place.
pub(crate) type Run = Vec<(usize, (f64, f64))>;

/// `placed`, a series' points by index, split into the runs its line is drawn in: a blank ends a
/// run unless `joined` says the line runs past it.
pub(crate) fn runs(placed: &[Option<(f64, f64)>], joined: impl Fn(usize) -> bool) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    let mut open = false;
    for (index, point) in placed.iter().enumerate() {
        match point {
            Some(point) => {
                match runs.last_mut().filter(|_| open) {
                    Some(run) => run.push((index, *point)),
                    None => runs.push(vec![(index, *point)]),
                }
                open = true;
            }
            None => open &= joined(index),
        }
    }
    runs
}

#[cfg(test)]
mod tests;
