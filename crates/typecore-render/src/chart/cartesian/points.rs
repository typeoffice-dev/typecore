//! Where a category series' points stand, for the lines, areas and trendlines drawn
//! through them.

use typecore_model::chart::{ChartData, ChartSeries, ChartType, CrossBetween};

use super::grid::PlotScale;
use crate::chart::combo::kind_of;
use crate::chart::common::blanks::held;
use crate::chart::common::values::bar_slots;
use crate::chart::snap;

/// A category series' values as the points its trendlines are fitted to: category numbers
/// from 1 against the values. On a date axis the number is that of the point's slot.
pub(crate) fn category_points(
    values: &[f64],
    category_of: &dyn Fn(usize) -> usize,
) -> Vec<(f64, f64)> {
    values
        .iter()
        .enumerate()
        .map(|(i, v)| ((category_of(i) + 1) as f64, *v))
        .collect()
}

/// Where the points of the series numbered `index` stand along the categories, the first of which is 1, a
/// blank not a number: in the middle of their category, and the columns of a column chart each in its own
/// middle, beside those of the series in the same chart of a combination.
pub(crate) fn numbers_along(
    chart: &ChartData<'_>,
    index: usize,
    category_of: &dyn Fn(usize) -> usize,
) -> Vec<f64> {
    let Some(series) = chart.series.get(index) else {
        return Vec::new();
    };
    let own = kind_of(chart, series);
    let within = if own.0 == ChartType::Bar {
        let beside = |held: &[ChartSeries<'_>]| {
            let of_own = held.iter().filter(|s| kind_of(chart, s) == own);
            of_own.count()
        };
        let mut stated = chart.sub_charts.iter();
        let stated = stated.find(|c| (c.chart_type, c.axis_group) == own);
        let (gap, overlap) = stated.map_or((chart.gap_width, chart.overlap), |c| {
            (c.gap_width, c.overlap)
        });
        let slots = bar_slots(1.0, beside(&chart.series), gap, overlap);
        slots.offset + beside(&chart.series[..index]) as f64 * slots.step + slots.size / 2.0
    } else {
        0.5
    };
    let number = |(i, value): (usize, &f64)| {
        if value.is_finite() {
            category_of(i) as f64 + 0.5 + within
        } else {
            f64::NAN
        }
    };
    series.values.iter().enumerate().map(number).collect()
}

/// The pixel positions of each series' points in the plot `(x, y, w, h)`, `None` where a series
/// has none, used by the lines and bars a chart draws between them. The first and the last category stand in
/// the slots `ends` ([`point_x`]).
pub(crate) fn plotted_points(
    chart: &ChartData<'_>,
    plot: &PlotScale,
    slot_of: &dyn Fn(usize) -> usize,
    (divisor, ends): (f64, (usize, usize)),
    (x, y, w, h): (f64, f64, f64, f64),
) -> Vec<Vec<Option<(f64, f64)>>> {
    chart
        .series
        .iter()
        .enumerate()
        .map(|(s_idx, s)| {
            held(&s.values)
                .iter()
                .enumerate()
                .map(|(i, slot)| {
                    let value = (*slot)?;
                    let (_, top) = plot.segment(s_idx, i, value);
                    Some((
                        point_x(
                            x + (slot_of(i) as f64 / divisor) * w,
                            slot_of(i),
                            ends,
                            (x, w),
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
/// them stand on the grid. They are those of the slots `first` and `last`, and `(x, w)` is the span the
/// points of all slots run over.
pub(crate) fn point_x(
    raw: f64,
    slot: usize,
    (first, last): (usize, usize),
    (x, w): (f64, f64),
) -> f64 {
    if slot <= first || slot >= last {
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
