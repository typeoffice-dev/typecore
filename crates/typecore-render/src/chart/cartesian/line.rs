//! Line charts: each series' line through its points, its markers, error bars, labels and
//! trendlines, and the drop lines, high-low lines and up-down bars between the series.

use slideglance_draw::{Item, Path, PathBuilder};

use super::axes::{
    across_label_y, category_axis_inside, category_labels_drawn, category_reversed, fitted_labels,
    level_labels, sided_axis_lines, sided_value_labels, sided_value_marks,
};
use super::grid::{CategoryGrid, PlotScale, category_tick_marks_at, error_bars, plot_scale};
use super::points::{category_points, plotted_points, point_x, points_between_categories};
use super::{Parts, category_count, category_label, forecast_categories};
use crate::chart::common::axis::{axis_text, unstated_line_color, unstated_line_px};
use crate::chart::common::bars::{ShadowPiece, clipped_to};
use crate::chart::common::colors::{point_color, varies_by_point};
use crate::chart::common::labels::{hidden_over_max, resolve_series_data_labels};
use crate::chart::common::smooth::{line_box, line_is_smooth, smooth_path, smooth_path_segments};
use crate::chart::common::values::resolved_values;
use crate::chart::context::Chart;
use crate::chart::dates::dated_chart;
use crate::chart::decor::{drop_lines, hi_low_lines, up_down_bars};
use crate::chart::label_place::Host;
use crate::chart::levels::draws_level_rows;
use crate::chart::marker::{MarkerLook, label_clearance, series_marker};
use crate::chart::paint::{plain_line, polyline};
use crate::chart::scale::{Rect, baseline_ratio, draws_nth};
use crate::chart::trendline::trendlines;
use crate::error::RenderError;

/// A line chart in the plot `(x, y, w, h)` of a frame `frame` px.
pub(crate) fn line_chart(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    line_parts(chart, plot, frame, Parts::ALL)
}

/// The span the points of a plot `(x, w)` over `cat_count` categories run over, and the
/// divisor each category's position is a share of: every position is
/// `x + i / divisor * w`, so a plot whose points sit mid-category is the same formula over
/// a span narrowed by half a category at each end, and a category axis running `maxMin` is
/// the same formula run from the right.
pub(crate) fn point_span(
    chart: &Chart<'_, '_>,
    x: f64,
    w: f64,
    cat_count: usize,
) -> (f64, f64, f64) {
    let divisor = if cat_count > 1 {
        (cat_count - 1) as f64
    } else {
        1.0
    };
    let (x, w) = if points_between_categories(chart) {
        let half = w / cat_count as f64 / 2.0;
        if cat_count > 1 {
            (x + half, w - 2.0 * half)
        } else {
            (x + half, w)
        }
    } else {
        (x, w)
    };
    let (x, w) = if category_reversed(chart) {
        (x + w, -w)
    } else {
        (x, w)
    };
    (x, w, divisor)
}

/// A line or area chart's axis lines and category tick marks.
pub(crate) fn category_axis_marks(
    chart: &Chart<'_, '_>,
    plot: &PlotScale,
    plot_rect: (f64, f64, f64, f64),
    cat_count: usize,
) -> Result<Vec<Item>, RenderError> {
    let inside = category_axis_inside(chart, &plot.scale);
    let mut out = sided_axis_lines(chart, plot_rect, inside)?;
    out.extend(sided_value_marks(chart, &plot.scale, plot_rect)?);
    if !draws_level_rows(chart) {
        out.extend(category_tick_marks_at(
            chart, plot_rect, cat_count, false, inside,
        )?);
    }
    Ok(out)
}

/// A line or area chart's gridlines, value labels and levels.
pub(crate) fn category_grid_and_value_labels(
    chart: &Chart<'_, '_>,
    plot: &PlotScale,
    plot_rect: (f64, f64, f64, f64),
    cat_count: usize,
) -> Result<Vec<Item>, RenderError> {
    let w = plot_rect.2;
    let mut out = CategoryGrid::of(chart, w, cat_count).items(chart, plot_rect, false)?;
    out.extend(sided_value_labels(chart, &plot.scale, plot_rect)?);
    out.extend(level_labels(
        chart,
        plot_rect,
        cat_count,
        category_reversed(chart),
    )?);
    Ok(out)
}

/// The furniture of a line chart: its gridlines, value labels and levels
/// ([`category_grid_and_value_labels`]) and its category labels at the points' positions.
fn category_furniture(
    chart: &Chart<'_, '_>,
    plot: &PlotScale,
    plot_rect: (f64, f64, f64, f64),
    cat_count: usize,
) -> Result<Vec<Item>, RenderError> {
    let (x, y, w, h) = plot_rect;
    let inside = category_axis_inside(chart, &plot.scale);
    let line_y = inside.map(|ratio| y + h - ratio * h);
    let mut out = category_grid_and_value_labels(chart, plot, plot_rect, cat_count)?;
    if category_labels_drawn(chart.category_axis.as_ref()) {
        let (px, pw, divisor) = point_span(chart, x, w, cat_count);
        let skip = chart.category_axis.as_ref().and_then(|a| a.tick_label_skip);
        let label = fitted_labels(
            chart,
            axis_text(chart, chart.category_axis.as_ref())?,
            (pw / divisor.max(1.0)).abs(),
        );
        for c in 0..cat_count {
            if !draws_nth(c, skip) {
                continue;
            }
            let text = chart.categories.get(c).map_or("", String::as_str);
            out.extend(label.across(
                chart,
                text,
                (
                    px + (c as f64 / divisor) * pw,
                    (pw / divisor.max(1.0)).abs(),
                ),
                across_label_y(chart, &label, y, h, line_y),
            )?);
        }
    }
    Ok(out)
}

/// The segments of a line through `pts`, one path each: straight, or the pieces of the
/// smoothed curve.
pub(crate) fn line_segments(pts: &[(f64, f64)], smooth: bool) -> Result<Vec<Path>, RenderError> {
    if smooth {
        return smooth_path_segments(pts);
    }
    pts.windows(2)
        .map(|w| {
            Ok(PathBuilder::new()
                .move_to(w[0].0, w[0].1)
                .line_to(w[1].0, w[1].1)
                .finish()?)
        })
        .collect()
}

/// A run of placed points, `(x, y, value)`, with the index of its first.
type IndexedRun = (usize, Vec<(f64, f64, f64)>);

/// Split a series' placed points into the runs a blank does not break, each with the index
/// of its first point.
pub(crate) fn indexed_runs(placed: &[Option<(f64, f64, f64)>]) -> Vec<IndexedRun> {
    let mut runs: Vec<IndexedRun> = Vec::new();
    let mut current: Vec<(f64, f64, f64)> = Vec::new();
    let mut start = 0;
    for (i, slot) in placed.iter().enumerate() {
        match slot {
            Some(point) => {
                if current.is_empty() {
                    start = i;
                }
                current.push(*point);
            }
            None => {
                if !current.is_empty() {
                    runs.push((start, std::mem::take(&mut current)));
                }
            }
        }
    }
    if !current.is_empty() {
        runs.push((start, current));
    }
    runs
}

/// [`line_chart`] drawing the part of the plot `parts` names.
#[allow(clippy::too_many_lines)]
pub(crate) fn line_parts(
    chart: &Chart<'_, '_>,
    plot_rect: (f64, f64, f64, f64),
    frame: (f64, f64),
    parts: Parts,
) -> Result<Vec<Item>, RenderError> {
    if chart.series.is_empty() {
        return Ok(Vec::new());
    }
    // A date axis lays its points out in time slots (`crate::chart::dates`).
    let dated = dated_chart(chart);
    let dated_view = dated.as_ref().map(|d| chart.with_dates(&d.chart, &d.ticks));
    let chart = dated_view.as_ref().unwrap_or(chart);
    let slot_of = |i: usize| dated.as_ref().map_or(i, |d| d.slot(i));
    let cat_count = category_count(chart) + forecast_categories(chart);
    if cat_count == 0 {
        return Ok(Vec::new());
    }
    let (_, y, _, h) = plot_rect;
    let Some(plot) = plot_scale(chart, cat_count, h, false)? else {
        return Ok(Vec::new());
    };
    let scale = &plot.scale;
    let mut out = Vec::new();
    if parts.furniture {
        out.extend(category_furniture(chart, &plot, plot_rect, cat_count)?);
    }
    // The axis lines and tick marks lie under the line: the PDF PowerPoint 16.113.4 for Mac
    // saved of a 6 pt line lying on both 4 pt axes drew the gridlines, then the axis lines
    // and tick marks, then the line (`testing/powerpoint-probes/chart-plot-area`,
    // `axis-order`), and its data labels after both (`label-order`).
    if parts.marks {
        out.extend(category_axis_marks(chart, &plot, plot_rect, cat_count)?);
    }
    if !parts.series && !parts.labels {
        return Ok(out);
    }
    let mut labels_out = Vec::new();
    let series_at = out.len();
    let (x, w, divisor) = point_span(chart, plot_rect.0, plot_rect.2, cat_count);
    // The lines a chart draws between its points sit under the series themselves, exactly
    // as a spreadsheet layers them.
    let points = plotted_points(chart, &plot, &slot_of, divisor, (x, y, w, h));
    let baseline_y = y + h - baseline_ratio(scale, chart.category_axis.as_ref()) * h;
    if let Some(lines) = &chart.drop_lines {
        out.extend(drop_lines(chart, lines, &points, baseline_y)?);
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
    if let Some(bars) = &chart.up_down_bars {
        out.extend(up_down_bars(
            chart,
            bars,
            &points,
            w.abs() / divisor,
            unstated_line_color(chart),
            unstated_line_px(chart),
        )?);
    }
    let (px0, py0, pw0, ph0) = plot_rect;
    for (s_idx, s) in chart.series.iter().enumerate() {
        let labels = resolve_series_data_labels(chart, s);
        let values = resolved_values(&s.values, chart.display_blanks_as);
        let placed: Vec<Option<(f64, f64, f64)>> = values
            .iter()
            .enumerate()
            .map(|(i, slot)| {
                slot.map(|value| {
                    let (_, top) = plot.segment(s_idx, i, value);
                    (
                        point_x(
                            x + (slot_of(i) as f64 / divisor) * w,
                            slot_of(i),
                            divisor,
                            x,
                            w,
                        ),
                        y + h - scale.ratio(top) * h,
                        value,
                    )
                })
            })
            .collect();
        let color = chart.series_line_color(s)?;
        let line_px = chart.series_line_px(s);
        let stroke = chart.series_stroke(s, &color, line_px)?;
        let segments_vary = chart.line_segments_vary(s)?;
        let smooth = line_is_smooth(s);
        // A series whose `a:ln` holds `a:noFill` draws no line, only its markers: measured
        // in PowerPoint 16.113 for Mac on line series stating it with and without a width.
        let runs = if chart.line_hidden(s) {
            Vec::new()
        } else {
            indexed_runs(&placed)
        };
        let mut drawn_line = Vec::new();
        // A chart build shows the segment into each point with that point (PowerPoint 16.114,
        // `testing/vrt/cases/playback-graphics`: a line built by category drew Q1's marker
        // alone, then the segment from Q1 to Q2 with Q2's marker), so with its parts apart
        // the line is drawn a segment at a time, each keyed with the point it ends at.
        let mut segments: Vec<(usize, Vec<Item>)> = Vec::new();
        let apart = chart.env.marks.is_some();
        for (start, run) in runs {
            let pts: Vec<(f64, f64)> = run.iter().map(|(px, py, _)| (*px, *py)).collect();
            if segments_vary || apart {
                for (k, path) in line_segments(&pts, smooth)?.into_iter().enumerate() {
                    let segment = if segments_vary {
                        plain_line(point_color(chart, s, (start + k + 1) as u32), line_px)
                    } else {
                        stroke.clone()
                    };
                    let drawn: Vec<Item> = chart
                        .env
                        .path_item(path, None, Some(&segment))?
                        .into_iter()
                        .collect();
                    drawn_line.extend(drawn.iter().cloned());
                    segments.push((start + k + 1, drawn));
                }
                continue;
            }
            let path = if smooth && pts.len() >= 2 {
                smooth_path(&pts)?
            } else {
                polyline(&pts)?
            };
            if let Some(path) = path {
                drawn_line.extend(chart.env.path_item(path, None, Some(&stroke))?);
            }
        }
        // The series' own shadow and glow go under its line, drawn again under the effect
        // filter. A shadow that scales or skews is a copy of the whole line anchored on the
        // box of its points and cut at the plot's edges: PowerPoint 16.113.2 drew a leaning
        // line shadow up to the plot's right side and a flipped one down to its bottom.
        let mut under = Vec::new();
        // The box is the drawn line's, its stroke included: a flattened copy of a smoothed
        // line stood 3.5 px lower in PowerPoint than one anchored on the points alone.
        let drawn: Vec<(f64, f64)> = placed.iter().flatten().map(|p| (p.0, p.1)).collect();
        if let Some((bx, by, bw, bh)) = line_box(&drawn, smooth) {
            let half = line_px / 2.0;
            let bounds = Rect::new(bx - half, by - half, bw + line_px, bh + line_px);
            let copies = chart.series_shadow_copies(
                s,
                &[ShadowPiece {
                    body: drawn_line.clone(),
                    rect: bounds,
                }],
            )?;
            under.extend(clipped_to(copies, Rect::new(px0, py0, pw0, ph0))?);
        }
        under.extend(chart.series_under_layer(s, &drawn_line)?);
        if apart {
            out.extend(chart.env.mark(s_idx, None, "", under)?);
            for (point, segment) in segments {
                out.extend(chart.env.mark(s_idx, Some(point), "s", segment)?);
            }
        } else {
            under.extend(drawn_line);
            out.extend(under);
        }
        let look = MarkerLook::of(chart, s_idx, s);
        for (i, slot) in placed.iter().enumerate() {
            let Some((px, py, value)) = *slot else {
                continue;
            };
            let point_marker = s
                .data_points
                .iter()
                .find(|dp| dp.idx as usize == i)
                .and_then(|dp| dp.marker.as_ref())
                .or(s.marker.as_ref());
            let varied = varies_by_point(chart, s).then(|| point_color(chart, s, i as u32));
            let mut point =
                series_marker(chart, point_marker, &look, varied.as_ref(), (px, py), None)?;
            point.extend(error_bars(chart, s, i, value, (px, py), &|v| {
                y + h - scale.ratio(v) * h
            })?);
            out.extend(chart.env.mark(s_idx, Some(i), "", point)?);
            if hidden_over_max(chart, scale, (y + h - py) / h) {
                continue;
            }
            let label = category_label(
                chart,
                labels.as_ref(),
                s,
                i,
                value,
                Host::Point {
                    x: px,
                    y: py,
                    radius: label_clearance(point_marker, &look),
                },
                frame,
            )?;
            labels_out.extend(chart.env.mark(s_idx, Some(i), "l", label)?);
        }
        // Category `n` is x = n, counted from 1.
        let mut to_px =
            |n: f64, v: f64| (x + ((n - 1.0) / divisor) * w, y + h - scale.ratio(v) * h);
        let trends = trendlines(
            chart,
            &s.trendlines,
            &category_points(&s.values, &slot_of),
            &s.color,
            frame,
            &mut to_px,
        )?;
        out.extend(chart.env.mark(s_idx, None, "t", trends)?);
    }
    if !parts.series {
        out.truncate(series_at);
    }
    if parts.labels {
        out.extend(labels_out);
    }
    Ok(out)
}
