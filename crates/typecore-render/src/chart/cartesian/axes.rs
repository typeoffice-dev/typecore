//! A cartesian plot's axis lines and labels, and where its axes stand.

use slideglance_draw::Item;
use typecore_model::chart::{
    BarDirection, ChartAxis, ChartData, ChartType, TickLabelPosition, TickMark,
};
use typecore_text::drawn::label::Anchor;

use super::grid::{CategorySlots, PlotScale, axis_format, plot_scale};
use super::points::points_between_categories;
use super::{category_count, forecast_categories};
use crate::chart::common::axis::{
    AxisText, axis_line, axis_text, major_gridline, value_axis_labels, value_axis_options,
    value_axis_parts,
};
use crate::chart::common::values::value_text;
use crate::chart::common::{UNSTATED_TICK_MARK, tick_lengths, unit_divisor};
use crate::chart::context::Chart;
use crate::chart::layout::sides::axis_sides;
use crate::chart::levels::{draws_level_rows, flattened, levels};
use crate::chart::paint::segment;
use crate::chart::scale::{
    AxisScale, axis_is_deleted, baseline_ratio, draws_nth, tick_label_position,
};
use crate::chart::snap;
use crate::error::RenderError;

/// The outer levels of a multi-level category axis under the plot: the dividers and the
/// rows of labels, or the group labels under the first label row of a flattened axis.
pub(crate) fn level_labels(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    count: usize,
    reversed: bool,
) -> Result<Vec<Item>, RenderError> {
    let Some(axis) = chart
        .category_axis
        .as_ref()
        .filter(|a| category_labels_drawn(Some(*a)))
    else {
        return Ok(Vec::new());
    };
    if chart.category_levels.is_empty() || axis_sides(chart).horizontal_top {
        return Ok(Vec::new());
    }
    let slots = CategorySlots::of(chart, plot.2, count);
    if draws_level_rows(chart) {
        levels(chart, axis, plot, count, slots, reversed)
    } else {
        flattened(chart, axis, plot, count, slots, reversed)
    }
}

/// Whether a category axis draws its labels at all.
pub(crate) fn category_labels_drawn(axis: Option<&ChartAxis<'_>>) -> bool {
    !axis_is_deleted(axis)
        && axis.and_then(|a| a.tick_label_position) != Some(TickLabelPosition::None)
}

/// The plot's own two axis lines crossing at `cross`, px, the horizontal line at `cross.1`
/// and the vertical one at `cross.0`, leaving out either one whose axis the source
/// deleted.
pub(crate) fn axis_lines_at(
    chart: &Chart<'_, '_>,
    (x, y, w, h): (f64, f64, f64, f64),
    cross: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let mut out = Vec::new();
    if !axis_is_deleted(chart.category_axis.as_ref()) {
        let stated = chart
            .env
            .outline(chart.category_axis.as_ref().and_then(|a| a.line))?;
        let line = axis_line(chart, stated.as_ref());
        out.extend(chart.env.path_item(
            segment(x, cross.1, x + w, cross.1)?,
            None,
            line.as_ref(),
        )?);
    }
    if !axis_is_deleted(chart.value_axis.as_ref()) {
        let stated = chart
            .env
            .outline(chart.value_axis.as_ref().and_then(|a| a.line))?;
        let line = axis_line(chart, stated.as_ref());
        out.extend(chart.env.path_item(
            segment(cross.0, y, cross.0, y + h)?,
            None,
            line.as_ref(),
        )?);
    }
    Ok(out)
}

/// The axis lines of a bar, column, line or area chart, each on the side [`axis_sides`]
/// puts it. `inside` is how far along the value axis the category axis stands when it
/// crosses away from the plot's edge ([`category_axis_inside`]).
pub(crate) fn sided_axis_lines(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    inside: Option<f64>,
) -> Result<Vec<Item>, RenderError> {
    let (x, y, w, h) = plot;
    let sides = axis_sides(chart);
    let horizontal_bars = matches!(chart.bar_direction, Some(BarDirection::Bar));
    let line_x = match inside {
        Some(ratio) if horizontal_bars => x + ratio * w,
        _ => match value_axis_inside(chart) {
            Some(ratio) if !horizontal_bars => x + ratio * w,
            _ if sides.vertical_right => x + w,
            _ => x,
        },
    };
    let line_y = match inside {
        Some(ratio) if !horizontal_bars => y + h - ratio * h,
        _ if sides.horizontal_top => y,
        _ => y + h,
    };
    axis_lines_at(chart, plot, (line_x, line_y))
}

/// The value axis labels and gridlines of a column, line or area chart, on the plot's right
/// when [`axis_sides`] stands the axis there.
pub(crate) fn sided_value_labels(
    chart: &Chart<'_, '_>,
    scale: &AxisScale,
    plot: (f64, f64, f64, f64),
) -> Result<Vec<Item>, RenderError> {
    Ok(sided_value_parts(chart, scale, plot)?.0)
}

/// The value axis tick marks of a column, line or area chart, which draw with its axis
/// lines ([`value_axis_parts`]).
pub(crate) fn sided_value_marks(
    chart: &Chart<'_, '_>,
    scale: &AxisScale,
    plot: (f64, f64, f64, f64),
) -> Result<Vec<Item>, RenderError> {
    Ok(sided_value_parts(chart, scale, plot)?.1)
}

/// [`value_axis_parts`] of a column, line or area chart's value axis.
fn sided_value_parts(
    chart: &Chart<'_, '_>,
    scale: &AxisScale,
    (x, y, w, h): (f64, f64, f64, f64),
) -> Result<(Vec<Item>, Vec<Item>), RenderError> {
    let mut options = value_axis_options(chart, w);
    options.right = axis_sides(chart).vertical_right;
    options.line_x = value_axis_inside(chart).map(|ratio| x + ratio * w);
    value_axis_parts(scale, x, y, h, options)
}

/// Whether the category axis runs `maxMin`, its first category at the far end.
pub(crate) fn category_reversed(chart: &ChartData<'_>) -> bool {
    chart.category_axis.as_ref().and_then(|a| a.reverse_order) == Some(true)
}

/// The baseline of a label of the axis running across the plot: under the plot, or over it
/// when [`axis_sides`] stands the axis along the top, or under the line the axis stands at
/// when that is inside the plot (`line`). An axis inside the plot states where its labels
/// go: beside it (`nextTo`), under the plot (`low`) or over it (`high`).
pub(crate) fn across_label_y(
    chart: &ChartData<'_>,
    text: &AxisText,
    y: f64,
    h: f64,
    line: Option<f64>,
) -> f64 {
    if let Some(at) = line {
        return match tick_label_position(chart.category_axis.as_ref()) {
            Some(TickLabelPosition::Low) => text.below(y + h),
            Some(TickLabelPosition::High) => text.above(y),
            _ => text.below(at),
        };
    }
    if axis_sides(chart).horizontal_top {
        text.above(y)
    } else {
        text.below(y + h)
    }
}

/// How far along the value axis, from its low end (0 to 1), the category axis stands when
/// it crosses away from the plot's edge: at `autoZero` over values on both sides of zero, or
/// at a stated `crossesAt` above the low end. `None` for an axis on the low edge, for one at
/// a far edge [`axis_sides`] already stands it on, and for the charts whose axis rows are
/// drawn elsewhere (a data table, outer category levels, a combo chart).
///
/// Measured in PowerPoint 16.113 for Mac on `chart-look.pptx` slide 3 (a category axis
/// stating `crossesAt 10` over 0 to 30 stood a third of the way up) and on
/// `chart-series.pptx` slide 12 (a value axis running -5 to 30 stood the category axis at
/// zero the same way).
pub(crate) fn category_axis_inside(chart: &ChartData<'_>, scale: &AxisScale) -> Option<f64> {
    if chart.is_combo
        || chart.secondary_value_axis.is_some()
        || chart.data_table.is_some()
        || !chart.category_levels.is_empty()
        || axis_is_deleted(chart.category_axis.as_ref())
    {
        return None;
    }
    let sides = axis_sides(chart);
    let horizontal = matches!(chart.bar_direction, Some(BarDirection::Bar));
    if (horizontal && sides.vertical_right) || (!horizontal && sides.horizontal_top) {
        return None;
    }
    let ratio = baseline_ratio(scale, chart.category_axis.as_ref());
    (ratio > 0.0005).then_some(ratio)
}

/// How far along the category axis, from its start (0 to 1), the value axis of a column,
/// line or area chart stands when it states `crossesAt` a category inside the plot: the
/// start of that category's slot under `between`, its tick under `midCat`. `None` for an
/// axis on the plot's edge and for the charts whose axes are drawn elsewhere
/// (`chart-cross.pptx` slides 15 to 21, `chart-look.pptx` slide 2).
pub(crate) fn value_axis_inside(chart: &ChartData<'_>) -> Option<f64> {
    if chart.is_combo
        || chart.secondary_value_axis.is_some()
        || chart.data_table.is_some()
        || !chart.category_levels.is_empty()
        || !matches!(
            chart.chart_type,
            ChartType::Bar | ChartType::Line | ChartType::Area
        )
        || matches!(chart.bar_direction, Some(BarDirection::Bar))
        || axis_is_deleted(chart.value_axis.as_ref())
    {
        return None;
    }
    let at = chart.value_axis.as_ref()?.crosses_at?;
    let count = category_count(chart) + forecast_categories(chart);
    if !at.is_finite() || count == 0 {
        return None;
    }
    let slots = if points_between_categories(chart) {
        count as f64
    } else {
        count.saturating_sub(1).max(1) as f64
    };
    // A category beyond the last puts the axis on the plot's far edge, its labels inside
    // the plot beside it.
    let ratio = ((at - 1.0) / slots).clamp(0.0, 1.0);
    let ratio = if category_reversed(chart) {
        1.0 - ratio
    } else {
        ratio
    };
    (ratio > 0.0005).then_some(ratio)
}

/// Whether the category axis of `chart` stands inside a plot `w` by `h` px
/// ([`category_axis_inside`]), for the layout that reserves the room of the axis's labels
/// before the plot is drawn.
pub(crate) fn category_axis_inside_in(
    chart: &Chart<'_, '_>,
    w: f64,
    h: f64,
) -> Result<bool, RenderError> {
    let cat_count = category_count(chart) + forecast_categories(chart);
    let horizontal = matches!(chart.bar_direction, Some(BarDirection::Bar));
    // The chart kinds whose category axis draws through `sided_axis_lines`.
    if !matches!(
        chart.chart_type,
        ChartType::Bar | ChartType::Line | ChartType::Area
    ) || cat_count == 0
        || chart.series.is_empty()
    {
        return Ok(false);
    }
    let length = if horizontal { w } else { h };
    Ok(plot_scale(chart, cat_count, length, horizontal)?
        .and_then(|plot| category_axis_inside(chart, &plot.scale))
        .is_some())
}

/// `text`, the category labels' text, turned where its labels would otherwise run into one
/// another across `slot` px ([`AxisText::fitted`]); an axis stating a skip keeps its level
/// labels.
pub(crate) fn fitted_labels(chart: &Chart<'_, '_>, text: AxisText, slot: f64) -> AxisText {
    if chart
        .category_axis
        .as_ref()
        .is_some_and(|a| a.tick_label_skip.is_some())
    {
        return text;
    }
    text.fitted(chart, chart.categories.iter().map(String::as_str), slot)
}

/// The x axis of a scatter or bubble chart, a value axis along the bottom, in two layers:
/// its gridlines across the plot and its labels, and its tick marks at `line_y`, where the y
/// axis crosses it. PowerPoint for Mac 16.113 labels it as it labels the y axis, by the
/// automatic range and unit over the plot's width: a scatter chart of x 1..4 ran 0 to 4.5
/// by 0.5.
fn x_value_axis(
    chart: &Chart<'_, '_>,
    scale: &AxisScale,
    (x, y, w, h): (f64, f64, f64, f64),
    line_y: f64,
) -> Result<(Vec<Item>, Vec<Item>), RenderError> {
    let axis = chart.category_axis.as_ref();
    let mut out = Vec::new();
    let mut marks = Vec::new();
    if scale.is_degenerate() {
        return Ok((out, marks));
    }
    let deleted = axis_is_deleted(axis);
    let mark = axis.map_or(TickMark::Out, |a| {
        a.major_tick_mark.unwrap_or(UNSTATED_TICK_MARK)
    });
    let stated = chart.env.outline(axis.and_then(|a| a.line))?;
    let mark_line = axis_line(chart, stated.as_ref());
    let grid_line = major_gridline(chart, axis)?;
    let gridlines = axis.is_some_and(|a| a.major_gridlines);
    let label = axis_text(chart, axis)?;
    let format = axis_format(axis);
    let skip = axis.and_then(|a| a.tick_label_skip);
    let labels = category_labels_drawn(axis);
    for (index, &tick) in scale.ticks.iter().enumerate() {
        let ratio = scale.ratio(tick);
        if !(-0.001..=1.001).contains(&ratio) {
            continue;
        }
        let tick_x = x + ratio * w;
        let line_x = snap::along_x(tick_x, x, x + w);
        if gridlines {
            out.extend(chart.env.path_item(
                segment(line_x, y, line_x, y + h)?,
                None,
                grid_line.as_ref(),
            )?);
        }
        if !deleted && !matches!(mark, TickMark::None) {
            let (in_len, out_len) = tick_lengths(mark);
            marks.extend(chart.env.path_item(
                segment(line_x, line_y - in_len, line_x, line_y + out_len)?,
                None,
                mark_line.as_ref(),
            )?);
        }
        if labels && draws_nth(index, skip) {
            out.extend(chart.label(
                &label.look,
                &value_text(tick, format),
                (tick_x, label.below(line_y)),
                Anchor::Middle,
                None,
            )?);
        }
    }
    Ok((out, marks))
}

/// The two value axes of a scatter or bubble chart, crossing where [`value_axes_cross`]
/// puts them: the axis lines, then each axis's gridlines, labels and tick marks.
pub(crate) fn value_axes(
    chart: &Chart<'_, '_>,
    x_scale: &AxisScale,
    y_scale: &AxisScale,
    plot: (f64, f64, f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let (x, y, w, h) = plot;
    let cross = value_axes_cross(chart, x_scale, y_scale, plot);
    let mut out = axis_lines_at(chart, plot, cross)?;
    let mut options = value_axis_options(chart, w);
    options.line_x = Some(cross.0);
    out.extend(value_axis_labels(y_scale, x, y, h, options)?);
    let (furniture, marks) = x_value_axis(chart, x_scale, plot, cross.1)?;
    out.extend(furniture);
    out.extend(marks);
    Ok(out)
}

/// [`value_axes`] in the two layers a scatter chart draws apart: the gridlines and the
/// labels, and the axis lines and the tick marks.
pub(crate) fn value_axes_parts(
    chart: &Chart<'_, '_>,
    x_scale: &AxisScale,
    y_scale: &AxisScale,
    plot: (f64, f64, f64, f64),
) -> Result<(Vec<Item>, Vec<Item>), RenderError> {
    let (x, y, w, h) = plot;
    let cross = value_axes_cross(chart, x_scale, y_scale, plot);
    let mut marks = axis_lines_at(chart, plot, cross)?;
    let mut options = value_axis_options(chart, w);
    options.line_x = Some(cross.0);
    let (mut furniture, y_marks) = value_axis_parts(y_scale, x, y, h, options)?;
    marks.extend(y_marks);
    let (x_furniture, x_marks) = x_value_axis(chart, x_scale, plot, cross.1)?;
    furniture.extend(x_furniture);
    marks.extend(x_marks);
    Ok((furniture, marks))
}

/// Where the axes of a scatter or bubble chart cross, px: the y axis at the x value its own
/// crossing names, the x axis at the y value its own crossing names, each clamped into the
/// plot (`chart-look.pptx` slides 5 and 6). With data on both sides of zero PowerPoint for
/// Mac 16.113 stood both axes at zero.
pub(crate) fn value_axes_cross(
    chart: &ChartData<'_>,
    x_scale: &AxisScale,
    y_scale: &AxisScale,
    (x, y, w, h): (f64, f64, f64, f64),
) -> (f64, f64) {
    (
        x + baseline_ratio(x_scale, chart.value_axis.as_ref()) * w,
        y + h - baseline_ratio(y_scale, chart.category_axis.as_ref()) * h,
    )
}

/// Which of a scatter chart's two axes stand inside the plot rather than on its low edge,
/// `(y axis, x axis)`, over a plot `w` by `h` px.
///
/// An axis that states `crossesAt` stands at that value of the axis it crosses, clamped into
/// it, and its labels keep to that axis's low side: inside the plot when the value is above
/// the axis's low end, where no band of the frame is theirs (`chart-look.pptx` slides 5
/// and 6).
pub(crate) fn scatter_axes_inside(
    chart: &Chart<'_, '_>,
    w: f64,
    h: f64,
) -> Result<(bool, bool), RenderError> {
    let (x_scale, y_scale) = super::scatter::scatter_scales(chart, w, h)?;
    let inside = |axis: Option<&ChartAxis<'_>>, crossed: &AxisScale| {
        axis.is_some_and(|a| a.crosses_at.is_some()) && baseline_ratio(crossed, axis) > 0.0
    };
    Ok((
        inside(chart.value_axis.as_ref(), &x_scale),
        inside(chart.category_axis.as_ref(), &y_scale),
    ))
}

/// A horizontal bar chart's value axis along the bottom: its gridlines up the plot at its
/// ticks and its labels under them. The gridline at zero lies under the category axis's
/// line and is drawn where that axis is deleted.
pub(super) fn bottom_value_axis(
    chart: &Chart<'_, '_>,
    plot: &PlotScale,
    (x, y, w, h): (f64, f64, f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let scale = &plot.scale;
    let mut out = Vec::new();
    if chart.value_axis.as_ref().is_some_and(|a| a.major_gridlines) {
        let line = major_gridline(chart, chart.value_axis.as_ref())?;
        let zero_drawn = axis_is_deleted(chart.category_axis.as_ref());
        let axis_value = plot.baseline;
        for &tick in &scale.ticks {
            let ratio = scale.ratio(tick);
            let under_axis = (tick - axis_value).abs() <= 1e-9 * axis_value.abs().max(1.0);
            if !(-0.001..=1.001).contains(&ratio) || (under_axis && !zero_drawn) {
                continue;
            }
            let at = snap::along_x(x + ratio * w, x, x + w);
            out.extend(
                chart
                    .env
                    .path_item(segment(at, y, at, y + h)?, None, line.as_ref())?,
            );
        }
    }
    let format = axis_format(chart.value_axis.as_ref());
    let skip = chart.value_axis.as_ref().and_then(|a| a.tick_label_skip);
    // `c:dispUnits` divides the labels along the bottom as it divides those up the side.
    let divisor = unit_divisor(chart.value_axis.as_ref());
    if category_labels_drawn(chart.value_axis.as_ref()) {
        let label = axis_text(chart, chart.value_axis.as_ref())?;
        for (index, &tick) in scale.ticks.iter().enumerate() {
            let ratio = scale.ratio(tick);
            if !(-0.001..=1.001).contains(&ratio) || !draws_nth(index, skip) {
                continue;
            }
            let text = value_text(tick / divisor, format);
            out.extend(chart.label(
                &label.look,
                &text,
                (x + ratio * w, across_label_y(chart, &label, y, h, None)),
                Anchor::Middle,
                None,
            )?);
        }
    }
    Ok(out)
}
