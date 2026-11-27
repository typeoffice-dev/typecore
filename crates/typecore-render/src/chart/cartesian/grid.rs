//! A cartesian plot's value scale, its categories' slots, and the category axis's
//! gridlines and tick marks.

use slideglance_draw::Item;
use typecore_model::chart::{ChartAxis, ChartData, ChartSeries};

use super::axes::category_reversed;
use super::points::{category_points, points_between_categories};
use super::{fitted_range, trended_extent, value_extent};
use crate::chart::common::axis::{axis_line, major_gridline, minor_gridline};
use crate::chart::common::values::{StackLayout, Stacking, stack_layout, stacking};
use crate::chart::common::{UNSTATED_TICK_MARK, minor_tick_lengths, tick_lengths};
use crate::chart::context::Chart;
use crate::chart::layout::sides::axis_sides;
use crate::chart::marker::{error_amount, error_bar};
use crate::chart::paint::segment;
use crate::chart::scale::{
    AxisScale, Padding, axis_is_deleted, baseline_value, build_scale, draws_nth,
};
use crate::chart::snap;
use crate::error::RenderError;

/// The interval a bar, line or area chart is laid out over, and the stacked geometry when
/// `c:grouping` asks for it.
pub(crate) struct PlotScale {
    /// The value axis's own scale.
    pub scale: AxisScale,
    /// Where each series' segment starts and ends, when stacked.
    pub stack: Option<StackLayout>,
    /// Which grouping the chart states.
    pub mode: Stacking,
    /// The value an unstacked segment grows from.
    pub baseline: f64,
}

impl PlotScale {
    /// The interval one series' point covers on the value axis: its base and its top.
    pub(crate) fn segment(&self, series_index: usize, category: usize, value: f64) -> (f64, f64) {
        match &self.stack {
            Some(layout) => (
                layout
                    .bases
                    .get(series_index)
                    .and_then(|row| row.get(category))
                    .copied()
                    .unwrap_or(0.0),
                layout
                    .tops
                    .get(series_index)
                    .and_then(|row| row.get(category))
                    .copied()
                    .unwrap_or(0.0),
            ),
            None => (self.baseline, value),
        }
    }
}

/// The values a bar, line or area chart's series reach on its value axis, and the stacked
/// geometry when `c:grouping` asks for it.
pub(crate) struct PlotExtent {
    /// The lowest value any series reaches.
    pub low: f64,
    /// The highest value any series reaches.
    pub high: f64,
    /// Which grouping the chart states.
    pub mode: Stacking,
    /// Where each series' segment starts and ends, when stacked.
    pub stack: Option<StackLayout>,
}

/// What `chart`'s series cover along the value axis, `None` for a chart that plots no value
/// other than zero.
pub(crate) fn plot_extent(chart: &ChartData<'_>, cat_count: usize) -> Option<PlotExtent> {
    let mode = stacking(chart);
    let (low, high, stack) = match mode {
        Stacking::None => {
            let (lo, hi) = trended_extent(chart, value_extent(&chart.series), |s| {
                category_points(&s.values, &|i| i)
            });
            if lo == 0.0 && hi == 0.0 {
                return None;
            }
            (lo, hi, None)
        }
        Stacking::Stacked | Stacking::Percent => {
            let layout = stack_layout(&chart.series, cat_count, mode == Stacking::Percent);
            if layout.max == 0.0 && layout.min == 0.0 {
                return None;
            }
            (layout.min, layout.max, Some(layout))
        }
    };
    Some(PlotExtent {
        low,
        high,
        mode,
        stack,
    })
}

/// The scale `axis` takes over `low` to `high`, `length` px long: its own statements, else
/// the automatic range and unit.
pub(crate) fn value_scale(
    chart: &Chart<'_, '_>,
    axis: Option<&ChartAxis<'_>>,
    (low, high): (f64, f64),
    mode: Stacking,
    length: f64,
    horizontal: bool,
) -> Result<AxisScale, RenderError> {
    let auto = fitted_range(chart, axis, length, horizontal, Padding::Category)?;
    Ok(if mode == Stacking::Percent {
        // A percent-stacked plot ends at 100 per cent exactly, with no margin past it.
        let mut axis = axis.cloned().unwrap_or_default();
        axis.max = axis.max.or(Some(high));
        if low >= 0.0 {
            axis.min = axis.min.or(Some(0.0));
        }
        build_scale(Some(&axis), low, high, auto)
    } else {
        build_scale(axis, low, high, auto)
    })
}

/// The value-axis scale of a bar, line or area chart, folding in the stacking
/// `c:grouping` asks for. `length` is the value axis's own length, which runs across the
/// plot for a horizontal bar chart.
pub(crate) fn plot_scale(
    chart: &Chart<'_, '_>,
    cat_count: usize,
    length: f64,
    horizontal: bool,
) -> Result<Option<PlotScale>, RenderError> {
    let Some(extent) = plot_extent(chart, cat_count) else {
        return Ok(None);
    };
    let scale = value_scale(
        chart,
        chart.value_axis.as_ref(),
        (extent.low, extent.high),
        extent.mode,
        length,
        horizontal,
    )?;
    if scale.is_degenerate() {
        return Ok(None);
    }
    let baseline = baseline_value(&scale, chart.category_axis.as_ref());
    Ok(Some(PlotScale {
        scale,
        stack: extent.stack,
        mode: extent.mode,
        baseline,
    }))
}

/// The format code an axis's labels are drawn through.
pub(crate) fn axis_format<'a>(axis: Option<&'a ChartAxis<'_>>) -> Option<&'a str> {
    axis.and_then(|a| a.number_format.as_ref())
        .map(|f| f.format_code.as_str())
}

/// The error bars of one series' point, given where the point sits and how a value maps to
/// pixels along the value axis.
pub(crate) fn error_bars(
    chart: &Chart<'_, '_>,
    series: &ChartSeries<'_>,
    index: usize,
    value: f64,
    point: (f64, f64),
    to_value_px: &dyn Fn(f64) -> f64,
) -> Result<Vec<Item>, RenderError> {
    let mut out = Vec::new();
    for bars in &series.error_bars {
        let amount = error_amount(bars, &series.values, index);
        let plus_px = to_value_px(value + amount.plus);
        let minus_px = to_value_px(value - amount.minus);
        out.extend(error_bar(chart, bars, point, plus_px, minus_px)?);
    }
    Ok(out)
}

/// Whether one bar takes the inverted fill.
pub(crate) fn inverts(series: &ChartSeries<'_>, index: u32, value: f64) -> bool {
    if value >= 0.0 {
        return false;
    }
    series
        .data_points
        .iter()
        .find(|dp| dp.idx == index)
        .and_then(|dp| dp.invert_if_negative)
        .or(series.invert_if_negative)
        .unwrap_or(false)
}

/// Where a bar chart's categories sit along a category axis `span` long.
///
/// Measured in PowerPoint for Mac 16.113 on column and bar charts saved as PDF: with the
/// value axis's `c:crossBetween` stating `between`, or nothing, each of `n` categories is a
/// slot of `span / n` and its cluster sits in the middle of its slot. Under `midCat` the
/// categories sit on the axis's ticks instead: a slot is `span / (n - 1)` (the whole span
/// for one category), each cluster is centred on its tick at `i / (n - 1)` of the span, and
/// the half clusters that fall outside the plot are cut off at its edge.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CategorySlots {
    /// The length of one category's slot.
    pub size: f64,
    /// Whether the slots are centred on the ticks (`midCat`) rather than laid between them.
    on_ticks: bool,
}

impl CategorySlots {
    pub(crate) fn of(chart: &ChartData<'_>, span: f64, count: usize) -> Self {
        let on_ticks = !points_between_categories(chart);
        let slots = if on_ticks { count.max(2) - 1 } else { count };
        Self {
            size: span / slots as f64,
            on_ticks,
        }
    }

    /// Where category `c`'s slot starts, from the start of the axis.
    pub(crate) fn start(self, c: usize) -> f64 {
        let start = c as f64 * self.size;
        if self.on_ticks {
            start - self.size / 2.0
        } else {
            start
        }
    }

    /// The middle of category `c`'s slot, from the start of the axis.
    pub(crate) fn middle(self, c: usize) -> f64 {
        self.start(c) + self.size / 2.0
    }
}

/// The category axis's gridlines across a plot, as the positions along the axis (from its
/// start, `span` long) at which they are drawn: the major ones on the axis's ticks, the
/// minor ones halfway between two ticks (PowerPoint 16.113.2 on four-category column, bar
/// and line charts under `between`, and three-category line and area charts under
/// `midCat`).
pub(crate) struct CategoryGrid {
    major: Vec<f64>,
    minor: Vec<f64>,
}

impl CategoryGrid {
    pub(crate) fn of(chart: &Chart<'_, '_>, span: f64, count: usize) -> Self {
        let axis = chart.category_axis.as_ref();
        let inside = |v: &f64| (-0.001..=span + 0.001).contains(v);
        let (major, minor) = match date_marks(chart, span, count) {
            Some(marks) => marks,
            None => {
                let ticks = category_ticks(chart, span, count);
                let minor = ticks
                    .windows(2)
                    .map(|w| f64::midpoint(w[0], w[1]))
                    .collect();
                (ticks, minor)
            }
        };
        let major = if axis.is_some_and(|a| a.major_gridlines) {
            major.into_iter().filter(inside).collect()
        } else {
            Vec::new()
        };
        let minor = if axis.is_some_and(|a| a.minor_gridlines) {
            minor.into_iter().filter(inside).collect()
        } else {
            Vec::new()
        };
        Self { major, minor }
    }

    /// The gridlines drawn across a plot at `(x, y, w, h)`, the category axis running along
    /// its bottom, or up its left side when `vertical`.
    pub(crate) fn items(
        &self,
        chart: &Chart<'_, '_>,
        (x, y, w, h): (f64, f64, f64, f64),
        vertical: bool,
    ) -> Result<Vec<Item>, RenderError> {
        let axis = chart.category_axis.as_ref();
        let mut out = Vec::new();
        for (positions, line) in [
            (&self.minor, minor_gridline(chart, axis)?),
            (&self.major, major_gridline(chart, axis)?),
        ] {
            for &at in positions {
                let (x1, y1, x2, y2) = if vertical {
                    let at = snap::along_y(y + h - at, y, y + h);
                    (x, at, x + w, at)
                } else {
                    let at = snap::along_x(x + at, x, x + w);
                    (at, y, at, y + h)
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

/// A date axis's major and minor marks along an axis `span` long, from its start, where the
/// chart is laid out in time slots: on the slot boundaries [`DateTicks`] names under
/// `between`, on those slots' middles under `midCat`; the minor marks of an axis stating no
/// minor unit halfway between two major ones (`crate::chart::dates`).
fn date_marks(chart: &Chart<'_, '_>, span: f64, count: usize) -> Option<(Vec<f64>, Vec<f64>)> {
    let ticks = chart.dates?;
    let cats = CategorySlots::of(chart, span, count);
    let at = |b: &usize| {
        if cats.on_ticks {
            (*b < count).then(|| cats.middle(*b))
        } else {
            Some(cats.start(*b))
        }
    };
    let major: Vec<f64> = ticks.major.iter().filter_map(at).collect();
    let minor = match &ticks.minor {
        Some(minor) => minor.iter().filter_map(at).collect(),
        None => major
            .windows(2)
            .map(|w| f64::midpoint(w[0], w[1]))
            .collect(),
    };
    Some((major, minor))
}

/// The category axis's ticks along an axis `span` long, from its start: the slot boundaries
/// under `between`, both ends included, and the categories themselves under `midCat`.
fn category_ticks(chart: &ChartData<'_>, span: f64, count: usize) -> Vec<f64> {
    let cats = CategorySlots::of(chart, span, count);
    if cats.on_ticks {
        (0..count).map(|c| cats.middle(c)).collect()
    } else {
        (0..=count).map(|c| cats.start(c)).collect()
    }
}

/// The category axis's own major and minor tick marks, on its line along the bottom or top
/// of a plot at `(x, y, w, h)`, or up its left or right side when `vertical`.
///
/// Measured in PowerPoint 16.113.2's PDF export on three- and six-category column, bar and
/// line charts: the major marks stood on the axis's ticks, every `c:tickMarkSkip`th of them
/// from the first, 3.17 pt to a side; the minor marks stood halfway between two ticks and
/// once more at the axis's far end in category order, 2.38 pt to a side. `out` marks point
/// away from the plot; `in` marks into it. An axis stating neither mark drew both across its
/// line.
pub(crate) fn category_tick_marks(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    count: usize,
    vertical: bool,
) -> Result<Vec<Item>, RenderError> {
    category_tick_marks_at(chart, plot, count, vertical, None)
}

/// [`category_tick_marks`] for an axis standing `inside_ratio` of the way along the value
/// axis: its marks stand on that line and point away from the plot's low edge as they do
/// along it.
pub(crate) fn category_tick_marks_at(
    chart: &Chart<'_, '_>,
    (x, y, w, h): (f64, f64, f64, f64),
    count: usize,
    vertical: bool,
    inside_ratio: Option<f64>,
) -> Result<Vec<Item>, RenderError> {
    let axis = chart.category_axis.as_ref();
    let mut out = Vec::new();
    if axis_is_deleted(axis) || count == 0 {
        return Ok(out);
    }
    let span = if vertical { h } else { w };
    let inside = |v: &f64| (-0.001..=span + 0.001).contains(v);
    let (major, minor): (Vec<f64>, Vec<f64>) = match date_marks(chart, span, count) {
        Some((major, minor)) => (
            major.into_iter().filter(inside).collect(),
            minor.into_iter().filter(inside).collect(),
        ),
        None => {
            let ticks = category_ticks(chart, span, count);
            let far_end = if category_reversed(chart) { 0.0 } else { span };
            let minor = ticks
                .windows(2)
                .map(|w| f64::midpoint(w[0], w[1]))
                .chain(std::iter::once(far_end))
                .filter(inside)
                .collect();
            let skip = axis.and_then(|a| a.tick_mark_skip);
            let major = ticks
                .iter()
                .enumerate()
                .filter(|(i, v)| draws_nth(*i, skip) && inside(v))
                .map(|(_, v)| *v)
                .collect();
            (major, minor)
        }
    };
    let major_mark = axis.map_or(UNSTATED_TICK_MARK, |a| {
        a.major_tick_mark.unwrap_or(UNSTATED_TICK_MARK)
    });
    let minor_mark = axis.map_or(UNSTATED_TICK_MARK, |a| {
        a.minor_tick_mark.unwrap_or(UNSTATED_TICK_MARK)
    });
    let sides = axis_sides(chart);
    // Where the axis line stands across the axis, and which way is away from the plot.
    let (line, away) = match (
        vertical,
        inside_ratio,
        sides.vertical_right,
        sides.horizontal_top,
    ) {
        (true, Some(ratio), _, _) => (x + ratio * w, -1.0),
        (false, Some(ratio), _, _) => (y + h - ratio * h, 1.0),
        (true, None, true, _) => (x + w, 1.0),
        (true, None, false, _) => (x, -1.0),
        (false, None, _, true) => (y, -1.0),
        (false, None, _, false) => (y + h, 1.0),
    };
    let stated = chart.env.outline(axis.and_then(|a| a.line))?;
    let mark_line = axis_line(chart, stated.as_ref());
    for (positions, (in_len, out_len)) in [
        (&minor, minor_tick_lengths(minor_mark)),
        (&major, tick_lengths(major_mark)),
    ] {
        if in_len == 0.0 && out_len == 0.0 {
            continue;
        }
        let (from, to) = (line - away * in_len, line + away * out_len);
        for &at in positions {
            let (x1, y1, x2, y2) = if vertical {
                let at = snap::along_y(y + h - at, y, y + h);
                (from, at, to, at)
            } else {
                let at = snap::along_x(x + at, x, x + w);
                (at, from, at, to)
            };
            out.extend(
                chart
                    .env
                    .path_item(segment(x1, y1, x2, y2)?, None, mark_line.as_ref())?,
            );
        }
    }
    Ok(out)
}

/// The span `[start, start + len)` with each end on the grid unless it stands on the plot's
/// `[lo, hi]`, as a start and a length; `down` for a span along the chart's height.
pub(crate) fn snapped_span(start: f64, len: f64, lo: f64, hi: f64, down: bool) -> (f64, f64) {
    let along = if down { snap::along_y } else { snap::along_x };
    let from = along(start, lo, hi);
    let to = along(start + len, lo, hi);
    (from, to - from)
}

/// The part of `[start, start + len)` inside `[lo, hi]`, as a start and a length: the part
/// of a bar the plot does not cut off.
pub(crate) fn clipped(start: f64, len: f64, lo: f64, hi: f64) -> (f64, f64) {
    let from = start.max(lo);
    let to = (start + len).min(hi);
    (from, (to - from).max(0.0))
}
