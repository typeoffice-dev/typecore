//! A cartesian plot's axis lines and labels, and where its axes stand.

use typecore_draw::Item;
use typecore_model::chart::{BarDirection, ChartAxis, ChartData, ChartType, TickLabelPosition};

use super::OfAxes;
use super::axis_lines::{in_drawing_order, marked_line};
use super::names::across_stand;
use super::points::points_between_categories;
use super::scatter::scatter_scales;
use crate::chart::combo::{crossed_pair, pair_scale};
use crate::chart::common::axis::{
    Across, LabelsUp, ValueAxisLabelOptions, axis_label_options, value_axis_grid,
    value_axis_labels, value_axis_marks, value_axis_options,
};
use crate::chart::context::Chart;
use crate::chart::layout::sides::axis_sides;
use crate::chart::scale::{
    AxisScale, axis_is_deleted, baseline_ratio, crosses_at_far_end, inside_ratio, stands_between,
};
use crate::error::RenderError;

/// Whether a chart draws its bars across the plot, its category axis up the side.
pub(crate) fn horizontal_bars(chart: &ChartData<'_>) -> bool {
    chart.bar_direction == Some(BarDirection::Bar)
}

/// Whether a category axis draws its labels at all.
pub(crate) fn category_labels_drawn(axis: Option<&ChartAxis<'_>>) -> bool {
    !axis_is_deleted(axis)
        && axis.and_then(|a| a.tick_label_position) != Some(TickLabelPosition::None)
}

/// How the value axis of a column, line or area chart is drawn over the plot at `(x, y, w, h)`: on its right
/// when [`axis_sides`] stands the axis there, or of a horizontal bar chart along the bottom or the top, as far
/// out of it as the chart says ([`Chart::outside`]).
pub(crate) fn sided_value_axis<'o, 'd, 'e>(
    chart: &'o Chart<'d, 'e>,
    (x, y, w, h): (f64, f64, f64, f64),
) -> ValueAxisLabelOptions<'o, 'd, 'e> {
    let mut options = value_axis_options(chart, w);
    let (axis, sides) = (chart.value_axis.as_ref(), axis_sides(chart));
    if horizontal_bars(chart) {
        let out = chart.outside.value;
        let line_y = if sides.horizontal_top {
            y - out.line
        } else {
            y + h + out.line
        };
        options.gridlines = axis.is_some_and(|a| a.major_gridlines);
        options.across = Some(Across {
            line_y,
            over: sides.horizontal_top,
            labels: across_stand(axis, sides, (y, h), line_y, out),
        });
    } else {
        options.right = sides.vertical_right;
        options.labels = LabelsUp::of(axis, sides);
        options.line_x = value_axis_inside(chart).map(|ratio| x + ratio * w);
    }
    options
}

/// Whether the category axis of a chart runs `maxMin`.
pub(crate) fn category_reversed(chart: &ChartData<'_>) -> bool {
    chart.category_axis.as_ref().and_then(|a| a.reverse_order) == Some(true)
}

/// How far along the value axis, from its low end (0 to 1), the category axis stands when
/// it crosses away from the plot's edge: at `autoZero` over values on both sides of zero, or
/// at a stated `crossesAt` above the low end. `None` for an axis on the low edge, for one at
/// a far edge [`axis_sides`] already stands it on, and for one with outer category levels.
///
/// Measured in PowerPoint 16.113 for Mac on `chart-look.pptx` slide 3 (a category axis
/// stating `crossesAt 10` over 0 to 30 stood a third of the way up) and on
/// `chart-series.pptx` slide 12 (a value axis running -5 to 30 stood the category axis at
/// zero the same way); 16.114 stood it so over a data table and in a chart of several too
/// (`testing/powerpoint-probes/chart-drawing`, `layers`).
pub(crate) fn category_axis_inside(chart: &ChartData<'_>, scale: &AxisScale) -> Option<f64> {
    let axis = chart.category_axis.as_ref();
    if !chart.category_levels.is_empty() || axis_is_deleted(axis) {
        return None;
    }
    inside_ratio(scale, axis)
}

/// How far along the category axis, from its start (0 to 1), the value axis of a column,
/// line or area chart stands when it states `crossesAt` a category inside the plot: the
/// start of that category's slot under `between`, its tick under `midCat`, past the slots left
/// empty before the first. `None` for an axis on the plot's edge, and for one over a data table
/// or beside outer category levels (`chart-cross.pptx` slides 15 to 21, `chart-look.pptx`
/// slide 2; the empty slots `testing/powerpoint-probes/chart-drawing`, `layers`).
pub(crate) fn value_axis_inside(chart: &Chart<'_, '_>) -> Option<f64> {
    if chart.data_table.is_some()
        || !chart.category_levels.is_empty()
        || !(chart.is_combo || over_categories(chart))
        || horizontal_bars(chart)
        || axis_is_deleted(chart.value_axis.as_ref())
    {
        return None;
    }
    let at = chart.value_axis.as_ref()?.crosses_at?;
    if !at.is_finite() || chart.slots() == 0 {
        return None;
    }
    let ratio = category_share(chart, at);
    (ratio > 0.0005).then_some(ratio)
}

/// How far along the plot, 0 to 1, an axis crossing the category axis at the category `at` (1 the
/// first), of a date axis at the day `at`, stands: the start of that category's slot under `between`, its tick
/// under `midCat`. A category beyond the last puts it on the plot's far edge, its labels inside the plot beside it.
pub(crate) fn category_share(chart: &Chart<'_, '_>, at: f64) -> f64 {
    let count = chart.slots();
    let slots = if points_between_categories(chart) {
        count
    } else {
        count.saturating_sub(1)
    };
    let number = chart.number_at(at) + chart.empty.before as f64;
    let share = ((number - 1.0) / slots.max(1) as f64).clamp(0.0, 1.0);
    if category_reversed(chart) {
        1.0 - share
    } else {
        share
    }
}

/// Whether the category axis of `chart` stands inside its plot ([`category_axis_inside`]), for the layout
/// that reserves the room of the axis's labels before the plot is drawn.
pub(crate) fn category_axis_inside_in(chart: &Chart<'_, '_>) -> Result<bool, RenderError> {
    let horizontal = horizontal_bars(chart);
    let held = chart.is_combo || over_categories(chart);
    if !held || chart.slots() == 0 || chart.series.is_empty() {
        return Ok(false);
    }
    let scale = pair_scale(chart, crossed_pair(chart), horizontal)?;
    Ok(scale.is_some_and(|scale| category_axis_inside(chart, &scale).is_some()))
}

/// The chart kinds whose category axis draws through [`sided_axis_lines`](super::axis_lines::sided_axis_lines).
fn over_categories(chart: &ChartData<'_>) -> bool {
    matches!(
        chart.chart_type,
        ChartType::Bar | ChartType::Line | ChartType::Area | ChartType::Stock
    )
}

/// The two value axes of a scatter or bubble chart, crossing where [`value_axes_cross`] puts them. PowerPoint
/// for Mac 16.113 labels the one across as it labels the one up, by the automatic range and unit over the
/// plot's width: a scatter chart of x 1..4 ran 0 to 4.5 by 0.5.
pub(crate) struct ValueAxes<'o, 'd, 'e> {
    chart: &'o Chart<'d, 'e>,
    plot: (f64, f64, f64, f64),
    cross: (f64, f64),
    up: (&'o AxisScale, ValueAxisLabelOptions<'o, 'd, 'e>),
    across: (&'o AxisScale, ValueAxisLabelOptions<'o, 'd, 'e>),
}

impl<'o, 'd, 'e> ValueAxes<'o, 'd, 'e> {
    /// Those of `chart` over `plot`, the one across of `x_scale` and the one up of `y_scale`.
    pub(crate) fn of(
        chart: &'o Chart<'d, 'e>,
        x_scale: &'o AxisScale,
        y_scale: &'o AxisScale,
        plot: (f64, f64, f64, f64),
    ) -> Self {
        let (_, y, w, h) = plot;
        let mut cross = value_axes_cross(chart, x_scale, y_scale, plot);
        let (sides, out) = (axis_sides(chart), chart.outside.category);
        if inside_ratio(y_scale, chart.category_axis.as_ref()).is_none() {
            cross.1 += if sides.horizontal_top {
                -out.line
            } else {
                out.line
            };
        }
        let mut up = value_axis_options(chart, w);
        up.line_x = Some(cross.0);
        up.right = sides.vertical_right;
        up.labels = LabelsUp::of(chart.value_axis.as_ref(), sides);
        let axis = chart.data.category_axis.as_ref();
        let mut across = axis_label_options(chart, axis, w);
        across.gridlines = axis.is_some_and(|a| a.major_gridlines);
        across.across = Some(Across {
            line_y: cross.1,
            over: sides.horizontal_top,
            labels: across_stand(axis, sides, (y, h), cross.1, out),
        });
        Self {
            chart,
            plot,
            cross,
            up: (y_scale, up),
            across: (x_scale, across),
        }
    }

    /// The gridlines of `axes`, those of the axis up the plot, then of the one across, with the border of the plot
    /// area over them.
    pub(crate) fn grid(&self, axes: OfAxes) -> Result<Vec<Item>, RenderError> {
        let (x, y, _, h) = self.plot;
        let mut out = Vec::new();
        if axes.value() {
            out.extend(value_axis_grid(self.up.0, (x, y, h), self.up.1)?);
        }
        if axes.category() {
            out.extend(value_axis_grid(self.across.0, (x, y, h), self.across.1)?);
        }
        Ok(self.chart.bordered(out))
    }

    /// The lines of `axes` with their tick marks.
    pub(crate) fn lines(&self, axes: OfAxes) -> Result<Vec<Item>, RenderError> {
        let ((x, y, w, h), (line_x, line_y)) = (self.plot, self.cross);
        let (chart, mut up, mut across) = (self.chart, Vec::new(), Vec::new());
        if axes.value() {
            let marks = value_axis_marks(self.up.0, (x, y, h), self.up.1)?;
            let ends = [(line_x, y), (line_x, y + h)];
            up.extend(marked_line(chart, chart.value_axis.as_ref(), ends, marks)?);
        }
        if axes.category() {
            let marks = value_axis_marks(self.across.0, (x, y, h), self.across.1)?;
            let ends = [(x, line_y), (x + w, line_y)];
            across.extend(marked_line(
                chart,
                chart.category_axis.as_ref(),
                ends,
                marks,
            )?);
        }
        Ok(in_drawing_order(chart, up, across).concat())
    }

    /// The labels of `axes`.
    pub(crate) fn labels(&self, axes: OfAxes) -> Result<Vec<Item>, RenderError> {
        let (x, y, _, h) = self.plot;
        let (mut up, mut across) = (Vec::new(), Vec::new());
        if axes.value() {
            up.extend(value_axis_labels(self.up.0, (x, y, h), self.up.1)?);
        }
        if axes.category() {
            across.extend(value_axis_labels(self.across.0, (x, y, h), self.across.1)?);
        }
        Ok(in_drawing_order(self.chart, up, across).concat())
    }
}

/// Where the axes of a scatter or bubble chart cross, px: the y axis at the x value its own
/// crossing names, the x axis at the y value its own crossing names, each clamped into the
/// plot (`chart-look.pptx` slides 5 and 6). With data on both sides of zero PowerPoint for
/// Mac 16.113 stood both axes at zero.
pub(crate) fn value_axes_cross(
    chart: &ChartData<'_>,
    x_scale: &AxisScale,
    y_scale: &AxisScale,
    (x, y, w, h): (f64, f64, f64, f64),
) -> (f64, f64) {
    (
        x + baseline_ratio(x_scale, chart.value_axis.as_ref()) * w,
        y + h - baseline_ratio(y_scale, chart.category_axis.as_ref()) * h,
    )
}

/// Which of the two axes of a scatter or bubble chart stand inside the plot rather than on one of its edges,
/// `(y axis, x axis)`.
///
/// An axis stands at the value of the axis it crosses that it states, or at zero, clamped into it, and
/// its labels keep to that axis's low side: inside the plot when the value is above the axis's low
/// end, where no band of the frame is theirs (`chart-look.pptx` slides 5 and 6;
/// `testing/powerpoint-probes/chart-drawing`, `scatters`, with numbers on both sides of zero).
pub(crate) fn scatter_axes_inside(chart: &Chart<'_, '_>) -> Result<(bool, bool), RenderError> {
    let (x_scale, y_scale) = scatter_scales(chart)?;
    let inside = |axis: Option<&ChartAxis<'_>>, crossed| inside_ratio(crossed, axis).is_some();
    Ok((
        inside(chart.value_axis.as_ref(), &x_scale),
        inside(chart.category_axis.as_ref(), &y_scale),
    ))
}

/// The room of `band` px that the labels of a scatter chart's axis across take over the plot where it states
/// that it stands at the far end of the other, whose labels reach `foot` px down the room.
///
/// One stating `c:crossBetween val="between"` is drawn on the plot's top, but its labels are given the
/// room they would need half a unit under it: PowerPoint 16.114 stood an 18 pt plot that ran from -15 to
/// 15 at 35.01 pt in place of 39.89 at the full band, the same under a title, and one from 0 to 35 at 35.71
/// (`testing/powerpoint-probes/chart-drawing`, `scatters`, at 10, 18 and 28 pt).
pub(crate) fn band_at_far_end(
    chart: &Chart<'_, '_>,
    (band, foot): (f64, f64),
) -> Result<f64, RenderError> {
    let axis = chart.category_axis.as_ref();
    let (_, up) = scatter_scales(chart)?;
    if !crosses_at_far_end(axis) || !stands_between(&up, axis) {
        return Ok(band);
    }
    let share = 0.5 / (up.max - up.min);
    Ok(if share < 1.0 {
        ((band - share * foot) / (1.0 - share)).max(0.0)
    } else {
        0.0
    })
}
