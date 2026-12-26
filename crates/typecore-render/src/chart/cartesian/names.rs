//! The names of the category axis along a plot, as the layout set them.

use typecore_draw::Item;
use typecore_model::chart::{ChartData, TickLabelPosition};

use super::axes::category_labels_drawn;
use crate::chart::common::axis::{Stand, axis_text};
use crate::chart::context::Chart;
use crate::chart::layout::sides::axis_sides;
use crate::chart::scale::tick_label_position;
use crate::error::RenderError;

/// The line the labels of the axis running across the plot stand by: under the plot, or over it
/// when [`axis_sides`] stands the axis along the top, or under the line the axis stands at
/// when that is inside the plot (`line`). An axis inside the plot states where its labels
/// go: beside it (`nextTo`), under the plot (`low`) or over it (`high`).
pub(crate) fn across_stand(chart: &ChartData<'_>, y: f64, h: f64, line: Option<f64>) -> Stand {
    if let Some(at) = line {
        return match tick_label_position(chart.category_axis.as_ref()) {
            Some(TickLabelPosition::Low) => Stand::Under(y + h),
            Some(TickLabelPosition::High) => Stand::Over(y),
            _ => Stand::Under(at),
        };
    }
    if axis_sides(chart).horizontal_top {
        Stand::Over(y)
    } else {
        Stand::Under(y + h)
    }
}

/// The names of the category axis across a plot from `y` to `y + h`, as the layout set them, each
/// in its category's slot, `slot` px wide around what `middle` gives. `line` is the height the
/// axis stands at inside the plot.
pub(crate) fn category_names(
    chart: &Chart<'_, '_>,
    (y, h): (f64, f64),
    line: Option<f64>,
    slot: f64,
    middle: impl Fn(usize) -> f64,
) -> Result<Vec<Item>, RenderError> {
    set_category_names(chart, across_stand(chart, y, h, line), slot, middle)
}

/// The names of the category axis along an axis they `stand` under or over, each in its slot as
/// [`category_names`] draws them.
pub(crate) fn set_category_names(
    chart: &Chart<'_, '_>,
    stand: Stand,
    slot: f64,
    middle: impl Fn(usize) -> f64,
) -> Result<Vec<Item>, RenderError> {
    let mut out = Vec::new();
    let Some(names) = chart
        .names
        .filter(|_| category_labels_drawn(chart.category_axis.as_ref()))
    else {
        return Ok(out);
    };
    let text = axis_text(chart, chart.category_axis.as_ref())?;
    for (c, lines) in names.lines.iter().enumerate() {
        if !lines.is_empty() {
            let at = (middle(c), slot);
            out.extend(text.set_along(chart, (names.turn, lines), at, stand)?);
        }
    }
    Ok(out)
}
