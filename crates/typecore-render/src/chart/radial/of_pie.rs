//! Pie-of-pie and bar-of-pie charts: a pie whose last points are split off into a second
//! pie or a stacked bar beside it.

use std::f64::consts::PI;

use typecore_draw::Item;
use typecore_model::chart::{ChartData, OfPieSplitType, OfPieType};

use super::wedge;
use crate::chart::common::axis::{unstated_line_color, unstated_line_px};
use crate::chart::common::blanks::total;
use crate::chart::common::colors::pie_slice_color;
use crate::chart::context::Chart;
use crate::chart::paint::{line_or, rect_path, segment};
use crate::chart::scale::Rect;
use crate::error::RenderError;

/// Where an of-pie chart's two plots sit inside the plot area.
///
/// Measured in PowerPoint 16.113 for Mac on pie-of-pie and bar-of-pie charts with
/// `gapWidth` 50, 100 and 200 and `secondPieSize` 50 and 75: the first pie is as wide as
/// fits, `d` across; a second pie is `secondPieSize` percent of `d` across and stands
/// `gapWidth / 200 x d` off; a bar is `secondPieSize` percent of `d` tall, half that wide,
/// and stands `gapWidth / 400 x d` off. The pair is centred in the plot area both ways.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct OfPieGeometry {
    /// The first pie's centre and radius.
    pub cx: f64,
    pub cy: f64,
    pub radius: f64,
    /// The second plot's left edge.
    pub second_x: f64,
    /// The second plot's width and height: a pie's diameter twice, or the bar's box.
    pub second_w: f64,
    pub second_h: f64,
}

/// The geometry of an of-pie chart in the plot `(x, y, w, h)`.
pub(crate) fn of_pie_geometry(
    chart: &ChartData<'_>,
    (x, y, w, h): (f64, f64, f64, f64),
) -> OfPieGeometry {
    let size = chart.second_pie_size.unwrap_or(75.0) / 100.0;
    let gap = chart.gap_width.unwrap_or(100.0) / 100.0;
    let bar = chart.of_pie_type == Some(OfPieType::Bar);
    let (second_w, gap) = if bar {
        (size / 2.0, gap / 4.0)
    } else {
        (size, gap / 2.0)
    };
    let span = 1.0 + second_w + gap;
    let diameter = h.min(w / span).max(0.0);
    let left = x + (w - diameter * span) / 2.0;
    OfPieGeometry {
        cx: left + diameter / 2.0,
        cy: y + h / 2.0,
        radius: diameter / 2.0,
        second_x: left + diameter * (1.0 + gap),
        second_w: diameter * second_w,
        second_h: diameter * size,
    }
}

/// The point where the line from `from` touches the circle at `(cx, cy)` of `radius`, on
/// the side `upper` names.
fn tangent_point(from: (f64, f64), cx: f64, cy: f64, radius: f64, upper: bool) -> (f64, f64) {
    let (dx, dy) = (from.0 - cx, from.1 - cy);
    let length = libm::hypot(dx, dy);
    if length <= radius {
        return (cx, if upper { cy - radius } else { cy + radius });
    }
    let toward = libm::atan2(dy, dx);
    let turn = libm::acos(radius / length);
    let [a, b] = [toward - turn, toward + turn].map(|angle| {
        (
            cx + radius * libm::cos(angle),
            cy + radius * libm::sin(angle),
        )
    });
    // The upper touch point is the one higher on the page.
    if (a.1 <= b.1) == upper { a } else { b }
}

/// One point of a pie: its index and its value.
type PiePoint = (usize, f64);

/// Which of an of-pie chart's points `values` go in its second plot, by point index, as
/// `c:splitType` and `c:splitPos` decide.
///
/// Read from `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slides 1 to 6: `pos` moves
/// the last `splitPos` points, `val` the points whose value is below `splitPos`, `percent`
/// the points below `splitPos` per cent of the total, and `cust` the points
/// `c:secondPiePt` lists. A chart stating no `splitPos` under `pos`, or no split at all,
/// moves the last third of its points, rounded up: two of four (slide 27), three of seven
/// (slides 5 and 6) and four of twelve (slide 28).
pub(crate) fn of_pie_split(chart: &ChartData<'_>, values: &[f64]) -> Vec<bool> {
    let count = values.len();
    let split_type = chart.split_type.unwrap_or(OfPieSplitType::Position);
    match split_type {
        OfPieSplitType::Custom => {
            // One pass over the listed points, each one past the last point ignored,
            // rather than a search of the list per point.
            let mut moved = vec![false; count];
            for &i in &chart.custom_split {
                if let Some(slot) = usize::try_from(i).ok().and_then(|i| moved.get_mut(i)) {
                    *slot = true;
                }
            }
            moved
        }
        OfPieSplitType::Value => {
            let limit = chart.split_pos.unwrap_or(0.0);
            values.iter().map(|v| *v < limit).collect()
        }
        OfPieSplitType::Percent => {
            let total = total(values);
            let limit = chart.split_pos.unwrap_or(0.0);
            values
                .iter()
                .map(|v| total > 0.0 && v / total * 100.0 < limit)
                .collect()
        }
        OfPieSplitType::Position | OfPieSplitType::Auto => {
            let moved = chart
                .split_pos
                .filter(|p| p.is_finite() && *p >= 0.0)
                // Rounded and capped at the point count, so the cast keeps it.
                .map_or(count.div_ceil(3), |p| p.round().min(count as f64) as usize);
            let first = count.saturating_sub(moved);
            (0..count).map(|i| i >= first).collect()
        }
    }
}

/// An of-pie chart in the plot `plot`.
#[allow(clippy::too_many_lines)]
pub(crate) fn of_pie_chart(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let series = match chart.series.first() {
        Some(s) if !s.values.is_empty() => s,
        _ => return Ok(Vec::new()),
    };
    let total = total(&series.values);
    if total == 0.0 {
        return Ok(Vec::new());
    }
    let in_second = of_pie_split(chart, &series.values);
    let (secondary, primary): (Vec<PiePoint>, Vec<PiePoint>) = series
        .values
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, value)| !value.is_nan())
        .partition(|(i, _)| in_second.get(*i).copied().unwrap_or(false));
    let secondary_total: f64 = secondary.iter().map(|(_, v)| v).sum();
    let g = of_pie_geometry(chart, plot);
    let is_bar_of_pie = chart.of_pie_type == Some(OfPieType::Bar);

    // Both pies start their first slice half the "other" slice's angle clockwise from three
    // o'clock, so the other slice in the first pie is centred on the side facing the second
    // plot (measured in the same PowerPoint export as [`of_pie_geometry`]: a 54.8 percent
    // other slice spanned -98.7 to 98.7 degrees, and the second pie's first slice began at
    // 98.7 degrees).
    let other_sweep = (secondary_total / total) * 2.0 * PI;
    let start = other_sweep / 2.0;
    let mut out = Vec::new();
    let mut angle = start;
    for &(i, val) in &primary {
        let sweep = (val / total) * 2.0 * PI;
        let fill = chart.point_fill(series, i as u32, pie_slice_color(i, chart))?;
        let slice = chart.env.path_item(
            wedge(g.cx, g.cy, g.radius, angle, sweep)?,
            Some(&fill),
            None,
        )?;
        out.extend(
            chart
                .env
                .mark(0, Some(i), "", slice.into_iter().collect())?,
        );
        angle += sweep;
    }
    if secondary_total > 0.0 {
        // The other slice takes the colour of the point after the last one: PowerPoint drew
        // it in accent 5 behind four points.
        let rest = series.values.len();
        let fill = chart.point_fill(series, rest as u32, pie_slice_color(rest, chart))?;
        let other = chart.env.path_item(
            wedge(g.cx, g.cy, g.radius, angle, other_sweep)?,
            Some(&fill),
            None,
        )?;
        // The other slice is the chart's background in a build: PowerPoint 16.114 drew it at
        // the background step of a pie of pie built by category
        // (`testing/vrt/cases/playback-graphics`).
        out.extend(other);
    }
    let second_cx = g.second_x + g.second_w / 2.0;
    let second_r = g.second_w / 2.0;
    if is_bar_of_pie {
        let mut bar_y = g.cy - g.second_h / 2.0;
        for &(i, val) in &secondary {
            let bar_h = if secondary_total > 0.0 {
                (val / secondary_total) * g.second_h
            } else {
                0.0
            };
            let fill = chart.point_fill(series, i as u32, pie_slice_color(i, chart))?;
            let bar = chart.env.path_item(
                rect_path(Rect::new(g.second_x, bar_y, g.second_w, bar_h))?,
                Some(&fill),
                None,
            )?;
            out.extend(chart.env.mark(0, Some(i), "", bar.into_iter().collect())?);
            bar_y += bar_h;
        }
    } else if secondary_total > 0.0 {
        let mut angle = start;
        for &(i, val) in &secondary {
            let sweep = (val / secondary_total) * 2.0 * PI;
            let fill = chart.point_fill(series, i as u32, pie_slice_color(i, chart))?;
            let slice = chart.env.path_item(
                wedge(second_cx, g.cy, second_r, angle, sweep)?,
                Some(&fill),
                None,
            )?;
            out.extend(
                chart
                    .env
                    .mark(0, Some(i), "", slice.into_iter().collect())?,
            );
            angle += sweep;
        }
    }

    // `c:serLines` joins the other slice to the second plot, under both: from each of the
    // other slice's two corners on the first pie's rim to the bar's corner on that side, or
    // along the line from the corner that touches the second pie
    // (`SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slides 1 to 6 and 27 to 30, where
    // the pies' white edges cover the last pixels of each line before it meets the second
    // pie). A chart stating no `c:serLines` draws none.
    if let Some(lines) = chart.series_lines.as_ref() {
        let stated = chart.env.outline(lines.line)?;
        let line = line_or(
            stated.as_ref(),
            unstated_line_color(chart),
            unstated_line_px(chart),
        );
        let corner = |angle: f64| {
            (
                g.cx + g.radius * libm::cos(angle),
                g.cy + g.radius * libm::sin(angle),
            )
        };
        let (upper, lower) = (corner(-start), corner(start));
        let pairs = if is_bar_of_pie {
            [
                (upper, (g.second_x, g.cy - g.second_h / 2.0)),
                (lower, (g.second_x, g.cy + g.second_h / 2.0)),
            ]
        } else {
            [
                (upper, tangent_point(upper, second_cx, g.cy, second_r, true)),
                (
                    lower,
                    tangent_point(lower, second_cx, g.cy, second_r, false),
                ),
            ]
        };
        let mut drawn = Vec::new();
        for (a, b) in pairs {
            drawn.extend(
                chart
                    .env
                    .path_item(segment(a.0, a.1, b.0, b.1)?, None, line.as_ref())?,
            );
        }
        drawn.extend(out);
        return Ok(drawn);
    }
    Ok(out)
}
