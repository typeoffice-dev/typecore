//! What the cells of a chart's categories make of its category axes and of its points' names.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `dates`, and
//! `testing/powerpoint-probes/side-legend`: an axis that chooses its kind by itself (`c:auto` on, or left out)
//! counts days where the cells of the categories are numbers whose format writes a date, however the axis is
//! written and whatever format it states itself. One that does not is the kind it is written as, but a `c:dateAx`
//! over cells that hold text, and any over a radar chart's, is an axis of categories.

use typecore_model::chart::{
    AxisKind, CategoryNumbers, ChartAxis, ChartData, ChartType, PointName,
};

use super::format::writes_date;
use crate::chart::common::values::{cell_text, point_name, stated_code};

/// Settles which of the category axes of `data` count days, and gives its categories the names its first category
/// axis writes along them ([`name_categories`]).
pub(crate) fn settle_categories(data: &mut ChartData<'_>) {
    let numbers = data.category_numbers.take();
    let radar = data.chart_type == ChartType::Radar;
    let mut axes = [&mut data.category_axis, &mut data.secondary_category_axis];
    for axis in axes.iter_mut().filter_map(|axis| axis.as_mut()) {
        if matches!(axis.kind, AxisKind::Category | AxisKind::Date) {
            let days = numbers
                .as_ref()
                .is_some_and(|cells| counts_days(axis, cells));
            axis.kind = if days && !radar {
                AxisKind::Date
            } else {
                AxisKind::Category
            };
        }
    }
    data.category_numbers = numbers;
    name_categories(data);
}

/// Gives the categories of `data` the names its category axis writes along them where their cells hold numbers: in the
/// format the axis states, or in that of the cells where it takes theirs.
pub(crate) fn name_categories(data: &mut ChartData<'_>) {
    let Some(cells) = &data.category_numbers else {
        return;
    };
    let axis = data.category_axis.as_ref();
    let code = axis.and_then(stated_code).or(cells.format.as_deref());
    let names = cells.names.iter().map(|name| match name {
        PointName::Text(text) => text.clone(),
        PointName::Number { value, .. } => cell_text(data, *value, code),
    });
    data.categories = names.collect();
}

/// Whether `axis` counts the days of `cells`.
fn counts_days(axis: &ChartAxis<'_>, cells: &CategoryNumbers) -> bool {
    if axis.auto == Some(false) {
        return axis.kind == AxisKind::Date;
    }
    cells.format.as_deref().is_some_and(writes_date)
}

/// The names of the points of `chart` along a category axis or around a pie: what their cells hold, each number in the
/// format of its cell, or the categories under the names of their groups.
pub(super) fn point_names(chart: &ChartData<'_>) -> Vec<String> {
    match &chart.category_numbers {
        Some(cells) => {
            let names = cells.names.iter().cloned();
            names.map(|name| point_name(chart, name)).collect()
        }
        None => chart.grouped_names(),
    }
}
