//! An axis of a combination chart in the parts drawn apart, and the second pair's value axis up the plot.

use typecore_draw::Item;

use crate::chart::cartesian::axis_lines::order_of;
use crate::chart::common::axis::{
    ValueAxisLabelOptions, axis_label_options, axis_line, value_axis_grid, value_axis_labels,
    value_axis_marks,
};
use crate::chart::context::Chart;
use crate::chart::layout::SecondAxisPlace;
use crate::chart::paint::segment;
use crate::chart::scale::{AxisScale, axis_is_deleted};
use crate::error::RenderError;

/// One of the axes of a combination chart in the parts it layers apart.
#[derive(Default)]
pub(super) struct DrawnAxis {
    /// Its place among the axes of the file.
    pub order: usize,
    /// Its gridlines, under the series.
    pub grid: Vec<Item>,
    /// Its line and its tick marks, over the areas and the columns.
    pub marks: Vec<Item>,
    /// Its labels, over everything.
    pub labels: Vec<Item>,
}

/// The second pair's value axis where `place` puts it: its line, and its tick marks, labels
/// and gridlines over `scale`, laid out as the first pair's value axis is, mirrored where it
/// stands on the right. An axis crossing a category inside the plot has its line there and its
/// labels beside it; one whose labels stand across the plot (`c:tickLblPos` `low` or `high`)
/// has them beside the line that far out. `c:tickLblPos` is read by
/// [`second_axis_sides`](crate::chart::layout::sides::second_axis_sides).
pub(super) fn second_value_axis(
    chart: &Chart<'_, '_>,
    scale: &AxisScale,
    (x, y, w, h): (f64, f64, f64, f64),
    place: SecondAxisPlace,
) -> Result<DrawnAxis, RenderError> {
    let axis = chart.secondary_value_axis.as_ref();
    if axis_is_deleted(axis) {
        return Ok(DrawnAxis::default());
    }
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
    let beside = |right: bool, at: f64| ValueAxisLabelOptions {
        right,
        line_x: Some(at),
        gridlines: axis.is_some_and(|a| a.major_gridlines),
        ..axis_label_options(chart, axis, w)
    };
    // The labels may stand at a line of their own, the marks stand on the axis' line.
    let marked_right = if (label_x - line_x).abs() < f64::EPSILON {
        place.labels_right
    } else {
        place.right
    };
    let labels = beside(place.labels_right, label_x);
    marks.extend(value_axis_marks(
        scale,
        (x, y, h),
        beside(marked_right, line_x),
    )?);
    Ok(DrawnAxis {
        order: order_of(axis),
        grid: value_axis_grid(scale, (x, y, h), labels)?,
        marks,
        labels: value_axis_labels(scale, (x, y, h), labels)?,
    })
}
