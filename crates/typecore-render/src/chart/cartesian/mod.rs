//! The cartesian chart family: bar and column, line, area, scatter and bubble (TypeSlides
//! 1's `cartesian.rs`).

pub(crate) mod area;
pub(crate) mod axes;
pub(crate) mod axis_lines;
pub(crate) mod bar;
mod bar_places;
mod bar_tips;
pub(crate) mod bubble;
#[cfg(test)]
mod decks;
mod empty_slots;
pub(crate) mod grid;
pub(crate) mod layers;
pub(crate) mod line;
pub(crate) mod names;
pub(crate) mod points;
pub(crate) mod scatter;

use typecore_draw::Item;
use typecore_model::chart::{ChartAxis, ChartData, ChartDataLabels, ChartSeries};

pub(crate) use self::empty_slots::EmptySlots;
use super::common::axis::axis_text;
use super::common::colors::point_color;
use super::common::drawn_label::point_label;
use super::common::labels::{PointFacts, PointFormats};
use super::context::Chart;
use super::label_place::Host;
use super::scale::{AutoRange, LABEL_DIGITS, Padding, ScaleLabel};
use super::trendline::{Fitted, trendline_extent};
use crate::error::RenderError;

/// Which of the two axes of a chart a part of it is drawn of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OfAxes {
    Both,
    Value,
    Category,
}

impl OfAxes {
    /// The value axis is one of them.
    pub(crate) const fn value(self) -> bool {
        !matches!(self, Self::Category)
    }

    /// The category axis is one of them, or of two value axes the one across.
    pub(crate) const fn category(self) -> bool {
        !matches!(self, Self::Value)
    }
}

/// Which parts of a cartesian plot a renderer draws: the gridlines, the axis lines and tick
/// marks, the series, the series' data labels and trendlines, and the labels of the axes.
///
/// A plot with one chart type draws them all, the axis lines and tick marks over a column,
/// bar or area chart's series and under a line chart's, the data labels over all of
/// them and the labels of the axes over those. A combination chart draws the first pair's
/// gridlines once, the area and bar sub-charts' series, the axis lines and tick marks, the
/// line, stock and scatter sub-charts' series, every sub-chart's data labels, then the
/// labels of the axes, so each part stands where it stands in a chart of one type. A scatter
/// or stock chart draws its axis lines and tick marks under its series, as a line chart does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct Parts {
    /// Draw the gridlines.
    pub grid: bool,
    /// Draw the axis lines and the tick marks.
    pub marks: bool,
    /// Draw the series.
    pub series: bool,
    /// Draw the series' data labels and trendlines.
    pub labels: bool,
    /// Draw the labels of the axes.
    pub axis_labels: bool,
    /// Whose gridlines, lines, tick marks and labels these are.
    pub axes: OfAxes,
}

impl Parts {
    const NONE: Self = Self {
        grid: false,
        marks: false,
        series: false,
        labels: false,
        axis_labels: false,
        axes: OfAxes::Both,
    };
    /// Every part.
    pub(crate) const ALL: Self = Self {
        grid: true,
        marks: true,
        series: true,
        labels: true,
        axis_labels: true,
        axes: OfAxes::Both,
    };
    /// The gridlines alone.
    pub(crate) const GRID: Self = Self {
        grid: true,
        ..Self::NONE
    };
    /// The axis lines and the tick marks alone.
    pub(crate) const MARKS: Self = Self {
        marks: true,
        ..Self::NONE
    };
    /// The series alone.
    pub(crate) const SERIES: Self = Self {
        series: true,
        ..Self::NONE
    };
    /// The data labels and the trendlines alone.
    pub(crate) const LABELS: Self = Self {
        labels: true,
        ..Self::NONE
    };
    /// The labels of the axes alone.
    pub(crate) const AXIS_LABELS: Self = Self {
        axis_labels: true,
        ..Self::NONE
    };

    /// The same parts of `axes` alone.
    pub(crate) const fn of(self, axes: OfAxes) -> Self {
        Self { axes, ..self }
    }
}

/// How `axis`, a value axis across the plot where it is `horizontal` and up it otherwise, chooses its
/// automatic bounds and unit: by the room the layout found for the scales ([`Chart::scales`]) and by its own
/// labels.
pub(crate) fn fitted_range(
    chart: &Chart<'_, '_>,
    axis: Option<&ChartAxis<'_>>,
    horizontal: bool,
    padding: Padding,
) -> Result<AutoRange, RenderError> {
    let length = if horizontal {
        chart.scales.across
    } else {
        chart.scales.up
    };
    Ok(AutoRange::Fitted {
        budget: scale_label(chart, axis)?.intervals(length, horizontal),
        padding,
    })
}

/// The label of a number beside `axis`, as its automatic scale reckons with it.
fn scale_label(
    chart: &Chart<'_, '_>,
    axis: Option<&ChartAxis<'_>>,
) -> Result<ScaleLabel, RenderError> {
    let text = axis_text(chart, axis)?;
    let body = axis.and_then(|axis| axis.text_properties);
    Ok(ScaleLabel {
        width: LABEL_DIGITS * chart.body_width(body, "0")?,
        line: text.size * text.metrics.hhea_line,
        turn: text.turn.unwrap_or(0.0),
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
/// into the points its trendlines are fitted to, and `over` a place along the axis into the number the fit is made
/// over ([`Fitted::over`]).
pub(crate) fn trended_extent(
    chart: &ChartData<'_>,
    extent: (f64, f64),
    points: impl Fn(&ChartSeries<'_>) -> Vec<(f64, f64)>,
    over: &dyn Fn(f64) -> f64,
) -> (f64, f64) {
    chart
        .series
        .iter()
        .filter(|s| !s.trendlines.is_empty())
        .filter_map(|s| {
            let points = points(s);
            let fitted = Fitted {
                points: &points,
                over,
            };
            trendline_extent(&s.trendlines, fitted)
        })
        .fold(extent, |(lo, hi), (a, b)| (lo.min(a), hi.max(b)))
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
    let category = chart.point_name(index);
    let facts = PointFacts {
        value,
        category: category.as_deref(),
        percent: None,
        bubble_size: None,
        x: None,
        formats: PointFormats::of(series, index),
    };
    match point.text(&facts, &chart.env.numbers) {
        Some(written) => point_label(
            chart,
            point,
            &written,
            (host, point_color(chart, series, index as u32)),
            frame,
        ),
        None => Ok(Vec::new()),
    }
}
