//! The axis lines of a plot and the tick marks on them, in the order they stand over one another.
//!
//! PowerPoint 16.114 for Mac draws the line of the value axis, its tick marks, the line of the category
//! axis and its tick marks, each in the look of its own axis; of two value axes the one up the plot comes
//! first (`testing/powerpoint-probes/chart-drawing`, `layers` and `scatters`).

use std::iter;

use typecore_draw::Item;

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

/// The tick marks of a chart's two axes.
#[derive(Default)]
pub(crate) struct AxisMarks {
    pub value: Vec<Item>,
    pub category: Vec<Item>,
}

/// Both axis lines over a plot at `(x, y, w, h)` crossing at `cross`, px, each under its own tick marks and
/// left out where the source deleted the axis.
pub(crate) fn axis_lines(
    chart: &Chart<'_, '_>,
    (x, y, w, h): (f64, f64, f64, f64),
    cross: (f64, f64),
    marks: AxisMarks,
) -> Result<Vec<Item>, RenderError> {
    let across = [(x, cross.1), (x + w, cross.1)];
    let up = [(cross.0, y), (cross.0, y + h)];
    let (value, category) = if horizontal_bars(chart) {
        (across, up)
    } else {
        (up, across)
    };
    let mut out = Vec::new();
    for (axis, [from, to], marks) in [
        (chart.value_axis.as_ref(), value, marks.value),
        (chart.category_axis.as_ref(), category, marks.category),
    ] {
        if !axis_is_deleted(axis) {
            let stated = chart.env.outline(axis.and_then(|a| a.line))?;
            let line = axis_line(chart, stated.as_ref());
            let path = segment(from.0, from.1, to.0, to.1)?;
            out.extend(chart.env.path_item(path, None, line.as_ref())?);
        }
        out.extend(marks);
    }
    Ok(out)
}

/// Where the line of the value axis of a bar, column, line or area chart stands over a plot at
/// `(x, y, w, h)`: its x, or its y over horizontal bars.
pub(crate) fn value_line(chart: &Chart<'_, '_>, (x, y, w, h): (f64, f64, f64, f64)) -> f64 {
    let sides = axis_sides(chart);
    if horizontal_bars(chart) {
        return if sides.horizontal_top { y } else { y + h };
    }
    match value_axis_inside(chart) {
        Some(ratio) => x + ratio * w,
        None if sides.vertical_right => x + w,
        None => x,
    }
}

/// The axis lines and the tick marks of a bar, column, line or area chart of `cat_count` categories, each
/// axis on the side [`axis_sides`] puts it or inside the plot where it crosses the other away from its end.
pub(crate) fn sided_axis_lines(
    chart: &Chart<'_, '_>,
    plot: &PlotScale,
    rect: (f64, f64, f64, f64),
    cat_count: usize,
) -> Result<Vec<Item>, RenderError> {
    let (x, y, w, h) = rect;
    let sides = axis_sides(chart);
    let bars = horizontal_bars(chart);
    let inside = category_axis_inside(chart, &plot.scale);
    let value = value_line(chart, rect);
    let cross = match inside {
        Some(ratio) if bars => (x + ratio * w, value),
        None if bars && sides.vertical_right => (x + w, value),
        None if bars => (x, value),
        Some(ratio) => (value, y + h - ratio * h),
        None if sides.horizontal_top => (value, y),
        None => (value, y + h),
    };
    let marks = AxisMarks {
        value: value_axis_marks(&plot.scale, (x, y, h), sided_value_axis(chart, rect))?,
        // Neither an axis over rows of names nor one over a data table draws tick marks (PowerPoint
        // 16.114, `testing/powerpoint-probes/chart-drawing`, `layers`, a table under columns on both
        // sides of zero): the rows have dividers in their place.
        category: if draws_level_rows(chart) {
            let rows = LevelRows::of(chart, rect, cat_count);
            rows.map_or_else(|| Ok(Vec::new()), |rows| rows.dividers())?
        } else if chart.data_table.is_some() {
            Vec::new()
        } else {
            let away = match (bars, sides) {
                (true, sides) if sides.vertical_right => 1.0,
                (false, sides) if !sides.horizontal_top => 1.0,
                _ => -1.0,
            };
            let line = inside.map(|ratio| (ratio, away));
            category_tick_marks_at(chart, rect, cat_count, bars, line)?
        },
    };
    axis_lines(chart, rect, cross, marks)
}

/// The category axis's own major and minor tick marks, on its line along the bottom or top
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
    plot: (f64, f64, f64, f64),
    count: usize,
    vertical: bool,
) -> Result<Vec<Item>, RenderError> {
    category_tick_marks_at(chart, plot, count, vertical, None)
}

/// [`category_tick_marks`] for an axis that stands `line` of the way along the value axis inside the plot:
/// the share of the way, and which way down or right its outside marks point, 1 or -1. They point as those
/// of an axis on its side of the plot do: up over a value axis turned round (PowerPoint 16.114,
/// `testing/powerpoint-probes/chart-drawing`, `layers`).
pub(crate) fn category_tick_marks_at(
    chart: &Chart<'_, '_>,
    (x, y, w, h): (f64, f64, f64, f64),
    count: usize,
    vertical: bool,
    line: Option<(f64, f64)>,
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
    let sides = axis_sides(chart);
    // Where the axis line stands across the axis, and which way is away from the plot.
    let (line, away) = match (vertical, line, sides.vertical_right, sides.horizontal_top) {
        (true, Some((ratio, away)), _, _) => (x + ratio * w, away),
        (false, Some((ratio, away)), _, _) => (y + h - ratio * h, away),
        (true, None, true, _) => (x + w, 1.0),
        (true, None, false, _) => (x, -1.0),
        (false, None, _, true) => (y, -1.0),
        (false, None, _, false) => (y + h, 1.0),
    };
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
        let (from, to) = (line - away * in_len, line + away * out_len);
        for &at in positions {
            let at = CategoryGrid::on_page(chart, (x, y, w, h), vertical, at);
            let (x1, y1, x2, y2) = if vertical {
                let at = snap::along_y(at, y, y + h);
                (from, at, to, at)
            } else {
                let at = snap::along_x(at, x, x + w);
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
