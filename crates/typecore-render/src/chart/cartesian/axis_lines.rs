//! The axis lines of a plot and the tick marks on them, in the order they stand over one another.
//!
//! PowerPoint 16.114 for Mac draws the line of each axis with its tick marks over it, each in the look of its
//! own axis, and the axes in the reverse of the order the file states them in: the value axis, then the category
//! axis of a chart that states its category axis first, and of two value axes the one up the plot first
//! (`testing/powerpoint-probes/chart-drawing`, `layers`, `scatters` and `pairs`;
//! `testing/powerpoint-probes/chart-plot-area`, `second-cat`).

use std::iter;

use typecore_draw::Item;
use typecore_model::chart::{ChartAxis, ChartData};

use super::OfAxes;
use super::axes::{category_axis_inside, horizontal_bars, sided_value_axis, value_axis_inside};
use super::grid::{CategoryGrid, PlotScale, category_ticks, date_marks, marked_ticks};
use crate::chart::common::UNSTATED_TICK_MARK;
use crate::chart::common::axis::{axis_line, axis_text, value_axis_marks};
use crate::chart::context::Chart;
use crate::chart::layout::sides::axis_sides;
use crate::chart::levels::{LevelRows, draws_level_rows};
use crate::chart::paint::segment;
use crate::chart::scale::axis_is_deleted;
use crate::chart::snap;
use crate::error::RenderError;

/// The place of `axis` among the axes of its file, the first at 0, as one the chart implies stands.
pub(crate) fn order_of(axis: Option<&ChartAxis<'_>>) -> usize {
    axis.map_or(0, |axis| axis.order)
}

/// What is drawn of the value axis of `chart` and of its category axis, in the order they are drawn in: the
/// reverse of the one the file states them in, the value axis first where it does not say.
pub(crate) fn in_drawing_order<T>(chart: &ChartData<'_>, value: T, category: T) -> [T; 2] {
    if order_of(chart.category_axis.as_ref()) > order_of(chart.value_axis.as_ref()) {
        [category, value]
    } else {
        [value, category]
    }
}

/// The line of `axis` between two points of the page, px, under its tick marks `marks`; an axis the source
/// deleted has no line.
pub(super) fn marked_line(
    chart: &Chart<'_, '_>,
    axis: Option<&ChartAxis<'_>>,
    [from, to]: [(f64, f64); 2],
    marks: Vec<Item>,
) -> Result<Vec<Item>, RenderError> {
    let mut out = Vec::new();
    if !axis_is_deleted(axis) {
        let stated = chart.env.outline(axis.and_then(|a| a.line))?;
        let line = axis_line(chart, stated.as_ref());
        let path = segment(from.0, from.1, to.0, to.1)?;
        out.extend(chart.env.path_item(path, None, line.as_ref())?);
    }
    out.extend(marks);
    Ok(out)
}

/// Where the line of the value axis of a bar, column, line or area chart stands over a plot at
/// `(x, y, w, h)`: its x, or its y over horizontal bars.
pub(crate) fn value_line(chart: &Chart<'_, '_>, (x, y, w, h): (f64, f64, f64, f64)) -> f64 {
    let sides = axis_sides(chart);
    if horizontal_bars(chart) {
        let out = chart.outside.value.line;
        return if sides.horizontal_top {
            y - out
        } else {
            y + h + out
        };
    }
    match value_axis_inside(chart) {
        Some(ratio) => x + ratio * w,
        None if sides.vertical_right => x + w,
        None => x,
    }
}

/// Where the line of a category axis stands on the page.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CategoryLine {
    /// Its y, or its x where it runs up the plot, px.
    pub at: f64,
    /// Which way its outside marks point: 1 down or right, -1 up or left.
    pub away: f64,
}

impl CategoryLine {
    /// That of `chart` over a plot at `(x, y, w, h)`: on the side of it [`axis_sides`] says, as far out as the chart
    /// says ([`Chart::outside`]), or `inside` of the way along the value axis. The marks of an axis inside the plot
    /// point as those of one on its side do: up over a value axis turned round (PowerPoint 16.114,
    /// `testing/powerpoint-probes/chart-drawing`, `layers`).
    fn of(chart: &Chart<'_, '_>, (x, y, w, h): (f64, f64, f64, f64), inside: Option<f64>) -> Self {
        let (sides, out) = (axis_sides(chart), chart.outside.category.line);
        let (edge, away) = match (horizontal_bars(chart), sides) {
            (true, sides) if sides.vertical_right => (x + w + out, 1.0),
            (true, _) => (x - out, -1.0),
            (false, sides) if sides.horizontal_top => (y - out, -1.0),
            (false, _) => (y + h + out, 1.0),
        };
        let at = match inside {
            Some(ratio) if horizontal_bars(chart) => x + ratio * w,
            Some(ratio) => y + h - ratio * h,
            None => edge,
        };
        Self { at, away }
    }
}

/// The lines and the tick marks of `axes` of a bar, column, line or area chart of `cat_count` categories, each
/// axis on the side [`axis_sides`] puts it or inside the plot where it crosses the other away from its end.
pub(crate) fn sided_axis_lines(
    chart: &Chart<'_, '_>,
    plot: &PlotScale,
    rect: (f64, f64, f64, f64),
    cat_count: usize,
    axes: OfAxes,
) -> Result<Vec<Item>, RenderError> {
    let (x, y, w, h) = rect;
    let bars = horizontal_bars(chart);
    let (mut value, mut category) = (Vec::new(), Vec::new());
    if axes.value() {
        let line = value_line(chart, rect);
        let ends = if bars {
            [(x, line), (x + w, line)]
        } else {
            [(line, y), (line, y + h)]
        };
        let marks = value_axis_marks(&plot.scale, (x, y, h), sided_value_axis(chart, rect))?;
        value.extend(marked_line(chart, chart.value_axis.as_ref(), ends, marks)?);
    }
    if axes.category() {
        let line = CategoryLine::of(chart, rect, category_axis_inside(chart, &plot.scale));
        // The rows of the names of several levels draw the tick marks with their dividers, and an axis over a
        // data table draws none (PowerPoint 16.114, `testing/powerpoint-probes/chart-drawing`, `layers`, a table
        // under columns on both sides of zero).
        let marks = if draws_level_rows(chart) {
            let rows = LevelRows::of(chart, rect, cat_count)?;
            rows.map_or_else(|| Ok(Vec::new()), |rows| rows.dividers())?
        } else if chart.data_table.is_some() {
            Vec::new()
        } else {
            category_tick_marks(chart, rect, cat_count, bars, line)?
        };
        let ends = if bars {
            [(line.at, y), (line.at, y + h)]
        } else {
            [(x, line.at), (x + w, line.at)]
        };
        category.extend(marked_line(
            chart,
            chart.category_axis.as_ref(),
            ends,
            marks,
        )?);
    }
    Ok(in_drawing_order(chart, value, category).concat())
}

/// The category axis's own major and minor tick marks on its `line` along the bottom or top
/// of a plot at `(x, y, w, h)`, or up its left or right side when `vertical`.
///
/// Measured in PowerPoint 16.113.2's PDF export on three- and six-category column, bar and
/// line charts: the major marks stood on the axis's ticks, every `c:tickMarkSkip`th of them
/// from the first; the minor marks stood halfway between two ticks and
/// once more at the axis's far end in category order. `out` marks point
/// away from the plot; `in` marks into it. An axis stating neither mark drew both across its
/// line.
pub(crate) fn category_tick_marks(
    chart: &Chart<'_, '_>,
    (x, y, w, h): (f64, f64, f64, f64),
    count: usize,
    vertical: bool,
    line: CategoryLine,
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
            let minor = ticks
                .windows(2)
                .map(|w| f64::midpoint(w[0], w[1]))
                .chain(iter::once(span))
                .filter(inside)
                .collect();
            let major = marked_ticks(axis, ticks).into_iter().filter(inside);
            (major.collect(), minor)
        }
    };
    let major_mark = axis.map_or(UNSTATED_TICK_MARK, |a| {
        a.major_tick_mark.unwrap_or(UNSTATED_TICK_MARK)
    });
    let minor_mark = axis.map_or(UNSTATED_TICK_MARK, |a| {
        a.minor_tick_mark.unwrap_or(UNSTATED_TICK_MARK)
    });
    let stated = chart.env.outline(axis.and_then(|a| a.line))?;
    let mark_line = axis_line(chart, stated.as_ref());
    let text = axis_text(chart, axis)?;
    for (positions, (in_len, out_len)) in [
        (&minor, text.minor_marks(minor_mark)),
        (&major, text.major_marks(major_mark)),
    ] {
        if in_len == 0.0 && out_len == 0.0 {
            continue;
        }
        let (from, to) = (line.at - line.away * in_len, line.at + line.away * out_len);
        let mut marks = Vec::new();
        for &at in positions {
            let at = CategoryGrid::on_page(chart, (x, y, w, h), vertical, at);
            marks.push(if vertical {
                let at = snap::along_y(at, y, y + h);
                segment(from.min(to), at, from.max(to), at)?
            } else {
                let at = snap::along_x(at, x, x + w);
                segment(at, from.min(to), at, from.max(to))?
            });
        }
        out.extend(chart.env.stroked_at_once(marks, mark_line.as_ref())?);
    }
    Ok(out)
}
