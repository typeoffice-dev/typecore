//! The axes of a combination chart's second pair.

use typecore_draw::Item;
use typecore_model::chart::{AxisGroup, ChartAxis, ChartData};
use typecore_text::drawn::label::Anchor;

use crate::chart::cartesian::axis_lines::category_tick_marks;
use crate::chart::cartesian::grid::CategorySlots;
use crate::chart::common::axis::{
    ValueAxisLabelOptions, axis_label_options, axis_line, axis_text, value_axis_grid,
    value_axis_labels, value_axis_marks,
};
use crate::chart::context::Chart;
use crate::chart::dates::cells::name_categories;
use crate::chart::layout::SecondAxisPlace;
use crate::chart::paint::segment;
use crate::chart::scale::{AxisScale, axis_is_deleted, draws_nth};
use crate::error::RenderError;

/// One of the second pair's axes in the parts a combination chart layers apart.
#[derive(Default)]
pub(super) struct SecondAxis {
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
) -> Result<SecondAxis, RenderError> {
    let axis = chart.secondary_value_axis.as_ref();
    if axis_is_deleted(axis) {
        return Ok(SecondAxis::default());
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
    Ok(SecondAxis {
        grid: value_axis_grid(scale, (x, y, h), labels)?,
        marks,
        labels: value_axis_labels(scale, (x, y, h), labels)?,
    })
}

/// The second pair's category axis, drawn: a line one label band under the first category
/// axis's, with its tick marks and its labels. PowerPoint 16.113 stood it there whatever
/// `c:axPos` said, as the value axis it crosses crosses at zero (`chart-combo.pptx` slide
/// 3), and 16.114 the same, drawing its line and tick marks after the second value axis's
/// and before the first pair's (`testing/powerpoint-probes/chart-plot-area`, `second-cat`).
/// `sub` is the first chart of the pair, whose category axis it is.
pub(super) fn second_category_axis<'e>(
    chart: &Chart<'_, 'e>,
    sub: &ChartData<'e>,
    axis: &ChartAxis<'_>,
    (x, y, w, h): (f64, f64, f64, f64),
) -> Result<SecondAxis, RenderError> {
    let band = chart.second_axis_step(axis);
    let line_y = y + h + band;
    let stated = chart.env.outline(axis.line)?;
    let line = axis_line(chart, stated.as_ref());
    let mut marks: Vec<Item> = chart
        .env
        .path_item(segment(x, line_y, x + w, line_y)?, None, line.as_ref())?
        .into_iter()
        .collect();
    let mut named = sub.clone();
    name_categories(&mut named, &chart.env.numbers);
    let sub_view = chart.with_data(&named).of_pair(AxisGroup::Secondary);
    let cat_count = sub_view.slots();
    marks.extend(category_tick_marks(
        &sub_view,
        (x, y + band, w, h),
        cat_count,
        false,
    )?);
    let mut labels = Vec::new();
    let slots = CategorySlots::of(sub, w, cat_count);
    let text = axis_text(chart, Some(axis))?;
    // The labels of a date axis are already the ones its steps reach.
    let skip = axis.tick_label_skip.filter(|_| sub_view.dates.is_none());
    for (c, label) in sub_view.slot_labels().iter().enumerate() {
        if label.is_empty() || !draws_nth(c, skip) {
            continue;
        }
        labels.extend(chart.label(
            &text.look,
            label,
            (x + slots.middle(c), text.below(line_y)),
            Anchor::Middle,
            None,
        )?);
    }
    Ok(SecondAxis {
        marks,
        labels,
        ..SecondAxis::default()
    })
}
