//! What the cells of a chart's categories make of its category axes and of its points' names.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `dates`, and
//! `testing/powerpoint-probes/side-legend`: an axis that chooses its kind by itself (`c:auto` on, or left out)
//! counts days where the cells of the categories are numbers whose format writes a date, however the axis is
//! written and whatever format it states itself. One that does not is the kind it is written as, but a `c:dateAx`
//! over cells that hold text, and any over a radar chart's, is an axis of categories.

use typecore_model::chart::{
    AxisGroup, AxisKind, CategoryNumbers, ChartAxis, ChartData, ChartType, PointName,
};

use crate::chart::common::numbers::Numbers;
use crate::chart::common::values::point_name;

/// Settles which of the category axes of `data` count days, each by the cells of the categories along it, and gives
/// its categories the names its first category axis writes along them ([`name_categories`]).
pub(crate) fn settle_categories(data: &mut ChartData<'_>, numbers: &Numbers) {
    let radar = data.chart_type == ChartType::Radar;
    let mut settled = [
        data.category_axis.take(),
        data.secondary_category_axis.take(),
    ];
    let pairs = [AxisGroup::Primary, AxisGroup::Secondary];
    for (axis, pair) in settled.iter_mut().zip(pairs) {
        let Some(axis) = axis else { continue };
        if matches!(axis.kind, AxisKind::Category | AxisKind::Date) {
            let days =
                cells_along(data, pair).is_some_and(|cells| counts_days(axis, cells, numbers));
            axis.kind = if days && !radar {
                AxisKind::Date
            } else {
                AxisKind::Category
            };
        }
    }
    [data.category_axis, data.secondary_category_axis] = settled;
    name_categories(data, numbers);
}

/// The cells of the categories along the category axis of `pair`, where they hold numbers: those of the second pair
/// where its series state categories of their own.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `pairs` slides 74 and 75: a line on a second
/// pair stood along the five days its own categories span, over columns of four quarters.
pub(super) fn cells_along<'c>(
    chart: &'c ChartData<'_>,
    pair: AxisGroup,
) -> Option<&'c CategoryNumbers> {
    match &chart.second_categories {
        Some(own) if pair == AxisGroup::Secondary => own.numbers.as_ref(),
        _ => chart.category_numbers.as_ref(),
    }
}

/// Gives the categories of `data` the names its category axis writes along them where their cells hold numbers.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/number-formats`: in the format the axis states; each in that
/// of its own cell under an axis whose `c:numFmt` is linked to the source, and all in that of the cells together under
/// one that has none.
pub(crate) fn name_categories(data: &mut ChartData<'_>, numbers: &Numbers) {
    let Some(cells) = &data.category_numbers else {
        return;
    };
    let axis = data.category_axis.as_ref();
    let format = axis.and_then(|axis| axis.number_format.as_ref());
    let names = cells.names.iter().map(|name| match name {
        PointName::Text(text) => text.clone(),
        PointName::Number { value, format: own } => {
            let code = match format {
                Some(format) => format.stated().or(own.as_deref()),
                None => cells.format.as_deref(),
            };
            numbers.text(*value, code)
        }
    });
    data.categories = names.collect();
}

/// Whether `axis` counts the days of `cells`.
fn counts_days(axis: &ChartAxis<'_>, cells: &CategoryNumbers, numbers: &Numbers) -> bool {
    if axis.auto == Some(false) {
        return axis.kind == AxisKind::Date;
    }
    let code = cells.format.as_deref();
    code.is_some_and(|code| numbers.writes_date(code))
}

/// The names of the points of `chart` along a category axis or around a pie: what their cells hold, each number in the
/// format of its cell, or the categories under the names of their groups.
pub(super) fn point_names(chart: &ChartData<'_>, numbers: &Numbers) -> Vec<String> {
    match &chart.category_numbers {
        Some(cells) => {
            let names = cells.names.iter().cloned();
            names.map(|name| point_name(numbers, name)).collect()
        }
        None => chart.grouped_names(),
    }
}
