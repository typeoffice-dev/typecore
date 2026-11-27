//! Trendline overlays for cartesian (bar, line, area, scatter) charts.
//!
//! The six OOXML trendline types are fitted over the series' points `(x, y)`, where `x` is
//! a scatter point's own X value and a category chart's 1-based category number, as
//! PowerPoint fits them (the equations it prints on
//! `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slides 11 to 18 are those of the fit
//! over x = 1, 2, 3, ...): least squares for `linear`, log-linearised for `exp`, `log` and
//! `power`, the normal equations for `poly` (order 2 to 6), and a trailing window for
//! `movingAvg`.
//!
//! A curve is drawn as a polyline sampled every two pixels along its X span. `c:forward`
//! and `c:backward` run the fitted curve past the data at either end, `c:intercept` forces
//! it through `(0, intercept)`, and `c:dispEq` and `c:dispRSqr` draw the equation and the
//! R squared beside it. A trendline that states no outline is drawn dashed (`4,3`) at
//! 1.5 px and 80% opacity.

mod fit;

use slideglance_color::{ResolvedColor, Rgb};
use slideglance_draw::Item;
use slideglance_units::Pt;
use typecore_model::chart::{ChartTrendline, TrendlineType};
use typecore_text::chart::{ChartText, TextLook};
use typecore_text::drawn::label::Anchor;

use super::common::colors::text_body_text;
use super::context::Chart;
use super::frame::text_box;
use super::layout::axes::padded;
use super::paint::{line_or, plain_line, polyline, segment};
use super::scale::{Rect, resolve_layout};
use crate::error::RenderError;
use crate::spec::OutlineSpec;
use fit::{Model, Numbers, build_model, compute_moving_average, r_squared, sample_curve};

/// The most trendlines one series draws. Each is a fit over every point and a curve of
/// thousands of vertices from a few bytes of markup, so the count a document states is taken no
/// further than this.
pub(crate) const MAX_TRENDLINES: usize = 16;

/// How many samples a curve's extent is read from.
const EXTENT_SAMPLES: f64 = 256.0;

/// The finite points of `points`.
fn finite(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    points
        .iter()
        .copied()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect()
}

/// The first and last X of `points`.
fn x_span(points: &[(f64, f64)]) -> (f64, f64) {
    points
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |acc, p| {
            (acc.0.min(p.0), acc.1.max(p.0))
        })
}

/// The trendlines of one cartesian series. `points` are the series' points as `(x, y)` in
/// the space the fit is made in (see the module doc); `to_px` maps such a point to plot
/// pixels.
pub(crate) fn trendlines(
    chart: &Chart<'_, '_>,
    trendlines: &[ChartTrendline<'_>],
    points: &[(f64, f64)],
    color: &ResolvedColor,
    frame: (f64, f64),
    to_px: &mut dyn FnMut(f64, f64) -> (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let mut out = Vec::new();
    let points = finite(points);
    if trendlines.is_empty() || points.is_empty() {
        return Ok(out);
    }
    let (first_x, last_x) = x_span(&points);
    for tl in trendlines.iter().take(MAX_TRENDLINES) {
        let stroke = stroke(chart, tl, color)?;
        if tl.trendline_type == TrendlineType::MovingAvg {
            let ma = compute_moving_average(&points, tl.period.unwrap_or(2));
            out.extend(moving_average(chart, &ma, stroke.as_ref(), to_px)?);
            continue;
        }
        let Some(model) = build_model(tl, &points) else {
            continue;
        };
        let start_x = first_x - tl.backward.unwrap_or(0.0).max(0.0);
        let end_x = last_x + tl.forward.unwrap_or(0.0).max(0.0);
        if matches!(model, Model::Linear { .. }) {
            let (sx, sy) = to_px(start_x, model.predict(start_x));
            let (ex, ey) = to_px(end_x, model.predict(end_x));
            out.extend(
                chart
                    .env
                    .path_item(segment(sx, sy, ex, ey)?, None, stroke.as_ref())?,
            );
        } else {
            let span_px = (to_px(end_x, 0.0).0 - to_px(start_x, 0.0).0).abs();
            let samples: Vec<(f64, f64)> =
                sample_curve(start_x, end_x, span_px, |x| model.predict(x))
                    .into_iter()
                    .map(|(x, y)| to_px(x, y))
                    .collect();
            if let Some(path) = polyline(&samples)? {
                out.extend(chart.env.path_item(path, None, stroke.as_ref())?);
            }
        }
        out.extend(label(chart, tl, &model, &points, end_x, frame, to_px)?);
    }
    Ok(out)
}

/// The values `trendlines` reach over the span they are drawn across, as `(lowest,
/// highest)`, or `None` when none is drawn. PowerPoint fits the value axis's automatic
/// bounds around them as around the data: the logarithmic trendline of
/// `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slide 12 falls to -3.3 at the first
/// category and the axis runs from -5.
pub(crate) fn trendline_extent(
    trendlines: &[ChartTrendline<'_>],
    points: &[(f64, f64)],
) -> Option<(f64, f64)> {
    let points = finite(points);
    let (first_x, last_x) = x_span(&points);
    let mut extent: Option<(f64, f64)> = None;
    let mut take = |v: f64| {
        if v.is_finite() {
            extent = Some(extent.map_or((v, v), |(lo, hi)| (lo.min(v), hi.max(v))));
        }
    };
    for tl in trendlines.iter().take(MAX_TRENDLINES) {
        if tl.trendline_type == TrendlineType::MovingAvg {
            for (_, v) in compute_moving_average(&points, tl.period.unwrap_or(2))
                .into_iter()
                .flatten()
            {
                take(v);
            }
            continue;
        }
        let Some(model) = build_model(tl, &points) else {
            continue;
        };
        let start_x = first_x - tl.backward.unwrap_or(0.0).max(0.0);
        let end_x = last_x + tl.forward.unwrap_or(0.0).max(0.0);
        for (_, v) in sample_curve(start_x, end_x, 2.0 * EXTENT_SAMPLES, |x| model.predict(x)) {
            take(v);
        }
    }
    extent
}

/// The line a trendline is drawn in: its own `a:ln` where it states one, else a 1.5 px
/// line in the series' colour at 80% opacity dashed 4 px on and 3 off.
pub(crate) fn stroke(
    chart: &Chart<'_, '_>,
    tl: &ChartTrendline<'_>,
    color: &ResolvedColor,
) -> Result<Option<OutlineSpec>, RenderError> {
    Ok(match chart.env.drawn_outline(tl.line)? {
        Some(outline) => line_or(Some(&outline), *color, 1.5),
        None => {
            let mut line = plain_line(ResolvedColor::new(color.rgb, color.alpha * 0.8), 1.5);
            line.custom_dash = Some(vec![4.0 / 1.5, 3.0 / 1.5]);
            Some(line)
        }
    })
}

/// The name a trendline carries in the legend: its own `c:name`, or the kind of curve and
/// the series it fits, as PowerPoint names an unnamed trendline ("Linear (Sales)", "3 per.
/// Mov. Avg. (Orders)"), in English.
pub(crate) fn legend_name(tl: &ChartTrendline<'_>, series: &str) -> String {
    if let Some(name) = tl.name.as_deref().filter(|n| !n.is_empty()) {
        return name.to_string();
    }
    let kind = match tl.trendline_type {
        TrendlineType::Linear => "Linear".to_string(),
        TrendlineType::Exp => "Expon.".to_string(),
        TrendlineType::Log => "Log.".to_string(),
        TrendlineType::Poly => "Poly.".to_string(),
        TrendlineType::Power => "Power".to_string(),
        TrendlineType::MovingAvg => format!("{} per. Mov. Avg.", tl.period.unwrap_or(2)),
    };
    format!("{kind} ({series})")
}

/// The colour and size of a trendline's label: 595959 at 11 px, its raised runs at
/// 7.33 px.
const LABEL_COLOR: Rgb = Rgb::new(0x59, 0x59, 0x59);
const LABEL_PX: f64 = 11.0;
const RAISED_PX: f64 = 7.33;

/// The equation and the R squared `c:dispEq` and `c:dispRSqr` ask for, where
/// `c:trendlineLbl` places them, ending 4 px right of and 6 px above the curve's end.
fn label(
    chart: &Chart<'_, '_>,
    tl: &ChartTrendline<'_>,
    model: &Model,
    points: &[(f64, f64)],
    end_x: f64,
    frame: (f64, f64),
    to_px: &mut dyn FnMut(f64, f64) -> (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let show_equation = tl.display_equation.unwrap_or(false);
    let show_r_squared = tl.display_r_squared.unwrap_or(false);
    let typed = tl.label.as_ref().and_then(|l| l.text).map(text_body_text);
    if !show_equation && !show_r_squared && typed.is_none() {
        return Ok(Vec::new());
    }
    let runs: Vec<(String, bool)> = if let Some(text) = typed {
        vec![(text, false)]
    } else {
        let mut runs: Vec<(String, bool)> = Vec::new();
        let numbers = Numbers {
            code: tl
                .label
                .as_ref()
                .and_then(|l| l.number_format.as_ref())
                .map(|f| f.format_code.as_str()),
        };
        if show_equation {
            runs.extend(model.equation(&numbers));
        }
        if show_r_squared {
            if !runs.is_empty() {
                runs.push(("  ".to_owned(), false));
            }
            runs.push((
                format!("R² = {}", numbers.write(r_squared(model, points))),
                false,
            ));
        }
        runs
    };
    if runs.iter().all(|(text, _)| text.is_empty()) {
        return Ok(Vec::new());
    }
    let (ax, ay) = to_px(end_x, model.predict(end_x));
    let placed = resolve_layout(
        tl.label.as_ref().and_then(|l| l.layout.as_ref()),
        frame.0,
        frame.1,
        Rect {
            x: ax + 4.0,
            y: ay - 6.0,
            w: 0.0,
            h: 0.0,
        },
    );
    let look = TextLook {
        size_pt: LABEL_PX * 0.75,
        face: None,
        ea_face: chart.env.theme.minor_ea_face.clone(),
        bold: false,
        italic: false,
        underline: false,
        color: ResolvedColor::opaque(LABEL_COLOR),
        lang: chart.env.theme.lang.clone(),
    };
    let line = runs
        .into_iter()
        .map(|(text, raised)| {
            let mut run = super::text::measured(&look).run(text);
            if raised {
                run.run.props.font_size = Some(Pt::new(RAISED_PX * 0.75));
                run.run.props.baseline = 30.0;
            }
            run
        })
        .collect();
    let text = ChartText { lines: vec![line] };
    // The box lies around the text, which ends at the anchor on its baseline.
    let width = chart.text_width(&text);
    let ascent = chart.title_ascent(&text);
    let line_box = Rect::new(
        placed.x - width,
        placed.y - ascent,
        width,
        chart.title_height(&text),
    );
    let mut out = match tl.label.as_ref() {
        Some(l) => text_box(chart, &l.look, padded(line_box, 0.0))?,
        None => Vec::new(),
    };
    out.extend(chart.text(&text, (placed.x, placed.y), Anchor::End, None)?);
    Ok(out)
}

/// The moving average as `(x, y)` points, drawn as one path of a segment per pair of
/// consecutive points.
fn moving_average(
    chart: &Chart<'_, '_>,
    ma: &[Option<(f64, f64)>],
    stroke: Option<&OutlineSpec>,
    to_px: &mut dyn FnMut(f64, f64) -> (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let mut prev: Option<(f64, f64)> = None;
    let mut b = slideglance_draw::PathBuilder::new();
    let mut any = false;
    for point in ma {
        let Some((x, y)) = point else {
            prev = None;
            continue;
        };
        let pt = to_px(*x, *y);
        if let Some((px, py)) = prev {
            b.move_to(px, py).line_to(pt.0, pt.1);
            any = true;
        }
        prev = Some(pt);
    }
    if !any {
        return Ok(Vec::new());
    }
    Ok(chart
        .env
        .path_item(b.finish()?, None, stroke)?
        .into_iter()
        .collect())
}

#[cfg(test)]
mod tests;
