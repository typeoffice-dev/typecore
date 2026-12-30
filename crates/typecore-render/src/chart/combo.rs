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
//!   spans the series on the second pair, which stand over the primary one
//!   where theirs is deleted, as those of the primary pair do over the
//!   secondary one ([`values_over`]). Each sub-chart is handed the
//!   axis pinned to that scale, so a stacked column and a line on the same
//!   axis share their ticks.
//! - **Layering.** An area lies under a column or bar, which lies under a
//!   line, which lies under a scatter, whichever pair of axes each stands
//!   on (`chart-combo.pptx` slides 38 and 39: a line on the first axes
//!   over a column on the second, a column on the first over an area on
//!   the second); two of one type draw the first pair's first. Series
//!   stand over every gridline. The axis lines and tick marks stand over
//!   the areas and the columns and under the lines, the second pair's under
//!   the first's where the file states them after it,
//!   the data labels over everything and the labels of the axes over them
//!   ([`Parts`]): PowerPoint 16.114
//!   for Mac drew a column or an area chart with a line, on one pair of
//!   axes and with the line on a second, and an area under a column, in
//!   that order (`testing/powerpoint-probes/chart-plot-area`, `combo-order`
//!   and `second-cat`). A scatter or stock chart that is the first pair's
//!   only chart draws its axis lines there too, over the second pair's
//!   columns or area and under its own series (`scatter-stock`).
//! - **Axes.** Each pair's axes come from the first sub-chart on it, and stand where they
//!   would in that chart alone ([`second_pair`]), the second pair's past the labels of the first's on
//!   the same side of the plot. The four are drawn in the reverse of the order the file states them in.
//!
//! Measured in PowerPoint 16.113 for Mac on
//! `SlideGlance/slideglance:testing/corpus/decks/probes/chart-combo.pptx`.

use std::cmp::Reverse;

use typecore_draw::Item;
use typecore_model::chart::{AxisGroup, ChartAxis, ChartData, ChartType};

use self::groups::{Group, coded, groups_of, layer, second_categories, sub_charts, value_axis_of};
pub(crate) use self::groups::{kind_of, second_bars_lie, second_is_layered_first, values_over};
use self::second_axes::{DrawnAxis, second_value_axis};
use crate::chart::cartesian::area::area_parts;
use crate::chart::cartesian::axes::horizontal_bars;
use crate::chart::cartesian::axis_lines::order_of;
use crate::chart::cartesian::bar::bar_parts;
use crate::chart::cartesian::grid::{plot_extent, plot_scale, value_scale};
use crate::chart::cartesian::line::line_parts;
use crate::chart::cartesian::scatter::scatter_parts;
use crate::chart::cartesian::{OfAxes, Parts, value_extent};
use crate::chart::context::Chart;
use crate::chart::dates::cells::name_categories;
use crate::chart::dates::pair_index;
use crate::chart::layout::SecondAxisPlace;
use crate::chart::scale::{AxisScale, axis_is_deleted, baseline_ratio};
use crate::error::RenderError;

/// The scale of the value axis of `pair` over every series drawn over it and `slots` categories; `None` where
/// none is or they plot nothing but zero. The axis runs across the plot where bars drawn over it lie.
fn scale_over<'e>(
    chart: &Chart<'_, 'e>,
    groups: &[Group<'_>],
    subs: &[ChartData<'e>],
    pair: AxisGroup,
    slots: usize,
) -> Result<Option<AxisScale>, RenderError> {
    let mut span: Option<(f64, f64)> = None;
    let mut ends_at_whole = false;
    let mut horizontal = false;
    let over = |(group, _): &(&Group<'_>, _)| values_over(chart, group.axis) == pair;
    for (group, sub) in groups.iter().zip(subs).filter(over) {
        horizontal |= group.lies();
        let extent = match group.chart_type {
            ChartType::Bar | ChartType::Line | ChartType::Area => {
                let sub = chart.with_data(sub).of_pair(group.axis);
                plot_extent(&sub, slots).map(|e| ((e.low, e.high), e.whole))
            }
            _ => Some((value_extent(&sub.series), false)),
        };
        if let Some(((low, high), whole)) = extent {
            let (least, most) = span.unwrap_or((low, high));
            span = Some((least.min(low), most.max(high)));
            ends_at_whole |= whole;
        }
    }
    let Some(span) = span.filter(|span| *span != (0.0, 0.0)) else {
        return Ok(None);
    };
    let axis = value_axis_of(chart, pair);
    let scale = value_scale(chart, axis, span, ends_at_whole, horizontal)?;
    Ok((!scale.is_degenerate()).then_some(scale))
}

/// The scale of the value axis of `pair` in a chart of categories, before the chart is drawn: the labels of
/// the axis are given their room by it. `None` for an axis nothing is drawn over.
pub(crate) fn pair_scale(
    chart: &Chart<'_, '_>,
    pair: AxisGroup,
    horizontal: bool,
) -> Result<Option<AxisScale>, RenderError> {
    if chart.is_combo {
        let groups = groups_of(chart);
        let subs = sub_charts(chart, &groups, None);
        return scale_over(chart, &groups, &subs, pair, chart.slots());
    }
    if pair == AxisGroup::Secondary {
        return Ok(None);
    }
    let plot = plot_scale(chart, chart.slots(), horizontal)?;
    Ok(plot.map(|plot| plot.scale))
}

/// The second pair of axes of `chart` as the chart its axes stand in alone: the first of the charts on the pair,
/// over the pair's own axes, its value axis on the scale of every series on the pair. `None` where the
/// pair has no axis but the one its values run up the plot by, beside the category axis of the first pair.
pub(crate) fn second_pair<'e>(chart: &Chart<'_, 'e>) -> Result<Option<ChartData<'e>>, RenderError> {
    if !chart.is_combo {
        return Ok(None);
    }
    let groups = groups_of(chart);
    let on_second = |group: &Group<'_>| group.axis == AxisGroup::Secondary;
    let Some(at) = groups.iter().position(on_second) else {
        return Ok(None);
    };
    if second_categories(chart).is_none() && !groups[at].lies() {
        return Ok(None);
    }
    let mut subs = sub_charts(chart, &groups, None);
    let pair = values_over(chart, AxisGroup::Secondary);
    let scale = scale_over(chart, &groups, &subs, pair, chart.slots())?;
    let mut own = subs.swap_remove(at);
    let between = own.value_axis.as_ref().and_then(|axis| axis.cross_between);
    own.value_axis = chart.secondary_value_axis.as_ref().map(|axis| {
        let mut axis = coded(chart, axis);
        axis.cross_between = between;
        if let Some(scale) = &scale {
            pin(&mut axis, scale);
        }
        axis
    });
    own.category_levels = Vec::new();
    name_categories(&mut own, &chart.env.numbers);
    Ok(Some(own))
}

/// Draw a combination chart in the plot `rect` of a frame `frame` px.
#[allow(clippy::too_many_lines)]
pub(crate) fn combo_chart(
    chart: &Chart<'_, '_>,
    rect: (f64, f64, f64, f64),
    frame: (f64, f64),
    second_axis: SecondAxisPlace,
) -> Result<Vec<Item>, RenderError> {
    if chart.series.is_empty() {
        return Ok(Vec::new());
    }
    let groups = groups_of(chart);
    let mut cat_count = chart.slots();
    if cat_count == 0 {
        return Ok(Vec::new());
    }
    // A scatter on the second pair whose own X axis is not drawn stands on the first pair's
    // category axis, which then holds a slot for each whole number up to the largest X the
    // scatter states, and a point's X is the centre of its slot (`chart-combo.pptx` slide 8:
    // four columns in slots 1 to 4 and four markers at 10, 35, 60 and 85, in 85 slots, the
    // last marker half a slot inside the plot's edge).
    let shared_span = shared_category_span(chart, &groups, cat_count);
    if let Some(span) = shared_span {
        cat_count = span;
    }
    let mut subs = sub_charts(chart, &groups, shared_span);

    // One scale for each pair's value axis, over every series on it.
    let mut scales: [Option<AxisScale>; 2] = [None, None];
    for (slot, pair) in [AxisGroup::Primary, AxisGroup::Secondary]
        .into_iter()
        .enumerate()
    {
        scales[slot] = scale_over(chart, &groups, &subs, pair, cat_count)?;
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
        let slot = usize::from(values_over(chart, group.axis) == AxisGroup::Secondary);
        if let (Some(scale), Some(axis)) = (&scales[slot], sub.value_axis.as_mut()) {
            pin(axis, scale);
        }
    }

    let mut out = Vec::new();
    // The primary pair's axes come from the first sub-chart on it.
    let first = groups
        .iter()
        .position(|g| g.axis == AxisGroup::Primary)
        .unwrap_or(0);
    // The first pair's axes are its own though its series stand over the second's values, and
    // stand where its category axis crosses the value axis its `c:crossAx` names; its series
    // keep their own pair's crossing.
    let crossed = crossed_on_secondary(chart, &scales);
    let apart = values_over(chart, AxisGroup::Primary) == AxisGroup::Secondary;
    let moved = subs
        .get(first)
        .filter(|_| apart || crossed.is_some())
        .map(|sub| {
            let mut moved = sub.clone();
            if apart {
                moved.value_axis = chart.value_axis.as_ref().map(|axis| coded(chart, axis));
                if let (Some(axis), Some(scale)) = (moved.value_axis.as_mut(), &scales[1]) {
                    pin(axis, scale);
                }
            }
            if let (Some(axis), Some(at)) = (moved.category_axis.as_mut(), crossed) {
                axis.crosses = None;
                axis.crosses_at = Some(at);
            }
            moved
        });
    let axes_sub = moved.as_ref().or(subs.get(first));
    // The view the axes of each pair are drawn by, and the charts on it.
    let views = [AxisGroup::Primary, AxisGroup::Secondary].map(|pair| chart.of_pair(pair));
    let own = second_pair(chart)?;
    let plot = (rect, frame);
    // The axes in the order they are drawn in where the file does not say: the second pair's, each pair's value
    // axis first.
    let mut axes = Vec::new();
    match (&own, &scales[1]) {
        (Some(own), _) if horizontal_bars(own) => {
            axes.push(drawn_axis(&views[1], own, plot, OfAxes::Value)?);
        }
        (_, Some(scale)) => axes.push(second_value_axis(chart, scale, rect, second_axis)?),
        _ => {}
    }
    if let Some(own) = &own {
        axes.push(drawn_axis(&views[1], own, plot, OfAxes::Category)?);
    }
    let mut first = Vec::new();
    if let Some(sub) = axes_sub {
        for of in [OfAxes::Value, OfAxes::Category] {
            first.push(drawn_axis(&views[0], sub, plot, of)?);
        }
    }
    for axis in first.iter_mut().chain(&mut axes) {
        out.append(&mut axis.grid);
    }
    out = chart.bordered(out);
    axes.append(&mut first);
    axes.sort_by_key(|axis| Reverse(axis.order));
    // The sub-charts whose series lie under the axis lines: the areas and the columns.
    let under = groups
        .iter()
        .take_while(|g| layer(g.chart_type) <= layer(ChartType::Bar))
        .count();
    // A chart build names a series by its place in the whole chart, which each sub-chart's
    // points are keyed by.
    let drawn = |at: usize, parts: Parts| -> Result<Vec<Item>, RenderError> {
        chart.env.places.replace(groups[at].series.clone());
        let view = &views[pair_index(groups[at].axis)];
        let items = draw(view, &subs[at], rect, frame, parts);
        chart.env.places.replace(Vec::new());
        items
    };
    for at in 0..under {
        out.extend(drawn(at, Parts::SERIES)?);
    }
    for axis in &mut axes {
        out.append(&mut axis.marks);
    }
    for at in under..subs.len() {
        out.extend(drawn(at, Parts::SERIES)?);
    }
    for at in 0..subs.len() {
        out.extend(drawn(at, Parts::LABELS)?);
    }
    out.extend(axes.into_iter().flat_map(|axis| axis.labels));
    Ok(out)
}

/// The pair of the value axis the first category axis names in its `c:crossAx`: its own but where that is
/// the second one's.
pub(crate) fn crossed_pair(chart: &ChartData<'_>) -> AxisGroup {
    let named = chart.category_axis.as_ref().and_then(|axis| axis.crossed);
    let second = chart.secondary_value_axis.as_ref().and_then(|axis| axis.id);
    if named.is_some() && named == second {
        AxisGroup::Secondary
    } else {
        AxisGroup::Primary
    }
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
    if crossed_pair(chart) == AxisGroup::Primary {
        return None;
    }
    let category = chart.category_axis.as_ref()?;
    let (own, other) = (scales[0].as_ref()?, scales[1].as_ref()?);
    if own.log_base.is_some() {
        return None;
    }
    let ratio = baseline_ratio(other, Some(category));
    Some(own.min + ratio * (own.max - own.min))
}

/// The most slots a category axis shared with a scatter holds.
const MAX_SHARED_SLOTS: usize = 4096;

/// How many slots the first pair's category axis holds when a scatter on the second pair
/// stands on it, or `None` when none does: the scatter's own X axis is deleted, so its
/// points are read against the categories. The span is the largest of the category count
/// and the largest X the scatter states, rounded up to a whole slot.
fn shared_category_span(
    chart: &ChartData<'_>,
    groups: &[Group<'_>],
    categories: usize,
) -> Option<usize> {
    let scatter_second = groups
        .iter()
        .any(|g| g.chart_type == ChartType::Scatter && g.axis == AxisGroup::Secondary);
    let own_axis_drawn = chart
        .secondary_category_axis
        .as_ref()
        .is_none_or(|axis| !axis_is_deleted(Some(axis)));
    if !scatter_second || own_axis_drawn || chart.chart_type == ChartType::Scatter {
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

/// The axis of `sub` that `of` names, over the plot of the given rectangle and frame, drawn by the renderer of its
/// type.
fn drawn_axis<'e>(
    chart: &Chart<'_, 'e>,
    sub: &ChartData<'e>,
    (rect, frame): ((f64, f64, f64, f64), (f64, f64)),
    of: OfAxes,
) -> Result<DrawnAxis, RenderError> {
    // The border of the plot area lies over the gridlines of both pairs, which the combination draws first.
    let unbordered = &chart.with_plot_border(None);
    let part = |parts: Parts| draw(unbordered, sub, rect, frame, parts.of(of));
    let stated = if of.value() {
        sub.value_axis.as_ref()
    } else {
        sub.category_axis.as_ref()
    };
    Ok(DrawnAxis {
        order: order_of(stated),
        grid: part(Parts::GRID)?,
        marks: part(Parts::MARKS)?,
        labels: part(Parts::AXIS_LABELS)?,
    })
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
        ChartType::Line | ChartType::Stock => line_parts(sub, rect, frame, parts),
        ChartType::Area => area_parts(sub, rect, frame, parts),
        ChartType::Scatter => scatter_parts(sub, rect, frame, parts),
        _ => Ok(Vec::new()),
    }
}

mod groups;
mod second_axes;
#[cfg(test)]
mod tests;
