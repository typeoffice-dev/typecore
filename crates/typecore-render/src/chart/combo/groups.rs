//! The charts a combination is made of: which series each holds, on which pair of axes it stands and what its
//! element states.

use typecore_model::chart::{
    AxisGroup, BarDirection, ChartAxis, ChartData, ChartSeries, ChartSubChart, ChartType,
    CrossBetween, NumberFormat,
};

use crate::chart::common::values::axis_code;
use crate::chart::scale::axis_is_deleted;

/// One sub-chart of a combination chart: the series it holds, by their place in the chart.
pub(super) struct Group<'e> {
    /// The properties its element states.
    pub style: ChartSubChart<'e>,
    pub chart_type: ChartType,
    pub axis: AxisGroup,
    pub series: Vec<usize>,
}

impl Group<'_> {
    /// Its bars lie: its values run across the plot and its names up the side.
    pub(super) fn lies(&self) -> bool {
        self.chart_type == ChartType::Bar && self.style.bar_direction == Some(BarDirection::Bar)
    }
}

/// Where a type's sub-chart lies among the others: lower first.
pub(super) const fn layer(chart_type: ChartType) -> u8 {
    match chart_type {
        ChartType::Area => 0,
        ChartType::Bar => 1,
        ChartType::Line => 2,
        ChartType::Stock => 3,
        ChartType::Scatter => 4,
        _ => 5,
    }
}

/// The kind of chart `series` belongs to in `chart` and the pair of axes that chart stands on.
pub(crate) fn kind_of(chart: &ChartData<'_>, series: &ChartSeries<'_>) -> (ChartType, AxisGroup) {
    let kind = series.sub_chart_type.unwrap_or(chart.chart_type);
    (kind, series.axis_group.unwrap_or_default())
}

/// The pair of axes over whose values the charts of `pair` are drawn: their own, but where its value axis is
/// deleted the other, and the first where both are.
///
/// PowerPoint 16.114 for Mac drew lines, columns, stacked columns and areas on a second pair whose deleted
/// value axis ran to 80 over the 0 to 40, or 100, of the first, and lines on a first pair whose value axis
/// was deleted over the 0 to 80 of the second's, which was drawn
/// (`testing/powerpoint-probes/chart-drawing`, `layers`).
pub(crate) fn values_over(chart: &ChartData<'_>, pair: AxisGroup) -> AxisGroup {
    let Some(second) = chart.secondary_value_axis.as_ref() else {
        return pair;
    };
    if axis_is_deleted(Some(second)) {
        AxisGroup::Primary
    } else if axis_is_deleted(chart.value_axis.as_ref()) {
        AxisGroup::Secondary
    } else {
        pair
    }
}

/// The category axis of the second pair of `chart`, where it is drawn: the series of the pair stand along it then, and
/// along the first pair's otherwise.
pub(super) fn second_categories<'c, 'e>(chart: &'c ChartData<'e>) -> Option<&'c ChartAxis<'e>> {
    let axis = chart.secondary_category_axis.as_ref();
    axis.filter(|axis| !axis_is_deleted(Some(*axis)))
}

/// Whether the bars of the second pair of `chart` lie, its values running across the plot and its names up the side.
pub(crate) fn second_bars_lie(chart: &ChartData<'_>) -> bool {
    chart.is_combo
        && groups_of(chart)
            .iter()
            .find(|group| group.axis == AxisGroup::Secondary)
            .is_some_and(Group::lies)
}

/// Whether the lowest of the charts `chart` is made of stands on its second pair of axes.
pub(crate) fn second_is_layered_first(chart: &ChartData<'_>) -> bool {
    let place = |series| {
        let (kind, pair) = kind_of(chart, series);
        (layer(kind), pair == AxisGroup::Secondary)
    };
    let lowest = chart.series.iter().map(place).min();
    lowest.is_some_and(|(_, second)| second)
}

/// The value axis of `pair`.
pub(super) const fn value_axis_of<'c, 'e>(
    chart: &'c ChartData<'e>,
    pair: AxisGroup,
) -> Option<&'c ChartAxis<'e>> {
    match pair {
        AxisGroup::Primary => chart.value_axis.as_ref(),
        AxisGroup::Secondary => chart.secondary_value_axis.as_ref(),
    }
}

/// `axis`, one of the value axes of `chart`, stating the format its labels are written in: a sub-chart does not hold
/// all the series the format may come from.
pub(super) fn coded<'e>(chart: &ChartData<'e>, axis: &ChartAxis<'e>) -> ChartAxis<'e> {
    let number_format = axis_code(chart, Some(axis)).map(|code| NumberFormat {
        format_code: code.to_owned(),
        source_linked: Some(false),
    });
    ChartAxis {
        number_format,
        ..axis.clone()
    }
}

/// The properties of the sub-chart of `chart_type` on `axis`: the ones the model keeps for
/// it, else the chart-level ones for the sub-chart of the chart's own type on the primary
/// pair and the defaults for another.
fn style_of<'e>(
    chart: &ChartData<'e>,
    chart_type: ChartType,
    axis: AxisGroup,
) -> ChartSubChart<'e> {
    let stated = chart
        .sub_charts
        .iter()
        .find(|c| c.chart_type == chart_type && c.axis_group == axis);
    if let Some(own) = stated {
        return own.clone();
    }
    let bare = ChartSubChart::of(chart_type, axis);
    if chart_type != chart.chart_type || axis != AxisGroup::Primary {
        return bare;
    }
    ChartSubChart {
        grouping: chart.grouping,
        bar_direction: chart.bar_direction,
        gap_width: chart.gap_width,
        overlap: chart.overlap,
        drop_lines: chart.drop_lines,
        hi_low_lines: chart.hi_low_lines,
        up_down_bars: chart.up_down_bars.clone(),
        series_lines: chart.series_lines,
        ..bare
    }
}

/// The sub-charts of `chart` in the order they are drawn.
///
/// A series belongs to the sub-chart of its type on its pair of axes. The properties of a
/// sub-chart are those [`ChartData::sub_charts`] keeps for it; a chart that keeps none (one
/// built in code) gives the chart-level ones to the sub-chart of its own type on the
/// primary pair and leaves the others to their defaults.
pub(super) fn groups_of<'e>(chart: &ChartData<'e>) -> Vec<Group<'e>> {
    let mut groups: Vec<Group<'e>> = Vec::new();
    for (index, s) in chart.series.iter().enumerate() {
        let (chart_type, axis) = kind_of(chart, s);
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
    group: &Group<'e>,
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
    sub.drop_lines = group.style.drop_lines;
    sub.hi_low_lines = group.style.hi_low_lines;
    sub.up_down_bars.clone_from(&group.style.up_down_bars);
    sub.series_lines = group.style.series_lines;
    // The varied colours of a one-series chart are a property of the chart's own element,
    // which a combination states once per sub-chart.
    sub.vary_colors = Some(false);
    sub.data_table = None;
    sub.legend = None;
    sub.title = None;
    let secondary = group.axis == AxisGroup::Secondary;
    let stated = value_axis_of(chart, values_over(chart, group.axis));
    // A chart with no axis element draws the axis it implies.
    let mut value_axis = stated.map_or_else(
        || ChartAxis {
            delete: Some(false),
            ..ChartAxis::default()
        },
        |axis| coded(chart, axis),
    );
    value_axis.cross_between = Some(between);
    sub.value_axis = Some(value_axis);
    // A scatter chart whose own axis across is not drawn stands along that of another before it.
    let across = chart.secondary_category_axis.as_ref();
    let across = across
        .filter(|_| chart.chart_type != ChartType::Scatter || second_categories(chart).is_some());
    if secondary && let Some(axis) = across {
        sub.category_axis = Some(axis.clone());
    }
    let own = chart.second_categories.as_ref();
    if secondary && let Some(own) = own.filter(|_| second_categories(chart).is_some()) {
        sub.categories.clone_from(&own.labels);
        sub.category_numbers.clone_from(&own.numbers);
        sub.category_levels = Vec::new();
    }
    sub.secondary_value_axis = None;
    sub.secondary_category_axis = None;
    sub
}

/// The charts `groups` of `chart` are drawn as, their categories widened to the `shared_span` slots a scatter
/// needs of them where it does.
pub(super) fn sub_charts<'e>(
    chart: &ChartData<'e>,
    groups: &[Group<'e>],
    shared_span: Option<usize>,
) -> Vec<ChartData<'e>> {
    // The charts of a pair lay their categories out as its value axis says, between the ticks or on them, and
    // those that stand along the first pair's category axis as the first one's (PowerPoint 16.114 for Mac,
    // `testing/powerpoint-probes/chart-drawing`, `pairs`: areas of a second pair on the ticks over columns
    // between them).
    let between = |stated: Option<CrossBetween>, unstated: ChartType| match stated {
        Some(CrossBetween::MidCat) => CrossBetween::MidCat,
        None if unstated == ChartType::Area => CrossBetween::MidCat,
        _ => CrossBetween::Between,
    };
    let first = between(
        chart
            .value_axis
            .as_ref()
            .and_then(|axis| axis.cross_between),
        chart.chart_type,
    );
    let own = second_categories(chart).and_then(|_| {
        let group = groups.iter().find(|g| g.axis == AxisGroup::Secondary)?;
        let axis = chart.secondary_value_axis.as_ref();
        Some(between(
            axis.and_then(|a| a.cross_between),
            group.chart_type,
        ))
    });
    let second = own.unwrap_or(first);
    // The chart without its series, which each sub-chart then holds its own of.
    let mut shell = chart.clone();
    shell.series = Vec::new();
    if let Some(span) = shared_span {
        shell.categories.resize(span, String::new());
    }
    shell.sub_charts = Vec::new();
    groups
        .iter()
        .map(|g| {
            let of_first = g.axis == AxisGroup::Primary;
            sub_chart(&shell, chart, g, if of_first { first } else { second })
        })
        .collect()
}
