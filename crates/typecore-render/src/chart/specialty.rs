//! Stock and surface charts.

use slideglance_draw::Item;
use typecore_model::chart::TickMark;
use typecore_text::drawn::label::Anchor;

use crate::chart::cartesian::axes::axis_lines_at;
use crate::chart::cartesian::{Parts, fitted_range, value_extent};
use crate::chart::common::axis::{
    axis_line, axis_text, unstated_line_color, unstated_line_px, value_axis_options,
    value_axis_parts,
};
use crate::chart::common::{UNSTATED_TICK_MARK, tick_lengths};
use crate::chart::context::Chart;
use crate::chart::dates::dated_chart;
use crate::chart::decor::{drop_lines, hi_low_lines, up_down_bars};
use crate::chart::marker::{MarkerLook, series_marker};
use crate::chart::paint::{plain_line, polyline, segment};
use crate::chart::scale::{Padding, axis_is_deleted, build_scale, draws_nth};
use crate::error::RenderError;

/// The most points a stock chart places per series: its first series' count, held to what a
/// category axis can lay out.
const MAX_STOCK_POINTS: usize = 100_000;

/// A stock chart in the plot `plot`.
pub(crate) fn stock_chart(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
) -> Result<Vec<Item>, RenderError> {
    stock_parts(chart, plot, Parts::ALL)
}

/// [`stock_chart`] drawing the part of the plot `parts` names.
#[allow(clippy::too_many_lines)]
pub(crate) fn stock_parts(
    chart: &Chart<'_, '_>,
    plot_rect: (f64, f64, f64, f64),
    parts: Parts,
) -> Result<Vec<Item>, RenderError> {
    let (x, y, w, h) = plot_rect;
    // A stock chart is high-low-close with three series and open-high-low-close with four.
    // Nothing below reads a series by its place: PowerPoint for Mac 16.113 joined each
    // category's highest and lowest value over every series, whichever series held them,
    // and ran the up-down bars from the first series to the last, so one rule draws both
    // forms.
    let Some(first) = chart.series.first() else {
        return Ok(Vec::new());
    };
    // A date axis lays the points out in time slots, the days without a price left empty
    // (`chart-look.pptx` slides 12 to 14).
    let point_count = first.values.len();
    let dated = dated_chart(chart);
    let dated_view = dated.as_ref().map(|d| chart.with_dates(&d.chart, &d.ticks));
    let chart = dated_view.as_ref().unwrap_or(chart);
    let slot_of = |i: usize| dated.as_ref().map_or(i, |d| d.slot(i));
    let cat_count = if chart.categories.is_empty() {
        point_count
    } else {
        chart.categories.len()
    };
    if cat_count == 0 {
        return Ok(Vec::new());
    }
    // The value axis takes the automatic range and unit a line chart takes, over every
    // series: PowerPoint for Mac 16.113 ran a high-low-close chart of 45..58 from 0 to 70 by
    // 10 and one of 1450..1580 from 1350 to 1600 by 50, and an open-high-low-close chart as
    // its high-low-close twin.
    let (min_val, max_val) = value_extent(&chart.series);
    if max_val == min_val {
        return Ok(Vec::new());
    }
    let scale = build_scale(
        chart.value_axis.as_ref(),
        min_val,
        max_val,
        fitted_range(
            chart,
            chart.value_axis.as_ref(),
            h,
            false,
            Padding::Category,
        )?,
    );
    // The axis lines and tick marks lie under the series: PowerPoint 16.114 for Mac drew a
    // stock chart's gridlines, its axis lines and tick marks, then its high-low lines, alone
    // and as the first pair's only chart in a combination, where its axis lines came after
    // the second pair's columns (`testing/powerpoint-probes/chart-plot-area`,
    // `scatter-stock`).
    let mut out = Vec::new();
    let (furniture, value_marks) = value_axis_parts(&scale, x, y, h, value_axis_options(chart, w))?;
    if parts.furniture {
        out.extend(furniture);
    }
    if parts.marks {
        out.extend(axis_lines_at(chart, plot_rect, (x, y + h))?);
        out.extend(value_marks);
    }
    let group_w = w / cat_count as f64;
    // PowerPoint for Mac 16.113 drew a stock chart's category tick marks on the slot
    // boundaries, one more than there are categories, from the plot's left edge to its
    // right, as `c:majorTickMark` states them.
    let cat_axis = chart.category_axis.as_ref();
    let mark = cat_axis.map_or(UNSTATED_TICK_MARK, |a| {
        a.major_tick_mark.unwrap_or(UNSTATED_TICK_MARK)
    });
    if parts.marks && !axis_is_deleted(cat_axis) && !matches!(mark, TickMark::None) {
        let (in_len, out_len) = tick_lengths(mark);
        let stated = chart.env.outline(cat_axis.and_then(|a| a.line))?;
        let line = axis_line(chart, stated.as_ref());
        for c in 0..=cat_count {
            let tick_x = x + c as f64 * group_w;
            out.extend(chart.env.path_item(
                segment(tick_x, y + h - in_len, tick_x, y + h + out_len)?,
                None,
                line.as_ref(),
            )?);
        }
    }
    if parts.furniture {
        let label = axis_text(chart, chart.category_axis.as_ref())?;
        let skip = chart.category_axis.as_ref().and_then(|a| a.tick_label_skip);
        for c in 0..cat_count {
            if !draws_nth(c, skip) {
                continue;
            }
            let text = chart.categories.get(c).map_or("", String::as_str);
            out.extend(chart.label(
                &label.look,
                text,
                (x + (c as f64 + 0.5) * group_w, label.below(y + h)),
                Anchor::Middle,
                None,
            )?);
        }
    }
    if !parts.series {
        return Ok(out);
    }
    // Every element below reads one placement, each category's point at the middle of its
    // slot.
    let points: Vec<Vec<(f64, f64)>> = chart
        .series
        .iter()
        .map(|s| {
            (0..point_count.min(MAX_STOCK_POINTS))
                .map(|c| {
                    let v = s.values.get(c).copied().unwrap_or(0.0);
                    (
                        x + (slot_of(c) as f64 + 0.5) * group_w,
                        y + h - scale.ratio(v) * h,
                    )
                })
                .collect()
        })
        .collect();
    // Measured in PowerPoint for Mac 16.113 on three- and four-series stock charts: the
    // high-low lines and the up-down bars are drawn only where `c:hiLowLines` and
    // `c:upDownBars` state them, and the chart draws no close tick of its own.
    if let Some(lines) = &chart.drop_lines {
        out.extend(drop_lines(
            chart,
            lines,
            &points[points.len() - 1..],
            y + h,
        )?);
    }
    if let Some(lines) = &chart.hi_low_lines {
        out.extend(hi_low_lines(
            chart,
            lines,
            &points,
            unstated_line_color(chart),
            unstated_line_px(chart),
        )?);
    }
    // The bars cover the hi-low lines: PowerPoint wrote each category's line first and its
    // bar over it, so a line shows only above and below its bar.
    if let Some(bars) = &chart.up_down_bars {
        out.extend(up_down_bars(
            chart,
            bars,
            &points,
            group_w,
            unstated_line_color(chart),
            unstated_line_px(chart),
        )?);
    }
    // A series' own line joins its points unless `a:ln` hides it, which a stock chart's
    // series state as a rule; PowerPoint drew a series with no `c:spPr` 2.25 pt wide in the
    // series' colour.
    for (s_idx, (s, pts)) in chart.series.iter().zip(&points).enumerate() {
        if chart.line_hidden(s) || pts.len() < 2 {
            continue;
        }
        let line = plain_line(chart.series_line_color(s)?, chart.series_line_px(s));
        if let Some(path) = polyline(pts)? {
            let drawn = chart.env.path_item(path, None, Some(&line))?;
            out.extend(
                chart
                    .env
                    .mark(s_idx, None, "", drawn.into_iter().collect())?,
            );
        }
    }
    // A series stating no symbol takes a line chart's automatic markers: PowerPoint 16.113
    // for Mac drew a four-series stock chart whose series state no `c:marker` with a
    // diamond, a square, a triangle and an x, 6.72 pt across on 2.25 pt lines.
    for (s_idx, (s, pts)) in chart.series.iter().zip(&points).enumerate() {
        let look = MarkerLook::of(chart, s_idx, s);
        for (c, (px, py)) in pts.iter().enumerate() {
            let marker = series_marker(chart, s.marker.as_ref(), &look, None, (*px, *py), None)?;
            out.extend(chart.env.mark(s_idx, Some(c), "", marker)?);
        }
    }
    Ok(out)
}
