//! The cartesian chart family: bar and column, line, area, scatter and bubble (TypeSlides
//! 1's `cartesian.rs`).

pub(crate) mod area;
pub(crate) mod axes;
pub(crate) mod bar;
mod bar_tips;
pub(crate) mod bubble;
pub(crate) mod grid;
pub(crate) mod line;
pub(crate) mod names;
pub(crate) mod points;
pub(crate) mod scatter;

use typecore_draw::Item;
use typecore_model::chart::{
    ChartAxis, ChartData, ChartDataLabels, ChartSeries, MAX_FORECAST_CATEGORIES,
};

use super::common::axis::axis_text;
use super::common::colors::point_color;
use super::common::drawn_label::point_label;
use super::common::labels::PointFacts;
use super::context::Chart;
use super::label_place::Host;
use super::scale::{AutoRange, Padding, interval_budget};
use super::trendline::trendline_extent;
use crate::error::RenderError;

/// Which parts of a cartesian plot a renderer draws: the axes' gridlines and labels, the
/// axis lines and tick marks, the series, and the series' data labels.
///
/// A plot with one chart type draws them all, the axis lines and tick marks over a column,
/// bar or area chart's series and under a line chart's, and the data labels over all of
/// them. A combination chart draws the first pair's gridlines and labels once, the area and
/// bar sub-charts' series, the axis lines and tick marks, the line, stock and scatter
/// sub-charts' series, then every sub-chart's data labels, so each part stands where it
/// stands in a chart of one type. A scatter or stock chart draws its axis lines and tick
/// marks under its series, as a line chart does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Parts {
    /// Draw the gridlines and the axis labels.
    pub furniture: bool,
    /// Draw the axis lines and the tick marks.
    pub marks: bool,
    /// Draw the series.
    pub series: bool,
    /// Draw the series' data labels.
    pub labels: bool,
}

impl Parts {
    /// Every part.
    pub(crate) const ALL: Self = Self {
        furniture: true,
        marks: true,
        series: true,
        labels: true,
    };
    /// The gridlines and the axis labels alone.
    pub(crate) const FURNITURE: Self = Self {
        furniture: true,
        marks: false,
        series: false,
        labels: false,
    };
    /// The axis lines and the tick marks alone.
    pub(crate) const MARKS: Self = Self {
        furniture: false,
        marks: true,
        series: false,
        labels: false,
    };
    /// The series alone.
    pub(crate) const SERIES: Self = Self {
        furniture: false,
        marks: false,
        series: true,
        labels: false,
    };
    /// The data labels alone.
    pub(crate) const LABELS: Self = Self {
        furniture: false,
        marks: false,
        series: false,
        labels: true,
    };
}

/// How a value axis of `length` px whose labels `axis` draws chooses its automatic bounds
/// and unit ([`interval_budget`], [`Padding`]).
pub(crate) fn fitted_range(
    chart: &Chart<'_, '_>,
    axis: Option<&ChartAxis<'_>>,
    length: f64,
    horizontal: bool,
    padding: Padding,
) -> Result<AutoRange, RenderError> {
    let label_px = axis_text(chart, axis)?.size;
    Ok(AutoRange::Fitted {
        budget: interval_budget(length, label_px, horizontal),
        padding,
    })
}

/// The lowest and highest values `series` plot, `(0, 0)` for none.
pub(crate) fn value_extent<'s, 'e: 's>(
    series: impl IntoIterator<Item = &'s ChartSeries<'e>>,
) -> (f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for v in series
        .into_iter()
        .flat_map(|s| s.values.iter().copied())
        .filter(|v| v.is_finite())
    {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if lo > hi { (0.0, 0.0) } else { (lo, hi) }
}

/// The number of categories a chart plots.
pub(crate) fn category_count(chart: &ChartData<'_>) -> usize {
    if chart.categories.is_empty() {
        chart
            .series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(0)
    } else {
        chart.categories.len()
    }
}

/// `extent` widened to the values the series' trendlines reach. `points` turns a series
/// into the points its trendlines are fitted to.
pub(crate) fn trended_extent(
    chart: &ChartData<'_>,
    extent: (f64, f64),
    points: impl Fn(&ChartSeries<'_>) -> Vec<(f64, f64)>,
) -> (f64, f64) {
    chart
        .series
        .iter()
        .filter(|s| !s.trendlines.is_empty())
        .filter_map(|s| trendline_extent(&s.trendlines, &points(s)))
        .fold(extent, |(lo, hi), (a, b)| (lo.min(a), hi.max(b)))
}

/// The empty categories a category axis adds after its last for a trendline's
/// `c:forward`: as many as the longest forecast reaches into. PowerPoint 16 for Mac laid
/// the eight categories of `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slide 16, whose
/// trendline forecasts 2 periods, out in ten slots, the last two unlabelled.
pub(crate) fn forecast_categories(chart: &ChartData<'_>) -> usize {
    let longest = chart
        .series
        .iter()
        .flat_map(|s| s.trendlines.iter())
        .filter_map(|t| t.forward)
        .filter(|f| f.is_finite() && *f > 0.0)
        .fold(0.0_f64, f64::max);
    longest.ceil().min(MAX_FORECAST_CATEGORIES as f64) as usize
}

/// The data label of point `index` of a category series `series`, valued `value`, at
/// `host`: its typed text where it states one, else the parts its labels show; nothing
/// where the point draws no label.
pub(crate) fn category_label(
    chart: &Chart<'_, '_>,
    labels: Option<&ChartDataLabels<'_>>,
    series: &ChartSeries<'_>,
    index: usize,
    value: f64,
    host: Host,
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let Some(point) = chart.point_label_of(labels, series, index as u32) else {
        return Ok(Vec::new());
    };
    let category = chart.categories.get(index).map(String::as_str);
    let text = point.text(&PointFacts {
        value,
        category,
        series_name: series.name.as_deref(),
        percent: None,
        bubble_size: None,
        x: None,
    });
    match text {
        Some(text) => point_label(
            chart,
            point,
            &text,
            (host, point_color(chart, series, index as u32)),
            frame,
        ),
        None => Ok(Vec::new()),
    }
}
