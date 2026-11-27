//! Where a category series' points stand, for the lines, areas and trendlines drawn
//! through them.

use typecore_model::chart::{ChartData, ChartType, CrossBetween};

use super::grid::PlotScale;
use crate::chart::common::values::resolved_values;
use crate::chart::snap;

/// A category series' values as the points its trendlines are fitted to: category numbers
/// from 1 against the values. On a date axis the number is the point's slot's.
pub(crate) fn category_points(values: &[f64], slot_of: &dyn Fn(usize) -> usize) -> Vec<(f64, f64)> {
    values
        .iter()
        .enumerate()
        .map(|(i, v)| ((slot_of(i) + 1) as f64, *v))
        .collect()
}

/// The pixel positions of each series' points in the plot `(x, y, w, h)`, used by the lines
/// and bars a chart draws between them.
pub(crate) fn plotted_points(
    chart: &ChartData<'_>,
    plot: &PlotScale,
    slot_of: &dyn Fn(usize) -> usize,
    divisor: f64,
    (x, y, w, h): (f64, f64, f64, f64),
) -> Vec<Vec<(f64, f64)>> {
    chart
        .series
        .iter()
        .enumerate()
        .map(|(s_idx, s)| {
            resolved_values(&s.values, chart.display_blanks_as)
                .iter()
                .enumerate()
                .filter_map(|(i, slot)| {
                    let value = (*slot)?;
                    let (_, top) = plot.segment(s_idx, i, value);
                    Some((
                        point_x(
                            x + (slot_of(i) as f64 / divisor) * w,
                            slot_of(i),
                            divisor,
                            x,
                            w,
                        ),
                        y + h - plot.scale.ratio(top) * h,
                    ))
                })
                .collect()
        })
        .collect()
}

/// The x of a line's or an area's point at category slot `slot`, `raw` before the grid
/// ([`snap`]): the first and the last point keep their exact place and the points between
/// them stand on the grid. `last` is the last slot's number and `(x, w)` the span the points
/// run over.
pub(crate) fn point_x(raw: f64, slot: usize, last: f64, x: f64, w: f64) -> f64 {
    if slot == 0 || slot as f64 >= last {
        return raw;
    }
    snap::along_x(raw, x.min(x + w), x.max(x + w))
}

/// Whether a chart puts each category's points in the middle of its slot rather than on its
/// tick.
///
/// `c:crossBetween val="between"` on the value axis puts them mid-category and `midCat` on
/// the ticks. An axis stating neither puts an area chart's on the ticks and every other
/// chart's mid-category: PowerPoint for Mac 16.113 drew four-category line and column charts
/// whose value axis stated no `c:crossBetween` with their points and clusters at the eighths
/// 1, 3, 5 and 7 of the plot, and area charts of one and two series with none from edge to
/// edge, the plot narrowed as under `midCat`.
pub(crate) fn points_between_categories(chart: &ChartData<'_>) -> bool {
    match chart.value_axis.as_ref().and_then(|a| a.cross_between) {
        Some(cross) => cross != CrossBetween::MidCat,
        None => chart.chart_type != ChartType::Area,
    }
}
