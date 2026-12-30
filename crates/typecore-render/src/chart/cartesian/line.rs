//! Line charts: where the axes and the points of the series stand. [`super::layers`] draws the series.

use typecore_draw::Item;

use super::axes::{category_axis_inside, category_reversed, sided_value_axis};
use super::axis_lines::{in_drawing_order, sided_axis_lines};
use super::grid::{CategoryGrid, PlotScale, plot_scale};
use super::layers::LinePlot;
use super::names::category_names;
use super::points::{plotted_points, points_between_categories};
use super::{OfAxes, Parts};
use crate::chart::common::axis::{value_axis_grid, value_axis_labels};
use crate::chart::context::Chart;
use crate::chart::levels::LevelRows;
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

/// The gridlines of `axes` of a line or area chart, those of the value axis, then of the category axis, with the
/// border of its plot area over them.
pub(crate) fn upright_grid(
    chart: &Chart<'_, '_>,
    plot: &PlotScale,
    plot_rect: (f64, f64, f64, f64),
    cat_count: usize,
    axes: OfAxes,
) -> Result<Vec<Item>, RenderError> {
    let (x, y, w, h) = plot_rect;
    let mut out = Vec::new();
    if axes.value() {
        let axis = sided_value_axis(chart, plot_rect);
        out.extend(value_axis_grid(&plot.scale, (x, y, h), axis)?);
    }
    if axes.category() {
        let grid = CategoryGrid::of(chart, w, cat_count);
        out.extend(grid.items(chart, plot_rect, false)?);
    }
    Ok(chart.bordered(out))
}

/// The labels of `axes` of a column, line or area chart: the values, and the names of the categories and
/// their levels, each category in a slot `slot` px wide with its `middle` there.
pub(crate) fn upright_axis_labels(
    chart: &Chart<'_, '_>,
    plot: &PlotScale,
    plot_rect: (f64, f64, f64, f64),
    (cat_count, slot): (usize, f64),
    middle: impl Fn(usize) -> f64,
    axes: OfAxes,
) -> Result<Vec<Item>, RenderError> {
    let (x, y, _, h) = plot_rect;
    let mut values = Vec::new();
    if axes.value() {
        let axis = sided_value_axis(chart, plot_rect);
        values.extend(value_axis_labels(&plot.scale, (x, y, h), axis)?);
    }
    let mut names = Vec::new();
    if axes.category() {
        let inside = category_axis_inside(chart, &plot.scale);
        let line_y = inside.map(|ratio| y + h - ratio * h);
        names.extend(category_names(chart, (y, h), line_y, slot, middle)?);
        if let Some(rows) = LevelRows::of(chart, plot_rect, cat_count)? {
            names.extend(rows.names()?);
        }
    }
    Ok(in_drawing_order(chart, values, names).concat())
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
    let cat_count = chart.slots();
    if cat_count == 0 {
        return Ok(Vec::new());
    }
    let (_, y, _, h) = plot_rect;
    let Some(plot) = plot_scale(chart, cat_count, false)? else {
        return Ok(Vec::new());
    };
    let scale = &plot.scale;
    let mut out = Vec::new();
    if parts.grid {
        out.extend(upright_grid(
            chart, &plot, plot_rect, cat_count, parts.axes,
        )?);
    }
    // The axis lines and tick marks lie under the line: the PDF PowerPoint 16.113.4 for Mac
    // saved of a 6 pt line lying on both 4 pt axes drew the gridlines, then the axis lines
    // and tick marks, then the line (`testing/powerpoint-probes/chart-plot-area`,
    // `axis-order`), and its data labels after both (`label-order`).
    if parts.marks {
        out.extend(sided_axis_lines(
            chart, &plot, plot_rect, cat_count, parts.axes,
        )?);
    }
    let (x, w, divisor) = point_span(chart, plot_rect.0, plot_rect.2, cat_count);
    let slot = w.abs() / divisor;
    let axis_labels = || {
        let middle = |c: usize| x + (c as f64 / divisor) * w;
        let slots = (cat_count, slot);
        upright_axis_labels(chart, &plot, plot_rect, slots, middle, parts.axes)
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
            (divisor, chart.empty.ends(cat_count)),
            (x, y, w, h),
        ),
        along: &along,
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
