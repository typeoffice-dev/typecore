//! Which side of the plot each axis stands on.

use typecore_model::chart::{
    AxisCrosses, AxisGroup, AxisPosition, BarDirection, ChartAxis, ChartData, ChartType,
    TickLabelPosition,
};

use crate::chart::cartesian::points::points_between_categories;
use crate::chart::cartesian::scatter::scatter_scales;
use crate::chart::context::Chart;
use crate::chart::scale::{crosses_at_far_end, inside_ratio, tick_label_position};
use crate::error::RenderError;

/// Which side of the plot each axis of a chart over two axes stands on, and which side its labels do.
/// For an axis standing inside the plot they are the sides of its own line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct AxisSides {
    /// The axis running up the plot stands on its right.
    pub vertical_right: bool,
    /// The axis running across the plot stands along its top.
    pub horizontal_top: bool,
    /// The labels of the axis running up the plot stand right of it.
    pub labels_right: bool,
    /// The labels of the axis running across the plot stand over it.
    pub labels_top: bool,
}

/// Whether the chart is a pie or a doughnut, which draw in a square plot with no axes.
/// PowerPoint 16.113 for Mac filled the same centred square with a doughnut's ring as with
/// a pie (510.7 px at the same place in a 960 x 540 px frame with a right legend).
pub(crate) fn is_round(chart: &ChartData<'_>) -> bool {
    !chart.is_combo && matches!(chart.chart_type, ChartType::Pie | ChartType::Doughnut)
}

/// Where the axes of a chart over two axes stand.
///
/// Each axis crosses the other at that axis's low end, so when the other axis runs `maxMin`
/// it stands at the far side. PowerPoint for Mac 16.113 drew a column chart whose value axis
/// ran `maxMin` with its category labels and title along the top, one whose category axis
/// ran `maxMin` with its value labels and title on the right, and the same of a horizontal
/// bar chart with the two axes' parts swapped.
///
/// Labels stated `low` or `high` stand along the low or the high end of the axis theirs crosses,
/// whichever way that runs and wherever their own axis stands; its title stays on the axis' own
/// side. Read in PowerPoint 16.114 of columns, bars and scatter charts whose axes stand at either
/// end and run either way (`testing/powerpoint-probes/chart-drawing`, `layers` and `scatters`).
pub(crate) fn axis_sides(chart: &ChartData<'_>) -> AxisSides {
    let reversed = |axis: Option<&ChartAxis<'_>>| axis.and_then(|a| a.reverse_order) == Some(true);
    if matches!(chart.chart_type, ChartType::Pie | ChartType::Doughnut) || is_round(chart) {
        return AxisSides::default();
    }
    let bar = matches!(chart.bar_direction, Some(BarDirection::Bar));
    let (up, across) = if bar {
        (chart.category_axis.as_ref(), chart.value_axis.as_ref())
    } else {
        (chart.value_axis.as_ref(), chart.category_axis.as_ref())
    };
    // An axis stating `crosses max` stands at the far end of the axis it crosses, which a
    // reversed axis turns back to the near side: `chart-look.pptx` slide 1 (a reversed
    // category axis and a value axis crossing at max kept the value axis on the left) and
    // slide 4 (a category axis crossing at max stood along the top).
    let vertical_right = reversed(across) != crosses_at_far_end(up);
    let horizontal_top = reversed(up) != crosses_at_far_end(across);
    // The side of the labels of an axis whose crossed axis has its low end on the far side.
    let labels = |axis, low_far: bool, beside: bool| match tick_label_position(axis) {
        Some(TickLabelPosition::Low) => low_far,
        Some(TickLabelPosition::High) => !low_far,
        _ => beside,
    };
    AxisSides {
        vertical_right,
        horizontal_top,
        labels_right: labels(up, reversed(across), vertical_right),
        labels_top: labels(across, reversed(up), horizontal_top),
    }
}

/// Whether the labels of `axis` stand along a side of the plot rather than beside their axis.
pub(crate) fn labels_along_side(axis: Option<&ChartAxis<'_>>) -> bool {
    matches!(
        tick_label_position(axis),
        Some(TickLabelPosition::Low | TickLabelPosition::High)
    )
}

/// Where an axis of the second pair stands against the plot and where its labels do: on the near side of the plot,
/// the left or the foot, or on the far one, the right or the top.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SecondAxisSides {
    /// The axis line stands on the plot's far edge (unused for an axis inside the plot).
    pub line_far: bool,
    /// The labels stand on the plot's far side.
    pub labels_far: bool,
    /// How far across the plot, 0 to 1 from its left edge, the axis line stands when the
    /// axis crosses a category inside the plot or beyond the last one.
    pub inside: Option<f64>,
    /// The line stands on the plot's edge, not the first axis's labels band out from it.
    pub flush: bool,
}

impl Default for SecondAxisSides {
    fn default() -> Self {
        Self {
            line_far: true,
            labels_far: true,
            inside: None,
            flush: false,
        }
    }
}

/// Where the second pair's value axis and its labels stand.
///
/// The axis stands where it crosses its category axis: at that axis's low end for `autoZero`
/// and `min` (or no `c:crosses`), at its high end for `max`, and a `maxMin` category axis
/// turns the ends round. PowerPoint 16.114 for Mac drew a second value axis crossing `max`
/// on a `minMax` category axis on the right and on a `maxMin` one on the left, and one
/// crossing `autoZero` or `min` the other way round, whatever `c:axPos` said
/// (`testing/powerpoint-probes/axis-readings`, `side`). Its labels stand beside it
/// (`nextTo`), at the category axis's low end (`low`) or its high end (`high`): an axis whose
/// labels stand across the plot keeps its line on its own edge, and the labels take the
/// other side's room (`side-more`, `side-high`).
///
/// An axis stating `c:crossesAt` stands at the start of that category's slot along the
/// category axis, its labels beside it toward the axis's low end; a category at or before
/// the first is the low end's crossing, one after the last puts the line on the plot's far
/// edge, the labels inside the plot beside it (`side-more`, `side-at`, `side-at2`). Slots before the
/// first category push it into the plot. A chart whose category axis the model does not state
/// stands on the right.
///
/// `own` is the pair as a chart of its own, where its category axis is drawn. The axis up a scatter chart stands where
/// it would in one: at the number it crosses the other axis at (`testing/powerpoint-probes/chart-drawing`, `pairs`).
pub(crate) fn second_axis_sides<'e>(
    chart: &Chart<'_, 'e>,
    own: Option<&Chart<'_, 'e>>,
) -> Result<SecondAxisSides, RenderError> {
    if let Some(own) = own.filter(|own| own.chart_type == ChartType::Scatter) {
        let sides = axis_sides(own);
        let (across, _) = scatter_scales(own)?;
        return Ok(SecondAxisSides {
            line_far: sides.vertical_right,
            labels_far: sides.labels_right,
            inside: inside_ratio(&across, own.value_axis.as_ref()),
            flush: false,
        });
    }
    let of_pair = chart.of_pair(AxisGroup::Secondary);
    Ok(second_sides_over_categories(chart, own.unwrap_or(&of_pair)))
}

/// [`second_axis_sides`] of an axis over categories, those of `pair`.
fn second_sides_over_categories(chart: &ChartData<'_>, pair: &Chart<'_, '_>) -> SecondAxisSides {
    let (Some(axis), Some(category)) = (
        chart.secondary_value_axis.as_ref(),
        chart.secondary_category_axis.as_ref(),
    ) else {
        return SecondAxisSides::default();
    };
    let reversed = category.reverse_order == Some(true);
    // The category axis's low end stands on the right when it runs from the right.
    let low_right = reversed;
    // The axis is written for the side `c:axPos` names (the right where it states none), which
    // PowerPoint 16.114 let decide where an axis crossing at the first category or beyond the
    // last put its line and labels.
    let written_right = axis.position != Some(AxisPosition::Left);
    if let Some(at) = axis.crosses_at.filter(|a| a.is_finite()) {
        let count = pair.slots();
        let slots = if points_between_categories(pair) {
            count as f64
        } else {
            count.saturating_sub(1).max(1) as f64
        };
        let number = pair.number_at(at) + pair.empty.before as f64;
        let ratio = ((number - 1.0) / slots.max(1.0)).clamp(0.0, 1.0);
        let opposite = written_right != low_right;
        if ratio >= 1.0 && opposite {
            // The labels stand across the plot, as under `c:tickLblPos` `low` on an axis
            // crossing at the category axis's high end.
            return SecondAxisSides {
                line_far: !low_right,
                labels_far: low_right,
                inside: None,
                flush: false,
            };
        }
        if ratio > 0.0 {
            return SecondAxisSides {
                line_far: low_right,
                labels_far: low_right,
                inside: Some(if reversed { 1.0 - ratio } else { ratio }),
                flush: false,
            };
        }
        return SecondAxisSides {
            line_far: low_right,
            labels_far: low_right,
            inside: None,
            // A `minMax` axis written for the right stood on the plot's edge, its labels over
            // the first axis's.
            flush: opposite && !low_right,
        };
    }
    let line_far = reversed != (axis.crosses == Some(AxisCrosses::Max));
    let labels_far = match axis.tick_label_position {
        Some(TickLabelPosition::Low) => low_right,
        Some(TickLabelPosition::High) => !low_right,
        _ => line_far,
    };
    SecondAxisSides {
        line_far,
        labels_far,
        inside: None,
        flush: false,
    }
}
