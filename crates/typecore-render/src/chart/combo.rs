//! Combination charts: several chart types in one plot area.
//!
//! A combination chart is drawn as its sub-charts are drawn alone. Each
//! sub-chart (`<c:barChart>`, `<c:lineChart>`, `<c:areaChart>`, ...) is a
//! chart of its own, made of the series it holds and the properties its
//! element states ([`ChartSubChart`]), and the plot draws it with the
//! renderer of its type. What the sub-charts share is drawn once: the
//! category slots, each pair of axes with its scale, and the order the
//! sub-charts are layered in.
//!
//! - **One scale per value axis.** The primary value axis spans every
//!   series on it, the stacked ones by their stacks, and the secondary one
//!   spans the series on the second pair. Each sub-chart is handed the
//!   axis pinned to that scale, so a stacked column and a line on the same
//!   axis share their ticks.
//! - **Layering.** An area lies under a column or bar, which lies under a
//!   line, which lies under a scatter, whichever pair of axes each stands
//!   on (`chart-combo.pptx` slides 38 and 39: a line on the first axes
//!   over a column on the second, a column on the first over an area on
//!   the second); two of one type draw the first pair's first. Series
//!   stand over every gridline. The axis lines and tick marks stand over
//!   the areas and the columns and under the lines, the second pair's
//!   value axis line, then its category axis line, under the first pair's,
//!   and the data labels over everything ([`Parts`]): PowerPoint 16.114
//!   for Mac drew a column or an area chart with a line, on one pair of
//!   axes and with the line on a second, and an area under a column, in
//!   that order (`testing/powerpoint-probes/chart-plot-area`, `combo-order`
//!   and `second-cat`). A scatter or stock chart that is the first pair's
//!   only chart draws its axis lines there too, over the second pair's
//!   columns or area and under its own series (`scatter-stock`).
//! - **Axes.** The primary pair's axes come from the first sub-chart on
//!   it. The secondary value axis stands on the right, and the secondary
//!   category axis, when it is drawn, under the primary one's labels.
//!
//! Measured in PowerPoint 16.113 for Mac on
//! `SlideGlance/slideglance:testing/corpus/decks/probes/chart-combo.pptx`.

use slideglance_draw::Item;
use typecore_model::chart::{
    AxisGroup, BarDirection, ChartAxis, ChartData, ChartSeries, ChartSubChart, ChartType,
    CrossBetween, TickLabelPosition, TickMark,
};
use typecore_text::drawn::label::Anchor;

use crate::chart::cartesian::area::area_parts;
use crate::chart::cartesian::bar::bar_parts;
use crate::chart::cartesian::grid::{CategorySlots, category_tick_marks, plot_extent, value_scale};
use crate::chart::cartesian::line::line_parts;
use crate::chart::cartesian::points::points_between_categories;
use crate::chart::cartesian::scatter::scatter_parts;
use crate::chart::cartesian::{Parts, category_count, forecast_categories, value_extent};
use crate::chart::common::axis::{
    ValueAxisLabelOptions, axis_label_options, axis_line, axis_text, value_axis_parts,
};
use crate::chart::common::values::Stacking;
use crate::chart::context::Chart;
use crate::chart::layout::SecondAxisPlace;
use crate::chart::paint::segment;
use crate::chart::scale::{AxisScale, axis_is_deleted, baseline_ratio, draws_nth};
use crate::chart::specialty::stock_parts;
use crate::error::RenderError;

/// One sub-chart of a combination chart: the series it holds, by their place in the chart,
/// and the properties its element states.
struct Group {
    chart_type: ChartType,
    axis: AxisGroup,
    series: Vec<usize>,
    style: ChartSubChart,
}

/// Where a type's sub-chart lies among the others: lower first.
const fn layer(chart_type: ChartType) -> u8 {
    match chart_type {
        ChartType::Area => 0,
        ChartType::Bar => 1,
        ChartType::Line => 2,
        ChartType::Stock => 3,
        ChartType::Scatter => 4,
        _ => 5,
    }
}

/// The properties of the sub-chart of `chart_type` on `axis`: the ones the model keeps for
/// it, else the chart-level ones for the sub-chart of the chart's own type on the primary
/// pair and the defaults for another.
fn style_of(chart: &ChartData<'_>, chart_type: ChartType, axis: AxisGroup) -> ChartSubChart {
    let stated = chart
        .sub_charts
        .iter()
        .find(|c| c.chart_type == chart_type && c.axis_group == axis);
    match stated {
        Some(own) => *own,
        None if chart_type == chart.chart_type && axis == AxisGroup::Primary => ChartSubChart {
            chart_type,
            axis_group: axis,
            grouping: chart.grouping,
            bar_direction: chart.bar_direction,
            gap_width: chart.gap_width,
            overlap: chart.overlap,
        },
        None => ChartSubChart {
            chart_type,
            axis_group: axis,
            grouping: None,
            bar_direction: None,
            gap_width: None,
            overlap: None,
        },
    }
}

/// The sub-charts of `chart` in the order they are drawn.
///
/// A series belongs to the sub-chart of its type on its pair of axes. The properties of a
/// sub-chart are those [`ChartData::sub_charts`] keeps for it; a chart that keeps none (one
/// built in code) gives the chart-level ones to the sub-chart of its own type on the
/// primary pair and leaves the others to their defaults.
fn groups_of(chart: &ChartData<'_>) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for (index, s) in chart.series.iter().enumerate() {
        let chart_type = s.sub_chart_type.unwrap_or(chart.chart_type);
        let axis = s.axis_group.unwrap_or_default();
        if let Some(group) = groups
            .iter_mut()
            .find(|g| g.chart_type == chart_type && g.axis == axis)
        {
            group.series.push(index);
        } else {
            groups.push(Group {
                chart_type,
                axis,
                series: vec![index],
                style: style_of(chart, chart_type, axis),
            });
        }
    }
    groups.sort_by_key(|g| (layer(g.chart_type), g.axis == AxisGroup::Secondary));
    groups
}

/// The chart one sub-chart is drawn as: `shell` (the combination chart without its series)
/// holding the sub-chart's own series and properties.
fn sub_chart<'e>(
    shell: &ChartData<'e>,
    chart: &ChartData<'e>,
    group: &Group,
    between: CrossBetween,
) -> ChartData<'e> {
    let mut sub = shell.clone();
    sub.series = group
        .series
        .iter()
        .filter_map(|i| chart.series.get(*i))
        .cloned()
        .collect::<Vec<ChartSeries<'e>>>();
    sub.chart_type = group.chart_type;
    sub.is_combo = false;
    sub.sub_charts = Vec::new();
    sub.grouping = group.style.grouping;
    sub.bar_direction = group.style.bar_direction;
    sub.gap_width = group.style.gap_width;
    sub.overlap = group.style.overlap;
    // The varied colours of a one-series chart are a property of the chart's own element,
    // which a combination states once per sub-chart.
    sub.vary_colors = Some(false);
    sub.data_table = None;
    sub.legend = None;
    sub.title = None;
    let secondary = group.axis == AxisGroup::Secondary;
    let stated = if secondary {
        chart.secondary_value_axis.as_ref()
    } else {
        chart.value_axis.as_ref()
    };
    // A chart with no axis element draws the axis it implies.
    let mut value_axis = stated.cloned().unwrap_or_else(|| ChartAxis {
        delete: Some(false),
        ..ChartAxis::default()
    });
    // Every sub-chart lays its categories out as the chart's value axis says: the points
    // between the ticks or on them.
    value_axis.cross_between = Some(between);
    sub.value_axis = Some(value_axis);
    if secondary && let Some(axis) = chart.secondary_category_axis.as_ref() {
        sub.category_axis = Some(axis.clone());
    }
    sub.secondary_value_axis = None;
    sub.secondary_category_axis = None;
    sub
}

/// Draw a combination chart in the plot `rect` of a frame `frame` px.
#[allow(clippy::too_many_lines)]
pub(crate) fn combo_chart(
    chart: &Chart<'_, '_>,
    rect: (f64, f64, f64, f64),
    frame: (f64, f64),
    second_axis: SecondAxisPlace,
) -> Result<Vec<Item>, RenderError> {
    let (_, _, w, h) = rect;
    if chart.series.is_empty() {
        return Ok(Vec::new());
    }
    let groups = groups_of(chart);
    let mut cat_count = category_count(chart) + forecast_categories(chart);
    if cat_count == 0 {
        return Ok(Vec::new());
    }
    let between = if points_between_categories(chart) {
        CrossBetween::Between
    } else {
        CrossBetween::MidCat
    };
    // A scatter on the second pair whose own X axis is not drawn stands on the first pair's
    // category axis, which then holds a slot for each whole number up to the largest X the
    // scatter states, and a point's X is the centre of its slot (`chart-combo.pptx` slide 8:
    // four columns in slots 1 to 4 and four markers at 10, 35, 60 and 85, in 85 slots, the
    // last marker half a slot inside the plot's edge).
    let shared_span = shared_category_span(chart, &groups, cat_count);
    if let Some(span) = shared_span {
        cat_count = span;
    }
    // The chart without its series, which each sub-chart then holds its own of.
    let mut shell = chart.data.clone();
    shell.series = Vec::new();
    if let Some(span) = shared_span {
        shell.categories.resize(span, String::new());
    }
    shell.sub_charts = Vec::new();
    shell.drop_lines = None;
    shell.hi_low_lines = None;
    shell.up_down_bars = None;
    shell.series_lines = None;
    let mut subs: Vec<ChartData<'_>> = groups
        .iter()
        .map(|g| sub_chart(&shell, chart, g, between))
        .collect();

    // The lines a chart draws between its points belong to the one sub-chart that can hold
    // them.
    let owner = |types: &[ChartType]| {
        types
            .iter()
            .find_map(|ty| groups.iter().position(|g| g.chart_type == *ty))
    };
    if let Some(at) = owner(&[ChartType::Stock, ChartType::Line]) {
        subs[at].hi_low_lines.clone_from(&chart.hi_low_lines);
        subs[at].up_down_bars.clone_from(&chart.up_down_bars);
    }
    if let Some(at) = owner(&[ChartType::Line, ChartType::Stock, ChartType::Area]) {
        subs[at].drop_lines.clone_from(&chart.drop_lines);
    }
    if let Some(at) = owner(&[ChartType::Bar]) {
        subs[at].series_lines.clone_from(&chart.series_lines);
    }

    // One scale for each pair's value axis, over every series on it.
    let horizontal = groups.iter().any(|g| {
        g.chart_type == ChartType::Bar && g.style.bar_direction == Some(BarDirection::Bar)
    });
    let length = if horizontal { w } else { h };
    let mut scales: [Option<AxisScale>; 2] = [None, None];
    for (slot, pair) in [AxisGroup::Primary, AxisGroup::Secondary]
        .into_iter()
        .enumerate()
    {
        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        let mut mode = Stacking::None;
        for (group, sub) in groups.iter().zip(&subs).filter(|(g, _)| g.axis == pair) {
            let extent = match group.chart_type {
                ChartType::Bar | ChartType::Line | ChartType::Area => {
                    plot_extent(sub, cat_count).map(|e| (e.low, e.high, e.mode))
                }
                _ => {
                    let (lo, hi) = value_extent(&sub.series);
                    Some((lo, hi, Stacking::None))
                }
            };
            if let Some((lo, hi, group_mode)) = extent {
                low = low.min(lo);
                high = high.max(hi);
                if group_mode == Stacking::Percent {
                    mode = Stacking::Percent;
                }
            }
        }
        if low > high || (low == 0.0 && high == 0.0) {
            continue;
        }
        let axis = if pair == AxisGroup::Secondary {
            chart.secondary_value_axis.as_ref()
        } else {
            chart.value_axis.as_ref()
        };
        let scale = value_scale(chart, axis, (low, high), mode, length, horizontal)?;
        if !scale.is_degenerate() {
            scales[slot] = Some(scale);
        }
    }
    // The scatter that shares the category axis reads its X over the same slots: slot 1 is
    // centred on X = 1, so the edges are half a slot out.
    if let Some(span) = shared_span {
        for (group, sub) in groups.iter().zip(subs.iter_mut()) {
            if group.chart_type == ChartType::Scatter {
                let mut axis = sub.category_axis.clone().unwrap_or_default();
                axis.min = Some(0.5);
                axis.max = Some(span as f64 + 0.5);
                sub.category_axis = Some(axis);
            }
        }
    }
    // Every sub-chart is drawn over its pair's scale, which its value axis is pinned to.
    for (group, sub) in groups.iter().zip(subs.iter_mut()) {
        let slot = usize::from(group.axis == AxisGroup::Secondary);
        if let (Some(scale), Some(axis)) = (&scales[slot], sub.value_axis.as_mut()) {
            pin(axis, scale);
        }
    }

    let mut out = Vec::new();
    // The primary pair's axes come from the first sub-chart on it.
    let furniture = groups
        .iter()
        .position(|g| g.axis == AxisGroup::Primary)
        .unwrap_or(0);
    // The first pair's axes stand where its category axis crosses the value axis its
    // `c:crossAx` names; its series keep their own pair's crossing.
    let moved = crossed_on_secondary(chart, &scales).and_then(|at| {
        let mut moved = subs.get(furniture)?.clone();
        let axis = moved.category_axis.as_mut()?;
        axis.crosses = None;
        axis.crosses_at = Some(at);
        Some(moved)
    });
    let axes_sub = moved.as_ref().or(subs.get(furniture));
    if let Some(sub) = axes_sub {
        out.extend(draw(chart, sub, rect, frame, Parts::FURNITURE)?);
    }
    let secondary = match &scales[1] {
        Some(scale) => secondary_value_axis(chart, scale, rect, second_axis)?,
        None => SecondaryAxis::default(),
    };
    out.extend(secondary.furniture);
    let second_category = match chart
        .secondary_category_axis
        .as_ref()
        .filter(|a| !axis_is_deleted(Some(a)))
        .zip(groups.iter().position(|g| g.axis == AxisGroup::Secondary))
    {
        Some((axis, at)) => secondary_category_axis(chart, &subs[at], axis, rect, cat_count)?,
        None => SecondaryAxis::default(),
    };
    out.extend(second_category.furniture);
    // The sub-charts whose series lie under the axis lines: the areas and the columns.
    let under = groups
        .iter()
        .take_while(|g| layer(g.chart_type) <= layer(ChartType::Bar))
        .count();
    // A chart build names a series by its place in the whole chart, which each sub-chart's
    // points are keyed by.
    let drawn = |at: usize, parts: Parts| -> Result<Vec<Item>, RenderError> {
        chart.env.places.replace(groups[at].series.clone());
        let items = draw(chart, &subs[at], rect, frame, parts);
        chart.env.places.replace(Vec::new());
        items
    };
    for at in 0..under {
        out.extend(drawn(at, Parts::SERIES)?);
    }
    out.extend(secondary.marks);
    out.extend(second_category.marks);
    if let Some(sub) = axes_sub {
        out.extend(draw(chart, sub, rect, frame, Parts::MARKS)?);
    }
    for at in under..subs.len() {
        out.extend(drawn(at, Parts::SERIES)?);
    }
    for at in 0..subs.len() {
        out.extend(drawn(at, Parts::LABELS)?);
    }
    Ok(out)
}

/// Where on the first pair's value scale the first category axis stands when its
/// `c:crossAx` names the second pair's value axis: its crossing read on that axis's scale
/// and carried across at the same height. `None` when it crosses its own pair's.
///
/// PowerPoint 16.114 for Mac stood a category axis crossing at 10 at 10 on the 0 to 80
/// value axis its `c:crossAx` named, its labels with it, while the columns kept growing from
/// 10 on their own 0 to 40 axis (`testing/powerpoint-probes/unprobed-rows`, `charts`
/// slides 1, 2, 4 and 5, a date axis alike).
fn crossed_on_secondary(chart: &Chart<'_, '_>, scales: &[Option<AxisScale>; 2]) -> Option<f64> {
    let category = chart.category_axis.as_ref()?;
    let secondary = chart.secondary_value_axis.as_ref()?;
    if category.crossed.is_none() || category.crossed != secondary.id {
        return None;
    }
    let (own, other) = (scales[0].as_ref()?, scales[1].as_ref()?);
    if own.log_base.is_some() {
        return None;
    }
    let ratio = baseline_ratio(other, Some(category));
    Some(own.min + ratio * (own.max - own.min))
}

/// One of the second pair's axes in the two parts a combination chart layers apart: its
/// labels and gridlines, under the series, and its line and tick marks, over the areas and
/// the columns.
#[derive(Default)]
struct SecondaryAxis {
    furniture: Vec<Item>,
    marks: Vec<Item>,
}

/// The most slots a category axis shared with a scatter holds.
const MAX_SHARED_SLOTS: usize = 4096;

/// How many slots the first pair's category axis holds when a scatter on the second pair
/// stands on it, or `None` when none does: the scatter's own X axis is deleted, so its
/// points are read against the categories. The span is the largest of the category count
/// and the largest X the scatter states, rounded up to a whole slot.
fn shared_category_span(
    chart: &ChartData<'_>,
    groups: &[Group],
    categories: usize,
) -> Option<usize> {
    let scatter_second = groups
        .iter()
        .any(|g| g.chart_type == ChartType::Scatter && g.axis == AxisGroup::Secondary);
    let own_axis_drawn = chart
        .secondary_category_axis
        .as_ref()
        .is_none_or(|axis| !axis_is_deleted(Some(axis)));
    if !scatter_second || own_axis_drawn {
        return None;
    }
    let widest = groups
        .iter()
        .filter(|g| g.chart_type == ChartType::Scatter)
        .flat_map(|g| g.series.iter())
        .filter_map(|i| chart.series.get(*i))
        .filter_map(|s| s.x_values.as_ref())
        .flatten()
        .copied()
        .filter(|v| v.is_finite())
        .fold(0.0_f64, f64::max);
    // A whole number of slots, not negative, and capped below.
    let span = (widest.ceil().max(0.0) as usize).max(categories);
    (span > categories).then_some(span.min(MAX_SHARED_SLOTS))
}

/// Pin `axis` to the bounds and unit of `scale`, so the sub-chart that draws over it lays
/// out the scale the combination chart worked out.
fn pin(axis: &mut ChartAxis<'_>, scale: &AxisScale) {
    axis.min = Some(scale.min);
    axis.max = Some(scale.max);
    if axis.log_base.is_none()
        && axis.major_unit.is_none()
        && let [first, second, ..] = scale.ticks.as_slice()
    {
        axis.major_unit = Some(second - first);
    }
}

/// Draw the part of one sub-chart `parts` names with the renderer of its type. A type with
/// no axes to share a plot with (a pie, a doughnut) draws nothing in a combination.
fn draw<'e>(
    chart: &Chart<'_, 'e>,
    sub: &ChartData<'e>,
    rect: (f64, f64, f64, f64),
    frame: (f64, f64),
    parts: Parts,
) -> Result<Vec<Item>, RenderError> {
    let sub = &chart.with_data(sub);
    match sub.chart_type {
        ChartType::Bar => bar_parts(sub, rect, frame, parts),
        ChartType::Line => line_parts(sub, rect, frame, parts),
        ChartType::Area => area_parts(sub, rect, frame, parts),
        ChartType::Scatter => scatter_parts(sub, rect, frame, parts),
        ChartType::Stock => stock_parts(sub, rect, parts),
        _ => Ok(Vec::new()),
    }
}

/// The second pair's value axis where `place` puts it: its line, and its tick marks, labels
/// and gridlines over `scale`, laid out as the first pair's value axis is, mirrored where it
/// stands on the right. An axis crossing a category inside the plot has its line there and its
/// labels beside it; one whose labels stand across the plot (`c:tickLblPos` `low` or `high`)
/// has them beside the line that far out. `c:tickLblPos` is read by [`second_axis_sides`].
fn secondary_value_axis(
    chart: &Chart<'_, '_>,
    scale: &AxisScale,
    (x, y, w, h): (f64, f64, f64, f64),
    place: SecondAxisPlace,
) -> Result<SecondaryAxis, RenderError> {
    let stated = chart.secondary_value_axis.as_ref();
    if axis_is_deleted(stated) {
        return Ok(SecondaryAxis::default());
    }
    let beside = stated.map(|a| {
        let mut axis = a.clone();
        if matches!(
            axis.tick_label_position,
            Some(TickLabelPosition::High | TickLabelPosition::Low)
        ) {
            axis.tick_label_position = None;
        }
        axis
    });
    let axis = beside.as_ref();
    let line_x = match place.inside {
        Some(ratio) => x + ratio * w,
        None if place.right => x + w + place.step,
        None => x - place.step,
    };
    let label_x = match place.inside {
        Some(_) => line_x,
        None if place.labels_right => x + w + place.label_step,
        None => x - place.label_step,
    };
    let outline = chart.env.outline(axis.and_then(|a| a.line))?;
    let line = axis_line(chart, outline.as_ref());
    let mut marks: Vec<Item> = chart
        .env
        .path_item(segment(line_x, y, line_x, y + h)?, None, line.as_ref())?
        .into_iter()
        .collect();
    // The first pair's gridlines are the chart's; the second pair draws its own only when its
    // axis states them.
    let opts = ValueAxisLabelOptions {
        right: place.labels_right,
        line_x: Some(label_x),
        gridlines: axis.is_some_and(|a| a.major_gridlines),
        ..axis_label_options(chart, axis, w)
    };
    if (label_x - line_x).abs() < f64::EPSILON {
        let (furniture, ticks) = value_axis_parts(scale, x, y, h, opts)?;
        marks.extend(ticks);
        return Ok(SecondaryAxis { furniture, marks });
    }
    // Labels and tick marks stand at different lines: the labels beside theirs, the marks on
    // the axis line.
    let (furniture, _) = value_axis_parts(
        scale,
        x,
        y,
        h,
        ValueAxisLabelOptions {
            tick_mark: TickMark::None,
            ..opts
        },
    )?;
    let mut unlabelled = axis.cloned().unwrap_or_default();
    unlabelled.tick_label_position = Some(TickLabelPosition::None);
    let (_, ticks) = value_axis_parts(
        scale,
        x,
        y,
        h,
        ValueAxisLabelOptions {
            axis: Some(&unlabelled),
            right: place.right,
            line_x: Some(line_x),
            gridlines: false,
            ..opts
        },
    )?;
    marks.extend(ticks);
    Ok(SecondaryAxis { furniture, marks })
}

/// The second pair's category axis, drawn: a line one label band under the first category
/// axis's, with its tick marks and its labels. PowerPoint 16.113 stood it there whatever
/// `c:axPos` said, as the value axis it crosses crosses at zero (`chart-combo.pptx` slide
/// 3), and 16.114 the same, drawing its line and tick marks after the second value axis's
/// and before the first pair's (`testing/powerpoint-probes/chart-plot-area`, `second-cat`).
fn secondary_category_axis<'e>(
    chart: &Chart<'_, 'e>,
    sub: &ChartData<'e>,
    axis: &ChartAxis<'_>,
    (x, y, w, h): (f64, f64, f64, f64),
    cat_count: usize,
) -> Result<SecondaryAxis, RenderError> {
    let band = chart.second_axis_step(axis);
    let line_y = y + h + band;
    let stated = chart.env.outline(axis.line)?;
    let line = axis_line(chart, stated.as_ref());
    let mut marks: Vec<Item> = chart
        .env
        .path_item(segment(x, line_y, x + w, line_y)?, None, line.as_ref())?
        .into_iter()
        .collect();
    let sub_view = chart.with_data(sub);
    marks.extend(category_tick_marks(
        &sub_view,
        (x, y + band, w, h),
        cat_count,
        false,
    )?);
    let mut out = Vec::new();
    let slots = CategorySlots::of(sub, w, cat_count);
    let text = axis_text(chart, Some(axis))?;
    for c in 0..cat_count {
        if !draws_nth(c, axis.tick_label_skip) {
            continue;
        }
        let label = chart.categories.get(c).map_or("", String::as_str);
        out.extend(chart.label(
            &text.look,
            label,
            (x + slots.middle(c), text.below(line_y)),
            Anchor::Middle,
            None,
        )?);
    }
    Ok(SecondaryAxis {
        furniture: out,
        marks,
    })
}

#[cfg(test)]
mod tests;
