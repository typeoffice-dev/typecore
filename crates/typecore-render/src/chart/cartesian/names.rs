//! The names of the category axis along a plot, as the layout set them.

use typecore_draw::Item;
use typecore_model::chart::ChartAxis;

use super::axes::category_labels_drawn;
use crate::chart::common::axis::{Stand, axis_text};
use crate::chart::context::{Chart, Outset};
use crate::chart::layout::sides::{AxisSides, axis_sides, labels_along_side};
use crate::error::RenderError;

/// The line the labels of `axis`, the one running across a plot from `y` to `y + h`, stand by: the axis's
/// own, at the height `line`, or the edge of the plot whose side the axis states them along (`low` and
/// `high`), over it or under it as `sides` says, as far `out` of the plot as the labels of the other pair
/// reach there.
pub(crate) fn across_stand(
    axis: Option<&ChartAxis<'_>>,
    sides: AxisSides,
    (y, h): (f64, f64),
    line: f64,
    out: Outset,
) -> Stand {
    match (labels_along_side(axis), sides.labels_top) {
        (true, true) => Stand::Over(y - out.labels),
        (true, false) => Stand::Under(y + h + out.labels),
        (false, true) => Stand::Over(line),
        (false, false) => Stand::Under(line),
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
    let (sides, out) = (axis_sides(chart), chart.outside.category);
    let line = line.unwrap_or(if sides.horizontal_top {
        y - out.line
    } else {
        y + h + out.line
    });
    let stand = across_stand(chart.category_axis.as_ref(), sides, (y, h), line, out);
    set_category_names(chart, stand, slot, middle)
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
