//! Radar charts: each series a polygon over spokes, one spoke per category.

use std::f64::consts::PI;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::Item;
use typecore_model::chart::{ChartSeries, MarkerSymbol, RadarStyle};
use typecore_text::drawn::label::Anchor;

use crate::chart::common::axis::axis_text;
use crate::chart::common::blanks::{joined, runs};
use crate::chart::common::colors::{point_color, varies_by_point};
use crate::chart::common::drawn_label::point_label;
use crate::chart::common::labels::{PointFacts, resolve_series_data_labels};
use crate::chart::common::values::get_max_value;
use crate::chart::context::Chart;
use crate::chart::label_place::Host;
use crate::chart::marker::{MarkerLook, label_clearance, series_marker};
use crate::chart::paint::{circle, plain_line, polygon, polyline, segment};
use crate::error::RenderError;

/// The half-width of the marker a radar label keeps clear of when its series draws none:
/// 4.67 px, a 7 pt marker's.
const RADAR_LABEL_CLEARANCE: f64 = 4.67;

/// The colour of a radar's rings and spokes.
const RADAR_GRID: Rgb = Rgb::new(0xD9, 0xD9, 0xD9);

/// The angle of spoke `i` of `count`, radians clockwise from three o'clock: the first
/// straight up.
fn spoke_angle(i: usize, count: usize) -> f64 {
    (i as f64 / count as f64) * 2.0 * PI - PI / 2.0
}

/// The outline of `s` where some of its points, `placed` by spoke, are blank: its runs, the last
/// spoke's point joined to the first's where both are held. Under `span` PowerPoint 16.114 closed
/// no outline past a blank first or last spoke.
fn open_outline(
    chart: &Chart<'_, '_>,
    s: &ChartSeries<'_>,
    placed: &[Option<(f64, f64)>],
) -> Result<Vec<Item>, RenderError> {
    let mut runs = runs(placed, |i| joined(chart, s, i));
    let round = matches!(placed, [Some(_), .., Some(_)]);
    if round && runs.len() > 1 {
        let first = runs.remove(0);
        if let Some(last) = runs.last_mut() {
            last.extend(first);
        }
    } else if round && let Some(run) = runs.first_mut() {
        run.extend(run.first().copied());
    }
    let px = chart.series_line_px(s);
    let varies = chart.line_segments_vary(s)?;
    let color = chart.series_line_color(s)?;
    let mut out = Vec::new();
    for run in runs {
        for pair in run.windows(2) {
            let ((_, from), (end, to)) = (pair[0], pair[1]);
            if varies {
                let line = plain_line(point_color(chart, s, end as u32), px);
                let side = segment(from.0, from.1, to.0, to.1)?;
                out.extend(chart.env.path_item(side, None, Some(&line))?);
            }
        }
        if !varies {
            let places: Vec<(f64, f64)> = run.iter().map(|(_, place)| *place).collect();
            if let Some(path) = polyline(&places)? {
                let line = plain_line(color, px);
                out.extend(chart.env.path_item(path, None, Some(&line))?);
            }
        }
    }
    Ok(out)
}

/// A radar chart in the plot `(x, y, w, h)` of a frame `frame` px.
#[allow(clippy::too_many_lines)]
pub(crate) fn radar_chart(
    chart: &Chart<'_, '_>,
    (x, y, w, h): (f64, f64, f64, f64),
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    if chart.series.is_empty() {
        return Ok(Vec::new());
    }
    let max_val = get_max_value(&chart.series);
    if max_val == 0.0 {
        return Ok(Vec::new());
    }
    let cat_count = if chart.categories.is_empty() {
        chart
            .series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(0)
    } else {
        chart.categories.len()
    };
    if cat_count == 0 {
        return Ok(Vec::new());
    }
    let cx = x + w / 2.0;
    let cy = y + h / 2.0;
    let radius = (w.min(h) / 2.0) * 0.85;
    let grid_levels: i32 = 5;
    let grid = plain_line(ResolvedColor::opaque(RADAR_GRID), 0.5);
    let mut out = Vec::new();
    for level in 1..=grid_levels {
        let lr = (radius / f64::from(grid_levels)) * f64::from(level);
        out.extend(
            chart
                .env
                .path_item(circle(cx, cy, lr)?, None, Some(&grid))?,
        );
    }
    let label = axis_text(chart, chart.category_axis.as_ref())?;
    for i in 0..cat_count {
        let angle = spoke_angle(i, cat_count);
        let ax = cx + radius * libm::cos(angle);
        let ay = cy + radius * libm::sin(angle);
        out.extend(
            chart
                .env
                .path_item(segment(cx, cy, ax, ay)?, None, Some(&grid))?,
        );
        let text = chart.categories.get(i).map_or("", String::as_str);
        if !text.is_empty() {
            let label_r = radius + 12.0;
            let lx = cx + label_r * libm::cos(angle);
            let ly = cy + label_r * libm::sin(angle);
            let cos_a = libm::cos(angle);
            let anchor = if cos_a.abs() < 0.01 {
                Anchor::Middle
            } else if cos_a > 0.0 {
                Anchor::Start
            } else {
                Anchor::End
            };
            out.extend(chart.label(&label.look, text, (lx, label.beside(ly)), anchor, None)?);
        }
    }
    let is_filled = chart.radar_style == Some(RadarStyle::Filled);
    // The labels, drawn over every series.
    let mut labels_out = Vec::new();
    for (s_idx, s) in chart.series.iter().enumerate() {
        let placed: Vec<Option<(f64, f64)>> = (0..cat_count)
            .map(|i| {
                let val = s.values.get(i).copied().unwrap_or(0.0);
                let angle = spoke_angle(i, cat_count);
                let lr = (val / max_val) * radius;
                (!val.is_nan()).then(|| (cx + lr * libm::cos(angle), cy + lr * libm::sin(angle)))
            })
            .collect();
        let coords: Vec<(f64, f64)> = placed.iter().flatten().copied().collect();
        let line_color = chart.series_line_color(s)?;
        let mut shape = Vec::new();
        if is_filled && !s.color_stated {
            // PowerPoint for Mac drew no area for a filled radar series that states no
            // fill, whether its points varied or `c:varyColors val="0"` held them to one
            // colour; it drew the outline only where `a:ln` stated one (123456).
            if chart.line_color(s)?.is_some()
                && let Some(path) = polygon(&coords)?
            {
                let line = plain_line(line_color, 2.0);
                shape.extend(chart.env.path_item(path, None, Some(&line))?);
            }
        } else if is_filled {
            // A stated fill covers what is behind it, and only a stated line outlines it, as
            // PowerPoint 16.114 for Mac printed four series one inside the other.
            if let Some(path) = polygon(&coords)? {
                let fill = chart.series_fill(s, s.color)?;
                let line = chart.area_stroke(s)?;
                shape.extend(chart.env.path_item(path, Some(&fill), line.as_ref())?);
            }
        } else if coords.len() < placed.len() {
            shape.extend(open_outline(chart, s, &placed)?);
        } else if chart.line_segments_vary(s)? {
            // Each side ends at a vertex and takes its colour; the closing side, from the
            // last vertex back to the first, takes the first vertex's.
            let n = coords.len();
            for i in 0..n {
                let from = coords[(i + n - 1) % n];
                let to = coords[i];
                let line = plain_line(point_color(chart, s, i as u32), chart.series_line_px(s));
                shape.extend(chart.env.path_item(
                    segment(from.0, from.1, to.0, to.1)?,
                    None,
                    Some(&line),
                )?);
            }
        } else if let Some(path) = polygon(&coords)? {
            let line = plain_line(line_color, chart.series_line_px(s));
            shape.extend(chart.env.path_item(path, None, Some(&line))?);
        }
        out.extend(chart.env.mark(s_idx, None, "", shape)?);
        // PowerPoint 16.113 for Mac drew the automatic markers of a line chart at the
        // vertices of `standard` and `marker` radars whose series state no symbol (a
        // diamond, a square and a triangle for three series, filled, outlined and sized as a
        // line chart's), and none on a `filled` radar; a stated symbol is drawn on all three.
        let stated = s
            .marker
            .as_ref()
            .and_then(|m| m.symbol)
            .is_some_and(|symbol| symbol != MarkerSymbol::Auto);
        if is_filled && !stated {
            continue;
        }
        let look = MarkerLook::of(chart, s_idx, s);
        for (i, place) in placed.iter().enumerate() {
            let Some((px, py)) = place else {
                continue;
            };
            let varied = varies_by_point(chart, s).then(|| point_color(chart, s, i as u32));
            let marker = series_marker(
                chart,
                s.marker.as_ref(),
                &look,
                varied.as_ref(),
                (*px, *py),
                None,
            )?;
            out.extend(chart.env.mark(s_idx, Some(i), "", marker)?);
        }
        // A vertex's label keeps clear of the marker PowerPoint would draw there, whether
        // or not the series draws one: a 'none' marker radar's labels stood 14.0 px over
        // their points, as a marker's half-width over a line chart's do (`chart-text.pptx`
        // slide 11).
        let clearance = label_clearance(s.marker.as_ref(), &look).max(RADAR_LABEL_CLEARANCE);
        let labels = resolve_series_data_labels(chart, s);
        for (i, place) in placed.iter().enumerate() {
            let Some((px, py)) = place else {
                continue;
            };
            let Some(point) = chart.point_label_of(labels.as_ref(), s, i as u32) else {
                continue;
            };
            let value = s.values.get(i).copied().unwrap_or(0.0);
            let category = chart.categories.get(i).map(String::as_str);
            let text = point.text(&PointFacts {
                value,
                category,
                series_name: s.name.as_deref(),
                percent: None,
                bubble_size: None,
                x: None,
            });
            if let Some(text) = text {
                let label = point_label(
                    chart,
                    point,
                    &text,
                    (
                        Host::Spoke {
                            x: *px,
                            y: *py,
                            radius: clearance,
                            angle: spoke_angle(i, cat_count),
                        },
                        point_color(chart, s, i as u32),
                    ),
                    frame,
                )?;
                labels_out.extend(chart.env.mark(s_idx, Some(i), "l", label)?);
            }
        }
    }
    out.extend(labels_out);
    Ok(out)
}
