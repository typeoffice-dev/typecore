//! Scatter charts: points placed by their own x values on two value axes. PowerPoint 16.114
//! for Mac ignores `c:scatterStyle`: each series draws its line, its markers and its data
//! labels as its own `c:spPr`, `c:marker` and `c:dLbls` state them
//! (`testing/powerpoint-probes/chart-plot-area`, `scatter-labels`). It stands them over one another as in a
//! line chart: the error bars of every series, those that draw a line, each with its markers, the markers of
//! those that draw none, and the data labels of each series, its trendlines over them
//! (`chart-drawing`, `scatters`).

use typecore_draw::Item;
use typecore_model::chart::{ChartSeries, ChartType};

use super::axes::ValueAxes;
use super::bubble::bubble_padding;
use super::empty_slots::widened;
use super::{Parts, fitted_range, trended_extent, value_extent};
use crate::chart::common::blanks::{held, joined, runs};
use crate::chart::common::colors::point_color;
use crate::chart::common::drawn_label::point_label;
use crate::chart::common::labels::{PointFacts, PointFormats, resolve_series_data_labels};
use crate::chart::common::smooth::line_is_smooth;
use crate::chart::common::stroke::{LineShape, SeriesLine, lay_line};
use crate::chart::common::within::shows;
use crate::chart::context::Chart;
use crate::chart::error_bars::{ErrorAxis, error_bars, reach};
use crate::chart::label_place::Host;
use crate::chart::marker::{Markers, StandingMarkers};
use crate::chart::scale::{AxisScale, Padding, build_scale, on_axis};
use crate::chart::trendline::{Fitted, trendlines};
use crate::error::RenderError;

/// The x value of point `i` of a scatter series: its `c:xVal` entry, or its position
/// counted from 1 when the series states none, which is how a spreadsheet plots a scatter
/// series without x values.
pub(crate) fn scatter_x(xs: &[f64], i: usize) -> f64 {
    xs.get(i).copied().unwrap_or((i + 1) as f64)
}

/// Where the points of a scatter or bubble series stand along the axis across, each at its [`scatter_x`].
pub(super) fn numbers_across(series: &ChartSeries<'_>) -> Vec<f64> {
    let stated = series.x_values.as_deref().unwrap_or(&[]);
    let points = 0..series.values.len();
    points.map(|i| scatter_x(stated, i)).collect()
}

/// A scatter chart in the plot `(x, y, w, h)` of a frame `frame` px.
pub(crate) fn scatter_chart(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    scatter_parts(chart, plot, frame, Parts::ALL)
}

/// The scales of the X and Y axes of a scatter or bubble chart, `(x, y)`. Both are value axes and choose
/// their automatic bounds and unit as PowerPoint does; those of a bubble chart leave the bubbles at their ends
/// room ([`bubble_padding`]).
pub(crate) fn scatter_scales(chart: &Chart<'_, '_>) -> Result<(AxisScale, AxisScale), RenderError> {
    let padding = if chart.chart_type == ChartType::Bubble {
        bubble_padding(chart)
    } else {
        Padding::Scatter
    };
    let points = |series: &ChartSeries<'_>| {
        let xs = series.x_values.as_deref().unwrap_or(&[]);
        let values = series.values.iter().enumerate();
        values.map(|(i, v)| (scatter_x(xs, i), *v)).collect()
    };
    let (y_min, y_max) = trended_extent(chart, value_extent(&chart.series), points, &|x| x);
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
    let (mut across, mut up) = ((x_min, x_max), (y_min, y_max));
    for series in chart.series.iter().filter(|s| !s.error_bars.is_empty()) {
        let numbers = numbers_across(series);
        let place = |number| on_axis(chart.category_axis.as_ref(), number);
        let axis = ErrorAxis::beside(true, &numbers, &place);
        across = widened(across, reach(series, &axis));
        let place = |value| on_axis(chart.value_axis.as_ref(), value);
        let axis = ErrorAxis::of(false, &series.values, &place);
        up = widened(up, reach(series, &axis));
    }
    let scale = build_scale(
        chart.value_axis.as_ref(),
        up.0,
        up.1,
        fitted_range(chart, chart.value_axis.as_ref(), false, padding)?,
    );
    let x_scale = build_scale(
        chart.category_axis.as_ref(),
        across.0,
        across.1,
        fitted_range(chart, chart.category_axis.as_ref(), true, padding)?,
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
    let (x_scale, scale) = scatter_scales(chart)?;
    let to_x = |value: f64| x + x_scale.ratio(value) * w;
    let to_y = |value: f64| y + h - scale.ratio(value) * h;
    // The axis lines and tick marks lie under the series and the data labels over every
    // series: PowerPoint 16.114 for Mac drew a scatter chart's gridlines, its axis lines and
    // tick marks, each series' line and markers, then every series' labels, alone and as the
    // first pair's only chart in a combination, where its axis lines came after the second
    // pair's columns or area (`testing/powerpoint-probes/chart-plot-area`, `scatter-stock`
    // and `line-labels`).
    let axes = ValueAxes::of(chart, &x_scale, &scale, plot_rect);
    let mut out = Vec::new();
    if parts.grid {
        out.extend(axes.grid(parts.axes)?);
    }
    if parts.marks {
        out.extend(axes.lines(parts.axes)?);
    }
    if !parts.series && !parts.labels {
        if parts.axis_labels {
            out.extend(axes.labels(parts.axes)?);
        }
        return Ok(out);
    }
    let (mut errors, mut lined, mut bare, mut words) = (vec![], vec![], vec![], vec![]);
    let mut shadows = Vec::new();
    for (s_idx, s) in chart.series.iter().enumerate() {
        let across = numbers_across(s);
        let placed: Vec<Option<(f64, f64)>> = held(&s.values)
            .iter()
            .zip(&across)
            .map(|(value, across)| {
                let value = (*value)?;
                (!across.is_nan()).then(|| (to_x(*across), to_y(value)))
            })
            .collect();
        let ends_x = |value: f64| x + x_scale.place(value) * w;
        let ends_y = |value: f64| y + h - scale.place(value) * h;
        let value_axis = ErrorAxis::of(false, &s.values, &ends_y);
        let across_axis = ErrorAxis::beside(true, &across, &ends_x);
        errors.extend(error_bars(
            chart,
            (s_idx, s),
            &placed,
            [&value_axis, &across_axis],
            plot_rect,
        )?);
        // With its parts apart the line is drawn a segment at a time, each keyed with the point it
        // ends at, as a line chart's is.
        let shape = LineShape {
            smooth: line_is_smooth(s),
            apart: chart.env.marks.is_some(),
        };
        let runs = runs(&placed, |i| joined(chart, s, i));
        let pieces = SeriesLine::of(chart, s)?.through(chart, s, &runs, shape)?;
        let line = lay_line(chart, (s_idx, s), pieces, &placed, plot_rect)?;
        let into = if line.drawn.is_empty() {
            &mut bare
        } else {
            &mut lined
        };
        let boxes = (frame, plot_rect);
        let (markers, labels) = scatter_markers(chart, (s_idx, s), &placed, boxes)?;
        shadows.extend(line.shadow);
        shadows.extend(markers.shadows);
        into.extend(markers.glows);
        into.extend(line.drawn);
        into.extend(markers.bodies);
        words.extend(labels);
        // A scatter series' trendline is fitted to the points' own X values (slide 17 of
        // `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx`).
        let points: Vec<(f64, f64)> = across
            .iter()
            .copied()
            .zip(s.values.iter().copied())
            .collect();
        let mut to_px = |across: f64, up: f64| (to_x(across), to_y(up));
        let fitted = Fitted::along(&points);
        let trends = trendlines(chart, &s.trendlines, fitted, boxes, &mut to_px)?;
        words.extend(chart.mark(s_idx, None, "t", trends)?);
    }
    if parts.series {
        out.extend([errors, shadows, lined, bare].into_iter().flatten());
    }
    if parts.labels {
        out.extend(words);
    }
    if parts.axis_labels {
        out.extend(axes.labels(parts.axes)?);
    }
    Ok(out)
}

/// The markers of one scatter series at its placed points, and apart from them its data labels.
fn scatter_markers<'e>(
    chart: &Chart<'_, 'e>,
    (s_idx, s): (usize, &ChartSeries<'e>),
    placed: &[Option<(f64, f64)>],
    (frame, plot): ((f64, f64), (f64, f64, f64, f64)),
) -> Result<(StandingMarkers, Vec<Item>), RenderError> {
    let labels = resolve_series_data_labels(chart, s);
    let markers = Markers::of(chart, s_idx, s)?;
    let mut out = StandingMarkers::default();
    let mut labels_out = Vec::new();
    for (i, slot) in placed.iter().enumerate() {
        let Some((px, py)) = *slot else {
            continue;
        };
        let marker = markers.point(i)?;
        if shows(plot, (px, py)) {
            out.push(chart, (s_idx, i), marker.cast(chart, (px, py))?)?;
        }
        let value = s.values.get(i).copied().unwrap_or(0.0);
        let Some(point) = chart.point_label_of(labels.as_ref(), s, i as u32) else {
            continue;
        };
        let facts = PointFacts {
            value,
            category: None,
            percent: None,
            bubble_size: None,
            x: s.x_values
                .as_deref()
                .and_then(|xs| xs.get(i))
                .copied()
                .or(Some((i + 1) as f64)),
            formats: PointFormats::of(s, i),
        };
        if let Some(written) = point.text(&facts, &chart.env.numbers) {
            let label = point_label(
                chart,
                point,
                &written,
                (
                    Host::Point {
                        x: px,
                        y: py,
                        radius: marker.clearance(),
                    },
                    point_color(chart, s, i as u32),
                ),
                frame,
            )?;
            labels_out.extend(chart.mark(s_idx, Some(i), "l", label)?);
        }
    }
    Ok((out, labels_out))
}
