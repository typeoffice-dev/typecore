//! Line charts: where the axes and the points of the series stand. [`super::layers`] draws the series.

use typecore_draw::Item;

use super::Parts;
use super::axes::{category_axis_inside, category_reversed, level_labels, sided_value_axis};
use super::axis_lines::sided_axis_lines;
use super::grid::{CategoryGrid, PlotScale, plot_scale};
use super::layers::LinePlot;
use super::names::category_names;
use super::points::{plotted_points, points_between_categories};
use crate::chart::common::axis::{value_axis_grid, value_axis_labels};
use crate::chart::context::Chart;
use crate::chart::scale::baseline_ratio;
use crate::error::RenderError;

/// A line chart in the plot `(x, y, w, h)` of a frame `frame` px.
pub(crate) fn line_chart(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    line_parts(chart, plot, frame, Parts::ALL)
}

/// The span the points of a plot `(x, w)` over `cat_count` categories run over, and the
/// divisor each category's position is a share of: every position is
/// `x + i / divisor * w`, so a plot whose points sit mid-category is the same formula over
/// a span narrowed by half a category at each end, and a category axis running `maxMin` is
/// the same formula run from the right.
pub(crate) fn point_span(
    chart: &Chart<'_, '_>,
    x: f64,
    w: f64,
    cat_count: usize,
) -> (f64, f64, f64) {
    let divisor = if cat_count > 1 {
        (cat_count - 1) as f64
    } else {
        1.0
    };
    let (x, w) = if points_between_categories(chart) {
        let half = w / cat_count as f64 / 2.0;
        if cat_count > 1 {
            (x + half, w - 2.0 * half)
        } else {
            (x + half, w)
        }
    } else {
        (x, w)
    };
    let (x, w) = if category_reversed(chart) {
        (x + w, -w)
    } else {
        (x, w)
    };
    (x, w, divisor)
}

/// A line or area chart's gridlines, those of the value axis, then of the category axis.
pub(crate) fn upright_grid(
    chart: &Chart<'_, '_>,
    plot: &PlotScale,
    plot_rect: (f64, f64, f64, f64),
    cat_count: usize,
) -> Result<Vec<Item>, RenderError> {
    let (x, y, w, h) = plot_rect;
    let axis = sided_value_axis(chart, plot_rect);
    let mut out = value_axis_grid(&plot.scale, (x, y, h), axis)?;
    let grid = CategoryGrid::of(chart, w, cat_count);
    out.extend(grid.items(chart, plot_rect, false)?);
    Ok(out)
}

/// The labels of the axes of a column, line or area chart: the values, and the names of the categories and
/// their levels, each category in a slot `slot` px wide with its `middle` there.
pub(crate) fn upright_axis_labels(
    chart: &Chart<'_, '_>,
    plot: &PlotScale,
    plot_rect: (f64, f64, f64, f64),
    (cat_count, slot): (usize, f64),
    middle: impl Fn(usize) -> f64,
) -> Result<Vec<Item>, RenderError> {
    let (x, y, _, h) = plot_rect;
    let axis = sided_value_axis(chart, plot_rect);
    let mut out = value_axis_labels(&plot.scale, (x, y, h), axis)?;
    let inside = category_axis_inside(chart, &plot.scale);
    let line_y = inside.map(|ratio| y + h - ratio * h);
    out.extend(category_names(chart, (y, h), line_y, slot, middle)?);
    let reversed = category_reversed(chart);
    out.extend(level_labels(chart, plot_rect, cat_count, reversed)?);
    Ok(out)
}

/// [`line_chart`] drawing the part of the plot `parts` names.
#[allow(clippy::too_many_lines)]
pub(crate) fn line_parts(
    chart: &Chart<'_, '_>,
    plot_rect: (f64, f64, f64, f64),
    frame: (f64, f64),
    parts: Parts,
) -> Result<Vec<Item>, RenderError> {
    if chart.series.is_empty() {
        return Ok(Vec::new());
    }
    // A date axis lays its points out in time slots (`crate::chart::dates`).
    let dated = chart.dated();
    let dated_view = dated.as_ref().map(|d| chart.with_dates(&d.chart, &d.ticks));
    let chart = dated_view.as_ref().unwrap_or(chart);
    // The category a point belongs to and the slot it stands in.
    let category_of = |i: usize| dated.as_ref().map_or(i, |d| d.slot(i));
    let slot_of = |i: usize| chart.empty.before + category_of(i);
    let cat_count = chart.slots();
    if cat_count == 0 {
        return Ok(Vec::new());
    }
    let (_, y, _, h) = plot_rect;
    let Some(plot) = plot_scale(chart, cat_count, h, false)? else {
        return Ok(Vec::new());
    };
    let scale = &plot.scale;
    let mut out = Vec::new();
    if parts.grid {
        out.extend(upright_grid(chart, &plot, plot_rect, cat_count)?);
    }
    // The axis lines and tick marks lie under the line: the PDF PowerPoint 16.113.4 for Mac
    // saved of a 6 pt line lying on both 4 pt axes drew the gridlines, then the axis lines
    // and tick marks, then the line (`testing/powerpoint-probes/chart-plot-area`,
    // `axis-order`), and its data labels after both (`label-order`).
    if parts.marks {
        out.extend(sided_axis_lines(chart, &plot, plot_rect, cat_count)?);
    }
    let (x, w, divisor) = point_span(chart, plot_rect.0, plot_rect.2, cat_count);
    let slot = w.abs() / divisor;
    let axis_labels = || {
        let middle = |c: usize| x + (c as f64 / divisor) * w;
        upright_axis_labels(chart, &plot, plot_rect, (cat_count, slot), middle)
    };
    if !parts.series && !parts.labels {
        if parts.axis_labels {
            out.extend(axis_labels()?);
        }
        return Ok(out);
    }
    let foot = y + h - baseline_ratio(scale, chart.category_axis.as_ref()) * h;
    // Category `n` is x = n, counted from 1.
    let first = chart.empty.before as f64;
    let along = |number: f64| x + ((first + number - 1.0) / divisor) * w;
    let lines = LinePlot {
        rect: plot_rect,
        frame,
        plot: &plot,
        points: plotted_points(
            chart,
            &plot,
            &slot_of,
            (divisor, chart.empty.ends(cat_count)),
            (x, y, w, h),
        ),
        along: &along,
        category_of: &category_of,
        slot,
        foot,
    };
    let (series, words) = lines.drawn(chart)?;
    if parts.series {
        out.extend(series);
    }
    if parts.labels {
        out.extend(words);
    }
    if parts.axis_labels {
        out.extend(axis_labels()?);
    }
    Ok(out)
}
