//! The codes and the units values are written in, and series stacked and laid out in slots.

use std::ptr;

use typecore_model::chart::{
    AxisGroup, ChartAxis, ChartData, ChartGrouping, ChartSeries, PointName,
};

use super::numbers::{Numbers, Written};
use super::unit_divisor;
use crate::chart::combo::values_over;
use crate::chart::context::Chart;

/// `name`, which names a point of a chart, as it is drawn: a number in the format of its cell.
pub(crate) fn point_name(numbers: &Numbers, name: PointName) -> String {
    match name {
        PointName::Text(text) => text,
        PointName::Number { value, format } => numbers.text(value, format.as_deref()),
    }
}

/// How the series of a bar, line or area chart stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stacking {
    /// Each series is drawn from the same baseline, which is what a chart that states no
    /// grouping does.
    None,
    /// Each series starts where the one below it ended.
    Stacked,
    /// The same, with each category normalised to the whole.
    Percent,
}

/// `c:grouping` read as a stacking.
pub(crate) fn stacking(chart: &ChartData<'_>) -> Stacking {
    match chart.grouping {
        Some(ChartGrouping::Stacked) => Stacking::Stacked,
        Some(ChartGrouping::PercentStacked) => Stacking::Percent,
        _ => Stacking::None,
    }
}

/// The format code `axis` states for its labels; `None` where it states none, or takes that of the cells it is
/// drawn from.
pub(crate) fn stated_code<'a>(axis: &'a ChartAxis<'_>) -> Option<&'a str> {
    axis.number_format.as_ref()?.stated()
}

/// What the ticks of a value axis are labelled by.
pub(crate) struct TickNumbers<'c> {
    numbers: &'c Numbers,
    code: Option<&'c str>,
    divisor: f64,
}

impl<'c> TickNumbers<'c> {
    /// Those of `axis`, a value axis of `chart`, in its display units.
    pub(crate) fn of(chart: &'c Chart<'_, '_>, axis: Option<&'c ChartAxis<'_>>) -> Self {
        Self {
            numbers: &chart.env.numbers,
            code: axis_code(chart, axis),
            divisor: unit_divisor(axis),
        }
    }

    /// The same, the values divided by `divisor`.
    pub(crate) fn divided_by(self, divisor: f64) -> Self {
        Self { divisor, ..self }
    }

    /// The label of the tick at `value`.
    pub(crate) fn label(&self, value: f64) -> Written {
        self.numbers.on_axis(value / self.divisor, self.code)
    }
}

/// The format code of the labels of `axis`, a value axis of `chart`: the one it states, or that of the first cell of
/// the first series over it, but `0%` where its charts stack to the whole.
///
/// PowerPoint 16.114 for Mac wrote 0% to 120% beside percent-stacked columns and lines whose axis said
/// `General` linked to the source (`testing/powerpoint-probes/chart-drawing`, `errors`), and 5.00 to 35.00
/// beside columns of cells in `0.00` whose axis said `General` or `0` linked to them (`dates`). The first cell's own
/// format comes before that of all of them, and a format an axis has linked to cells that state none is not used
/// (`testing/powerpoint-probes/number-formats`).
pub(crate) fn axis_code<'a>(
    chart: &'a ChartData<'_>,
    axis: Option<&'a ChartAxis<'_>>,
) -> Option<&'a str> {
    let axis = axis?;
    if let Some(code) = stated_code(axis) {
        return Some(code);
    }
    if of_shares(chart, axis) {
        return Some("0%");
    }
    cells_code(chart, axis)
}

/// The format code of the first cell of the first series over `axis`, a value axis of `chart`: of its values, or of its
/// X values where the axis runs across a scatter or a bubble chart.
fn cells_code<'a>(chart: &'a ChartData<'_>, axis: &ChartAxis<'_>) -> Option<&'a str> {
    let is_one_of = |axes: [&Option<ChartAxis<'_>>; 2]| {
        let mut axes = axes.into_iter().flatten();
        axes.any(|held| ptr::eq(held, axis))
    };
    if is_one_of([&chart.category_axis, &chart.secondary_category_axis]) {
        return chart
            .series
            .iter()
            .find_map(|series| series.x_formats.at(0));
    }
    let pair = pair_of(chart, axis);
    let mut over = chart.series.iter().filter(|series| {
        let own = series.axis_group.unwrap_or_default();
        !chart.is_combo || values_over(chart, own) == pair
    });
    over.next()?.value_formats.at(0)
}

/// The pair of axes of `chart` the value axis `axis` belongs to.
fn pair_of(chart: &ChartData<'_>, axis: &ChartAxis<'_>) -> AxisGroup {
    let second = chart.secondary_value_axis.as_ref();
    if second.is_some_and(|second| ptr::eq(second, axis)) {
        AxisGroup::Secondary
    } else {
        AxisGroup::Primary
    }
}

/// Whether a chart over the value axis `axis` of `chart` stacks its values to the whole.
fn of_shares(chart: &ChartData<'_>, axis: &ChartAxis<'_>) -> bool {
    if !chart.is_combo {
        return stacking(chart) == Stacking::Percent;
    }
    let pair = pair_of(chart, axis);
    let mut over = chart.sub_charts.iter().filter(|sub| sub.axis_group == pair);
    over.any(|sub| sub.grouping == Some(ChartGrouping::PercentStacked))
}

/// Where each series' segment starts and ends once the series below it have been stacked.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StackLayout {
    /// `bases[series][category]`: the value the segment starts at.
    pub bases: Vec<Vec<f64>>,
    /// `tops[series][category]`: the value it ends at.
    pub tops: Vec<Vec<f64>>,
    /// The highest point any stack reaches.
    pub max: f64,
    /// The lowest point any stack reaches; `0.0` when nothing is negative.
    pub min: f64,
    /// `units[category]`: what 1 of the numbers of a category comes to in its stack, 1 over the sum of
    /// their magnitudes in percent mode and otherwise 1.
    pub units: Vec<f64>,
}

impl StackLayout {
    /// The value the segment of a series ends at in a category.
    pub(crate) fn top(&self, series: usize, category: usize) -> f64 {
        let row = self.tops.get(series);
        row.and_then(|row| row.get(category))
            .copied()
            .unwrap_or(0.0)
    }

    /// What 1 of the numbers of a category comes to in its stack.
    pub(crate) fn unit(&self, category: usize) -> f64 {
        self.units.get(category).copied().unwrap_or(1.0)
    }
}

/// The series of one chart stacked, category by category.
///
/// Positive values pile upward from zero and negative values downward, which is how a
/// spreadsheet stacks a mixed series. In percent mode each category is divided by the sum
/// of its magnitudes, so the stacks meet at one.
pub(crate) fn stack_layout(
    series: &[ChartSeries<'_>],
    cat_count: usize,
    percent: bool,
) -> StackLayout {
    let mut bases = vec![vec![0.0; cat_count]; series.len()];
    let mut tops = vec![vec![0.0; cat_count]; series.len()];
    let mut max = 0.0_f64;
    let mut min = 0.0_f64;
    let mut units = Vec::with_capacity(cat_count);
    for c in 0..cat_count {
        let total: f64 = series
            .iter()
            .filter_map(|s| s.values.get(c))
            .filter(|v| v.is_finite())
            .map(|v| v.abs())
            .sum();
        units.push(match (percent, total) {
            (false, _) => 1.0,
            (true, 0.0) => 0.0,
            (true, total) => 1.0 / total,
        });
        let mut up = 0.0_f64;
        let mut down = 0.0_f64;
        for (s_idx, s) in series.iter().enumerate() {
            let raw = s.values.get(c).copied().unwrap_or(0.0);
            if !raw.is_finite() {
                bases[s_idx][c] = up;
                tops[s_idx][c] = up;
                continue;
            }
            let value = if percent {
                if total == 0.0 { 0.0 } else { raw / total }
            } else {
                raw
            };
            if value < 0.0 {
                bases[s_idx][c] = down;
                down += value;
                tops[s_idx][c] = down;
            } else {
                bases[s_idx][c] = up;
                up += value;
                tops[s_idx][c] = up;
            }
        }
        max = max.max(up);
        min = min.min(down);
    }
    StackLayout {
        bases,
        tops,
        max,
        min,
        units,
    }
}

/// Where the bars of one category sit inside its slot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BarSlots {
    /// The width (or height) of one bar.
    pub size: f64,
    /// From the slot's start to the first bar's start.
    pub offset: f64,
    /// From one series' bar to the next.
    pub step: f64,
}

/// The bars of one category laid out across `slot`.
///
/// `c:gapWidth` is the gap between category clusters and `c:overlap` how far consecutive
/// bars overlap, both as percentages of one bar's width. Unstated, the gap is the schema's
/// 150 and the overlap 0, for a stacked chart as for a clustered one: PowerPoint for Mac
/// 16.113 drew a two-series bar chart stating neither with each bar 1 / 3.5 of its
/// category, and a three-series stacked one with each series one bar to the side of the
/// one below (`c:overlap val="100"` put them in one column).
pub(crate) fn bar_slots(
    slot: f64,
    series_count: usize,
    gap_width: Option<f64>,
    overlap: Option<f64>,
) -> BarSlots {
    let count = series_count.max(1) as f64;
    let gap = gap_width.unwrap_or(150.0).max(0.0);
    let overlap = overlap.unwrap_or(0.0);
    let denominator = (count - (count - 1.0) * overlap / 100.0 + gap / 100.0).max(0.01);
    let size = slot / denominator;
    BarSlots {
        size,
        offset: size * gap / 200.0,
        step: size * (1.0 - overlap / 100.0),
    }
}
