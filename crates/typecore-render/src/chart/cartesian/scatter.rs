//! Scatter charts: points placed by their own x values on two value axes. PowerPoint 16.114
//! for Mac ignores `c:scatterStyle`: each series draws its line, its markers and its data
//! labels as its own `c:spPr`, `c:marker` and `c:dLbls` state them
//! (`testing/powerpoint-probes/chart-plot-area`, `scatter-labels`).

use typecore_draw::Item;
use typecore_model::chart::ChartSeries;

use super::axes::value_axes_parts;
use super::grid::error_bars;
use super::line::{indexed_runs, line_segments};
use super::{Parts, fitted_range, trended_extent, value_extent};
use crate::chart::common::colors::{point_color, varies_by_point};
use crate::chart::common::drawn_label::point_label;
use crate::chart::common::labels::{PointFacts, resolve_point_label, resolve_series_data_labels};
use crate::chart::common::smooth::{line_is_smooth, smooth_path};
use crate::chart::common::values::resolved_values;
use crate::chart::context::Chart;
use crate::chart::label_place::Host;
use crate::chart::marker::{MarkerLook, label_clearance, series_marker};
use crate::chart::paint::{plain_line, polyline};
use crate::chart::scale::{AxisScale, Padding, build_scale};
use crate::chart::trendline::trendlines;
use crate::error::RenderError;

/// The x value of point `i` of a scatter series: its `c:xVal` entry, or its position
/// counted from 1 when the series states none, which is how a spreadsheet plots a scatter
/// series without x values.
pub(crate) fn scatter_x(xs: &[f64], i: usize) -> f64 {
    xs.get(i).copied().unwrap_or((i + 1) as f64)
}

/// A scatter chart in the plot `(x, y, w, h)` of a frame `frame` px.
pub(crate) fn scatter_chart(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    scatter_parts(chart, plot, frame, Parts::ALL)
}

/// The scales of a scatter chart's X and Y axes over a plot `w` by `h` px, `(x, y)`. Both
/// axes are value axes and choose their automatic bounds and unit as PowerPoint does, the X
/// axis over the plot's width and the Y axis over its height.
pub(crate) fn scatter_scales(
    chart: &Chart<'_, '_>,
    w: f64,
    h: f64,
) -> Result<(AxisScale, AxisScale), RenderError> {
    let (y_min, y_max) = trended_extent(chart, value_extent(&chart.series), |s| {
        let xs = s.x_values.as_deref().unwrap_or(&[]);
        s.values
            .iter()
            .enumerate()
            .map(|(i, v)| (scatter_x(xs, i), *v))
            .collect()
    });
    let mut x_min = f64::INFINITY;
    let mut x_max = f64::NEG_INFINITY;
    for s in &chart.series {
        let xs = s.x_values.as_deref().unwrap_or(&[]);
        for v in (0..s.values.len()).map(|i| scatter_x(xs, i)) {
            if !v.is_finite() {
                continue;
            }
            x_min = x_min.min(v);
            x_max = x_max.max(v);
        }
    }
    if x_min > x_max {
        (x_min, x_max) = (0.0, 1.0);
    }
    let scale = build_scale(
        chart.value_axis.as_ref(),
        y_min,
        y_max,
        fitted_range(chart, chart.value_axis.as_ref(), h, false, Padding::Scatter)?,
    );
    let x_scale = build_scale(
        chart.category_axis.as_ref(),
        x_min,
        x_max,
        fitted_range(
            chart,
            chart.category_axis.as_ref(),
            w,
            true,
            Padding::Scatter,
        )?,
    );
    Ok((x_scale, scale))
}

/// [`scatter_chart`] drawing the part of the plot `parts` names.
pub(crate) fn scatter_parts(
    chart: &Chart<'_, '_>,
    plot_rect: (f64, f64, f64, f64),
    frame: (f64, f64),
    parts: Parts,
) -> Result<Vec<Item>, RenderError> {
    let (x, y, w, h) = plot_rect;
    if chart.series.is_empty() {
        return Ok(Vec::new());
    }
    let (x_scale, scale) = scatter_scales(chart, w, h)?;
    let to_x = |value: f64| x + x_scale.ratio(value) * w;
    // The axis lines and tick marks lie under the series and the data labels over every
    // series: PowerPoint 16.114 for Mac drew a scatter chart's gridlines, its axis lines and
    // tick marks, each series' line and markers, then every series' labels, alone and as the
    // first pair's only chart in a combination, where its axis lines came after the second
    // pair's columns or area (`testing/powerpoint-probes/chart-plot-area`, `scatter-stock`
    // and `line-labels`).
    let (furniture, marks) = value_axes_parts(chart, &x_scale, &scale, plot_rect)?;
    let mut out = Vec::new();
    if parts.furniture {
        out.extend(furniture);
    }
    if parts.marks {
        out.extend(marks);
    }
    if !parts.series && !parts.labels {
        return Ok(out);
    }
    let mut labels_out = Vec::new();
    let series_at = out.len();
    for (s_idx, s) in chart.series.iter().enumerate() {
        let look = MarkerLook::of(chart, s_idx, s);
        let xs = s.x_values.as_deref().unwrap_or(&[]);
        let values = resolved_values(&s.values, chart.display_blanks_as);
        let placed: Vec<Option<(f64, f64)>> = values
            .iter()
            .enumerate()
            .map(|(i, slot)| {
                slot.map(|y_val| (to_x(scatter_x(xs, i)), y + h - scale.ratio(y_val) * h))
            })
            .collect();
        // A series whose `a:ln` holds `a:noFill` draws no line, as a line chart's does
        // (same measurement, on a scatter series).
        if !chart.line_hidden(s) {
            if chart.env.marks.is_some() {
                // With its parts apart the line is drawn a segment at a time, each keyed with
                // the point it ends at, as a line chart's is.
                for (point, segment) in scatter_segments(chart, s, &placed)? {
                    out.extend(chart.env.mark(s_idx, Some(point), "s", segment)?);
                }
            } else {
                out.extend(scatter_line(chart, s, &placed)?);
            }
        }
        let (markers, labels) = scatter_markers(
            chart,
            (s_idx, s),
            &look,
            &placed,
            &|v| y + h - scale.ratio(v) * h,
            frame,
        )?;
        out.extend(markers);
        labels_out.extend(labels);
        // A scatter series' trendline is fitted to the points' own X values (slide 17 of
        // `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx`).
        let points: Vec<(f64, f64)> = s
            .values
            .iter()
            .enumerate()
            .map(|(i, v)| (scatter_x(xs, i), *v))
            .collect();
        let mut to_px = |vx: f64, vy: f64| (to_x(vx), y + h - scale.ratio(vy) * h);
        let trends = trendlines(chart, &s.trendlines, &points, &s.color, frame, &mut to_px)?;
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

/// The line of one scatter series through its placed points, each run a blank does not
/// break drawn on its own.
fn scatter_line(
    chart: &Chart<'_, '_>,
    s: &ChartSeries<'_>,
    placed: &[Option<(f64, f64)>],
) -> Result<Vec<Item>, RenderError> {
    let line_px = chart.series_line_px(s);
    let color = chart.series_line_color(s)?;
    let stroke = chart.series_stroke(s, &color, line_px)?;
    let segments_vary = chart.line_segments_vary(s)?;
    let smooth = line_is_smooth(s);
    let triples: Vec<Option<(f64, f64, f64)>> =
        placed.iter().map(|p| p.map(|(a, b)| (a, b, 0.0))).collect();
    let mut out = Vec::new();
    for (start, run) in indexed_runs(&triples) {
        let pts: Vec<(f64, f64)> = run.iter().map(|(px, py, _)| (*px, *py)).collect();
        if pts.len() < 2 {
            continue;
        }
        if segments_vary {
            for (k, path) in line_segments(&pts, smooth)?.into_iter().enumerate() {
                let end = point_color(chart, s, (start + k + 1) as u32);
                let segment = plain_line(end, line_px);
                out.extend(chart.env.path_item(path, None, Some(&segment))?);
            }
            continue;
        }
        let path = if smooth {
            smooth_path(&pts)?
        } else {
            polyline(&pts)?
        };
        if let Some(path) = path {
            out.extend(chart.env.path_item(path, None, Some(&stroke))?);
        }
    }
    Ok(out)
}

/// The line of one scatter series a segment at a time, each with the point it ends at.
fn scatter_segments(
    chart: &Chart<'_, '_>,
    s: &ChartSeries<'_>,
    placed: &[Option<(f64, f64)>],
) -> Result<Vec<(usize, Vec<Item>)>, RenderError> {
    let line_px = chart.series_line_px(s);
    let color = chart.series_line_color(s)?;
    let stroke = chart.series_stroke(s, &color, line_px)?;
    let segments_vary = chart.line_segments_vary(s)?;
    let smooth = line_is_smooth(s);
    let triples: Vec<Option<(f64, f64, f64)>> =
        placed.iter().map(|p| p.map(|(a, b)| (a, b, 0.0))).collect();
    let mut out = Vec::new();
    for (start, run) in indexed_runs(&triples) {
        let pts: Vec<(f64, f64)> = run.iter().map(|(px, py, _)| (*px, *py)).collect();
        if pts.len() < 2 {
            continue;
        }
        for (k, path) in line_segments(&pts, smooth)?.into_iter().enumerate() {
            let segment = if segments_vary {
                plain_line(point_color(chart, s, (start + k + 1) as u32), line_px)
            } else {
                stroke.clone()
            };
            let drawn = chart.env.path_item(path, None, Some(&segment))?;
            out.push((start + k + 1, drawn.into_iter().collect()));
        }
    }
    Ok(out)
}

/// The markers and error bars of one scatter series at its placed points, and apart from
/// them its data labels.
fn scatter_markers<'e>(
    chart: &Chart<'_, 'e>,
    (s_idx, s): (usize, &ChartSeries<'e>),
    look: &MarkerLook,
    placed: &[Option<(f64, f64)>],
    to_y: &dyn Fn(f64) -> f64,
    frame: (f64, f64),
) -> Result<(Vec<Item>, Vec<Item>), RenderError> {
    let labels = resolve_series_data_labels(chart, s);
    let mut out = Vec::new();
    let mut labels_out = Vec::new();
    for (i, slot) in placed.iter().enumerate() {
        let Some((px, py)) = *slot else {
            continue;
        };
        let varied = varies_by_point(chart, s).then(|| point_color(chart, s, i as u32));
        let mut point = series_marker(
            chart,
            s.marker.as_ref(),
            look,
            varied.as_ref(),
            (px, py),
            None,
        )?;
        let value = s.values.get(i).copied().unwrap_or(0.0);
        point.extend(error_bars(chart, s, i, value, (px, py), to_y)?);
        out.extend(chart.env.mark(s_idx, Some(i), "", point)?);
        let Some(point) = resolve_point_label(labels.as_ref(), s, i as u32) else {
            continue;
        };
        let text = point.text(&PointFacts {
            value,
            category: None,
            series_name: s.name.as_deref(),
            percent: None,
            bubble_size: None,
            x: s.x_values
                .as_deref()
                .and_then(|xs| xs.get(i))
                .copied()
                .or(Some((i + 1) as f64)),
        });
        if let Some(text) = text {
            let point_marker = s
                .data_points
                .iter()
                .find(|dp| dp.idx as usize == i)
                .and_then(|dp| dp.marker.as_ref())
                .or(s.marker.as_ref());
            let label = point_label(
                chart,
                &point,
                &text,
                (
                    Host::Point {
                        x: px,
                        y: py,
                        radius: label_clearance(point_marker, look),
                    },
                    point_color(chart, s, i as u32),
                ),
                frame,
            )?;
            labels_out.extend(chart.env.mark(s_idx, Some(i), "l", label)?);
        }
    }
    Ok((out, labels_out))
}
