//! A cartesian plot's value scale, its categories' slots, and the category axis's gridlines.

use typecore_draw::Item;
use typecore_model::chart::{ChartAxis, ChartData, ChartSeries};

use super::axes::{category_reversed, horizontal_bars};
use super::axis_lines::value_line;
use super::empty_slots::widened;
use super::points::{category_points, points_between_categories};
use super::{fitted_range, trended_extent, value_extent};
use crate::chart::common::axis::{axis_line_drawn, major_gridline, minor_gridline};
use crate::chart::common::values::{StackLayout, Stacking, stack_layout, stacking};
use crate::chart::context::Chart;
use crate::chart::error_bars::{ErrorAxis, reach};
use crate::chart::paint::segment;
use crate::chart::scale::{AxisScale, Padding, baseline_value, build_scale, draws_nth, on_axis};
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
    /// The interval one series' point covers on the value axis: its base and its top. The first of a stack
    /// begins at the end of the axis nearest to zero where zero lies past it, and every other where the one
    /// before it ends though that lies past the axis (PowerPoint 16.114,
    /// `testing/powerpoint-probes/chart-drawing`, `layers`, stacked columns with a line round them).
    pub(crate) fn segment(&self, series_index: usize, category: usize, value: f64) -> (f64, f64) {
        match &self.stack {
            Some(layout) => (
                layout
                    .bases
                    .get(series_index)
                    .and_then(|row| row.get(category))
                    .copied()
                    .filter(|base| *base != 0.0)
                    .unwrap_or_else(|| baseline_value(&self.scale, None)),
                layout.top(series_index, category),
            ),
            None => (self.baseline, value),
        }
    }

    /// What 1 of the numbers of a category comes to on the value axis: a share of their sum in a chart of
    /// shares, else 1.
    pub(crate) fn unit(&self, category: usize) -> f64 {
        let stack = self.stack.as_ref();
        stack.map_or(1.0, |layout| layout.unit(category))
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
    /// Whether an axis that chooses its ends by itself ends at the whole: that of a chart of shares whose
    /// error bars do not reach out of it.
    pub whole: bool,
    /// Where each series' segment starts and ends, when stacked.
    pub stack: Option<StackLayout>,
}

/// What `chart`'s series cover along the value axis, `None` for a chart that plots no value
/// other than zero.
pub(crate) fn plot_extent(chart: &Chart<'_, '_>, cat_count: usize) -> Option<PlotExtent> {
    let mode = stacking(chart);
    let mut whole = false;
    let (low, high, stack) = match mode {
        Stacking::None => {
            let points = |series: &ChartSeries<'_>| {
                category_points(&series.values, &|point| chart.category_of(point))
            };
            let over = |place: f64| chart.fitted_over(place);
            let (lo, hi) = trended_extent(chart, value_extent(&chart.series), points, &over);
            let own = |_: usize, _: usize, value: f64| value;
            let (lo, hi) = barred_extent(chart, (lo, hi), &own, &|_| 1.0);
            if lo == 0.0 && hi == 0.0 {
                return None;
            }
            (lo, hi, None)
        }
        Stacking::Stacked | Stacking::Percent => {
            // Several points of a date axis may stand in one of its slots.
            let points = chart.series.iter().map(|series| series.values.len());
            let points = points.max().unwrap_or(0).max(cat_count);
            let layout = stack_layout(&chart.series, points, mode == Stacking::Percent);
            if layout.max == 0.0 && layout.min == 0.0 {
                return None;
            }
            let ends = (layout.min, layout.max);
            let top = |series: usize, category: usize, _: f64| layout.top(series, category);
            let barred = barred_extent(chart, ends, &top, &|c| layout.unit(c));
            whole = mode == Stacking::Percent && barred == ends;
            (barred.0, barred.1, Some(layout))
        }
    };
    Some(PlotExtent {
        low,
        high,
        mode,
        whole,
        stack,
    })
}

/// `extent` widened to the ends of the error bars of `chart` along its value axis: `at` is the value a point
/// of a series, a category and a value stands at, and `unit` what 1 of the values of a category comes to.
fn barred_extent(
    chart: &ChartData<'_>,
    extent: (f64, f64),
    at: &dyn Fn(usize, usize, f64) -> f64,
    unit: &dyn Fn(usize) -> f64,
) -> (f64, f64) {
    let bars = chart.series.iter().enumerate();
    bars.filter(|(_, series)| !series.error_bars.is_empty())
        .fold(extent, |extent, (index, series)| {
            let place = |value| on_axis(chart.value_axis.as_ref(), value);
            let axis = ErrorAxis {
                at: &|category, value| at(index, category, value),
                unit,
                ..ErrorAxis::of(horizontal_bars(chart), &series.values, &place)
            };
            widened(extent, reach(series, &axis))
        })
}

/// The scale `axis` takes over `low` to `high`: its own statements, else
/// the automatic range and unit, which ends at the `whole` of a chart of shares ([`PlotExtent::whole`]).
///
/// PowerPoint 16.114 for Mac ran a percent-stacked chart with an error bar past the whole to 120 and 140 per
/// cent, and one with bars past both ends from -40 to 160
/// (`testing/powerpoint-probes/chart-drawing`, `errors`).
pub(crate) fn value_scale(
    chart: &Chart<'_, '_>,
    axis: Option<&ChartAxis<'_>>,
    (low, high): (f64, f64),
    whole: bool,
    horizontal: bool,
) -> Result<AxisScale, RenderError> {
    let auto = fitted_range(chart, axis, horizontal, Padding::Category)?;
    Ok(if whole {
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
/// `c:grouping` asks for. The value axis of a `horizontal` bar chart runs across the plot.
pub(crate) fn plot_scale(
    chart: &Chart<'_, '_>,
    cat_count: usize,
    horizontal: bool,
) -> Result<Option<PlotScale>, RenderError> {
    let Some(extent) = plot_extent(chart, cat_count) else {
        return Ok(None);
    };
    let scale = value_scale(
        chart,
        chart.value_axis.as_ref(),
        (extent.low, extent.high),
        extent.whole,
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

/// Whether the bar of the point `index` of `series`, which runs from one value of its axis to another, takes the
/// inverted fill.
///
/// It does where it runs towards the lesser values, and the series, or the point, does not state
/// `<c:invertIfNegative val="0"/>`: PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `pairs`, drew
/// the columns and the bars of series without the element white with a border where they hung from a category axis at
/// the greatest value, though every value was above nought.
pub(crate) fn inverts(series: &ChartSeries<'_>, index: u32, (from, to): (f64, f64)) -> bool {
    let stated = series
        .data_point(index)
        .and_then(|dp| dp.invert_if_negative)
        .or(series.invert_if_negative);
    to < from && stated.unwrap_or(true)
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
    /// `count` slots that share `span` alike.
    pub(crate) fn shares(span: f64, count: usize) -> Self {
        Self {
            size: span / count as f64,
            on_ticks: false,
        }
    }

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

/// The `count` slots of a category axis laid out in `cats` along the bottom of the plot `rect`, or `upright`
/// beside it, without the empty ones before its first category: how many there are and the part of the plot
/// they take.
pub(crate) fn named_slots(
    chart: &Chart<'_, '_>,
    cats: CategorySlots,
    count: usize,
    (x, y, w, h): (f64, f64, f64, f64),
    upright: bool,
) -> (usize, (f64, f64, f64, f64)) {
    let before = cats.size * chart.empty.before as f64;
    // The categories run from the left and from the foot, and turned round from the other end.
    let from_end = category_reversed(chart);
    let rect = match (upright, from_end) {
        (false, false) => (x + before, y, w - before, h),
        (false, true) => (x, y, w - before, h),
        (true, false) => (x, y, w, h - before),
        (true, true) => (x, y + before, w, h - before),
    };
    (count - chart.empty.before, rect)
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
                (marked_ticks(axis, ticks), minor)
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

    /// Where the position `at` of the category axis of `chart`, from its start, stands on the page, px: the
    /// axis runs along the foot of a plot at `(x, y, w, h)` from its left, or `upright` beside it from its
    /// foot, and turned round from the other end.
    pub(super) fn on_page(
        chart: &ChartData<'_>,
        (x, y, w, h): (f64, f64, f64, f64),
        upright: bool,
        at: f64,
    ) -> f64 {
        match (upright, category_reversed(chart)) {
            (false, false) => x + at,
            (false, true) => x + w - at,
            (true, false) => y + h - at,
            (true, true) => y + at,
        }
    }

    /// The gridlines drawn across a plot at `(x, y, w, h)`, the category axis running along
    /// its bottom, or up its left side when `vertical`. The one where the line of the value axis is drawn
    /// lies under that line and is left out (`testing/powerpoint-probes/chart-drawing`, `layers`).
    pub(crate) fn items(
        &self,
        chart: &Chart<'_, '_>,
        plot: (f64, f64, f64, f64),
        vertical: bool,
    ) -> Result<Vec<Item>, RenderError> {
        let (x, y, w, h) = plot;
        let axis = chart.category_axis.as_ref();
        let line = value_line(chart, plot);
        let covered = axis_line_drawn(chart, chart.value_axis.as_ref())?.then_some(line);
        let mut out = Vec::new();
        for (positions, line) in [
            (&self.minor, minor_gridline(chart, axis)?),
            (&self.major, major_gridline(chart, axis)?),
        ] {
            let mut paths = Vec::new();
            for &at in positions {
                let at = Self::on_page(chart, plot, vertical, at);
                if covered.is_some_and(|line| (line - at).abs() < 1e-6) {
                    continue;
                }
                paths.push(if vertical {
                    let at = snap::along_y(at, y, y + h);
                    segment(x, at, x + w, at)?
                } else {
                    let at = snap::along_x(at, x, x + w);
                    segment(at, y, at, y + h)?
                });
            }
            out.extend(chart.env.stroked_at_once(paths, line.as_ref())?);
        }
        Ok(out)
    }
}

/// A date axis's major and minor marks along an axis `span` long, from its start, where the
/// chart is laid out in time slots: on the slot boundaries [`DateTicks`] names under
/// `between`, on those slots' middles under `midCat`; the minor marks of an axis stating no
/// minor unit halfway between two major ones (`crate::chart::dates`).
pub(crate) fn date_marks(
    chart: &Chart<'_, '_>,
    span: f64,
    count: usize,
) -> Option<(Vec<f64>, Vec<f64>)> {
    let ticks = chart.dates?.ticks(chart.date_step(), chart.empty);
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
pub(super) fn category_ticks(chart: &ChartData<'_>, span: f64, count: usize) -> Vec<f64> {
    let cats = CategorySlots::of(chart, span, count);
    if cats.on_ticks {
        (0..count).map(|c| cats.middle(c)).collect()
    } else {
        (0..=count).map(|c| cats.start(c)).collect()
    }
}

/// Those of the category axis's `ticks` that have a major mark and gridline: every `c:tickMarkSkip`th from
/// the first (PowerPoint 16.114, `testing/powerpoint-probes/chart-drawing`, `layers`: every third of four
/// categories had them at its start and three categories on).
pub(super) fn marked_ticks(axis: Option<&ChartAxis<'_>>, ticks: Vec<f64>) -> Vec<f64> {
    let skip = axis.and_then(|a| a.tick_mark_skip);
    let numbered = ticks.into_iter().enumerate();
    numbered
        .filter(|(index, _)| draws_nth(*index, skip))
        .map(|(_, tick)| tick)
        .collect()
}

/// The span `[start, start + len)` with each end put on the grid by `snapped` unless it stands on the
/// plot's `[lo, hi]`, as a start and a length.
pub(crate) fn snapped_span(
    start: f64,
    len: f64,
    (lo, hi): (f64, f64),
    snapped: fn(f64, f64, f64) -> f64,
) -> (f64, f64) {
    let from = snapped(start, lo, hi);
    let to = snapped(start + len, lo, hi);
    (from, to - from)
}
