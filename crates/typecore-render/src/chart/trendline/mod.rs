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
//! Along a date axis a point stands at the number of its slot and the fit is made over the days: months are
//! as long as they are ([`Fitted::over`]).
//!
//! A curve is drawn as a polyline sampled every two pixels along its X span. `c:forward`
//! and `c:backward` run the fitted curve past the data at either end, `c:intercept` forces
//! it through `(0, intercept)`, and `c:dispEq` and `c:dispRSqr` draw the equation and the
//! R squared beside it. What a trendline does not state of its line it takes as the chart's
//! other unstated lines do.

mod fit;

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{Item, PathBuilder};
use typecore_model::chart::{ChartTrendline, TrendlineType};
use typecore_text::chart::{ChartText, TextLook};
use typecore_text::drawn::label::Anchor;
use typecore_units::Pt;

use super::common::axis::{unstated_line_color, unstated_line_px};
use super::common::colors::text_body_text;
use super::common::within::within;
use super::context::Chart;
use super::frame::text_box;
use super::layout::axes::padded;
use super::paint::{line_or, polyline, segment};
use super::scale::{Rect, resolve_layout};
use crate::error::RenderError;
use crate::spec::OutlineSpec;
use crate::spec::line::{Cap, Join};
use crate::ui_language::filled;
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

/// The points a trendline is fitted to.
#[derive(Clone, Copy)]
pub(crate) struct Fitted<'a> {
    /// Where each stands along the axis the curve runs along, and its value.
    pub points: &'a [(f64, f64)],
    /// The number the fit is made over at a place along that axis: the place itself but on a date axis, whose
    /// slots may be months or years, and whose curves run by the days.
    ///
    /// PowerPoint 16.114 for Mac (`testing/powerpoint-probes/chart-drawing`, `forecasts`): the straight
    /// line of values on the first of six months, run 0.4 to 2 months on, was that of the least squares over
    /// their days, 12.4 days past the first of May where it ran 0.4 months on.
    pub over: &'a dyn Fn(f64) -> f64,
}

impl<'a> Fitted<'a> {
    /// `points` fitted over the places they stand at.
    pub(crate) fn along(points: &'a [(f64, f64)]) -> Self {
        Self {
            points,
            over: &|place| place,
        }
    }

    /// Its finite points, and the same as the fit is made over them.
    fn finite(&self) -> [Vec<(f64, f64)>; 2] {
        let points = finite(self.points);
        let over = points.iter().map(|(x, y)| ((self.over)(*x), *y)).collect();
        [points, over]
    }
}

/// The trendlines of one cartesian series, whose points `fitted` holds; `to_px` maps a place along the axis and
/// a value to plot pixels.
pub(crate) fn trendlines(
    chart: &Chart<'_, '_>,
    trendlines: &[ChartTrendline<'_>],
    fitted: Fitted<'_>,
    (frame, plot): ((f64, f64), (f64, f64, f64, f64)),
    to_px: &mut dyn FnMut(f64, f64) -> (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let mut out = Vec::new();
    let [points, over] = fitted.finite();
    if trendlines.is_empty() || points.is_empty() {
        return Ok(out);
    }
    let (first_x, last_x) = x_span(&points);
    for tl in trendlines.iter().take(MAX_TRENDLINES) {
        let stroke = stroke(chart, tl)?;
        if tl.trendline_type == TrendlineType::MovingAvg {
            let ma = compute_moving_average(&points, tl.period.unwrap_or(2));
            let line = moving_average(chart, &ma, stroke.as_ref(), to_px)?;
            out.extend(within(line, plot)?);
            continue;
        }
        let Some(model) = build_model(tl, &over) else {
            continue;
        };
        let value = |place: f64| model.predict((fitted.over)(place));
        let (start_x, end_x) = run(tl, (first_x, last_x));
        let mut line = None;
        if matches!(model, Model::Linear { .. }) {
            let (sx, sy) = to_px(start_x, value(start_x));
            let (ex, ey) = to_px(end_x, value(end_x));
            line = chart
                .env
                .path_item(segment(sx, sy, ex, ey)?, None, stroke.as_ref())?;
        } else {
            let span_px = (to_px(end_x, 0.0).0 - to_px(start_x, 0.0).0).abs();
            let samples: Vec<(f64, f64)> = sample_curve(start_x, end_x, span_px, value)
                .into_iter()
                .map(|(x, y)| to_px(x, y))
                .collect();
            if let Some(path) = polyline(&samples)? {
                line = chart.env.path_item(path, None, stroke.as_ref())?;
            }
        }
        out.extend(within(line.into_iter().collect(), plot)?);
        let end = to_px(end_x, value(end_x));
        out.extend(label(chart, tl, (&model, &over), end, frame)?);
    }
    Ok(out)
}

/// Where the curve of `tl` starts and ends across the plot, fitted to points from `first` to `last`.
fn run(tl: &ChartTrendline<'_>, (first, last): (f64, f64)) -> (f64, f64) {
    let past = |stated: Option<f64>| stated.unwrap_or(0.0).max(0.0);
    (first - past(tl.backward), last + past(tl.forward))
}

/// Where the first of `trendlines` starts across the plot and the last ends, `None` when none is drawn.
pub(crate) fn run_across(
    trendlines: &[ChartTrendline<'_>],
    points: &[(f64, f64)],
) -> Option<(f64, f64)> {
    let points = finite(points);
    let span = x_span(&points);
    trendlines
        .iter()
        .take(MAX_TRENDLINES)
        .filter(|tl| !points.is_empty() && tl.trendline_type != TrendlineType::MovingAvg)
        .map(|tl| run(tl, span))
        .reduce(|(low, high), (start, end)| (low.min(start), high.max(end)))
}

/// The values `trendlines` reach over the span they are drawn across, as `(lowest,
/// highest)`, or `None` when none is drawn. PowerPoint fits the value axis's automatic
/// bounds around them as around the data: the logarithmic trendline of
/// `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slide 12 falls to -3.3 at the first
/// category and the axis runs from -5.
pub(crate) fn trendline_extent(
    trendlines: &[ChartTrendline<'_>],
    fitted: Fitted<'_>,
) -> Option<(f64, f64)> {
    let [points, over] = fitted.finite();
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
        let Some(model) = build_model(tl, &over) else {
            continue;
        };
        let (start_x, end_x) = run(tl, (first_x, last_x));
        let value = |place: f64| model.predict((fitted.over)(place));
        for (_, v) in sample_curve(start_x, end_x, 2.0 * EXTENT_SAMPLES, value) {
            take(v);
        }
    }
    extent
}

/// The line a trendline is drawn in: its own, what it does not state as the chart's other unstated
/// lines have it, with round ends and corners where it states no others.
///
/// PowerPoint 16.114 for Mac (`testing/powerpoint-probes/side-legend`) drew the trendline of a blue
/// series black and solid, as wide as the theme's first line style, where it stated no line.
pub(crate) fn stroke(
    chart: &Chart<'_, '_>,
    tl: &ChartTrendline<'_>,
) -> Result<Option<OutlineSpec>, RenderError> {
    let stated = chart.env.outline(tl.line)?;
    let line = line_or(
        stated.as_ref(),
        unstated_line_color(chart),
        unstated_line_px(chart),
    );
    Ok(line.map(|line| OutlineSpec {
        cap: line.cap.or(Some(Cap::Round)),
        join: line.join.or(Some(Join::Round)),
        ..line
    }))
}

/// The name a trendline carries in the legend: its own `c:name`, or the kind of curve and
/// the series it fits, as PowerPoint names an unnamed trendline ("Linear (Sales)", "3 per.
/// Mov. Avg. (Orders)"), in the chart's own language ([`Chart::own_language`]).
///
/// PowerPoint 16.114 for Mac wrote those names in its interface's language
/// (`testing/powerpoint-probes/side-legend`).
pub(crate) fn legend_name(chart: &Chart<'_, '_>, tl: &ChartTrendline<'_>, series: &str) -> String {
    if let Some(name) = tl.name.as_deref().filter(|n| !n.is_empty()) {
        return name.to_string();
    }
    let kind = match tl.trendline_type {
        TrendlineType::Linear => "chart-trendline-linear",
        TrendlineType::Exp => "chart-trendline-exp",
        TrendlineType::Log => "chart-trendline-log",
        TrendlineType::Poly => "chart-trendline-poly",
        TrendlineType::Power => "chart-trendline-power",
        TrendlineType::MovingAvg => "chart-trendline-movingAvg",
    };
    let period = tl.period.unwrap_or(2).to_string();
    let values = [("series", series), ("period", &period)];
    filled(chart.own_language(), kind, &values)
}

/// The colour and size of a trendline's label: 595959 at 11 px, its raised runs at
/// 7.33 px.
const LABEL_COLOR: Rgb = Rgb::new(0x59, 0x59, 0x59);
const LABEL_PX: f64 = 11.0;
const RAISED_PX: f64 = 7.33;

/// The equation and the R squared `c:dispEq` and `c:dispRSqr` ask for of `model`, the fit of `points`, where
/// `c:trendlineLbl` places them, ending 4 px right of and 6 px above the curve's `end`.
fn label(
    chart: &Chart<'_, '_>,
    tl: &ChartTrendline<'_>,
    (model, points): (&Model, &[(f64, f64)]),
    end: (f64, f64),
    frame: (f64, f64),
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
    let placed = resolve_layout(
        tl.label.as_ref().and_then(|l| l.layout.as_ref()),
        frame.0,
        frame.1,
        Rect {
            x: end.0 + 4.0,
            y: end.1 - 6.0,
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
        Some(l) => text_box(chart, &l.look, padded(line_box))?,
        None => Vec::new(),
    };
    out.extend(chart.text(&text, (placed.x, placed.y), Anchor::End, None)?);
    Ok(out)
}

/// The moving average as `(x, y)` points, drawn as one path: a line through every run of them.
fn moving_average(
    chart: &Chart<'_, '_>,
    ma: &[Option<(f64, f64)>],
    stroke: Option<&OutlineSpec>,
    to_px: &mut dyn FnMut(f64, f64) -> (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let mut path = PathBuilder::new();
    let mut any = false;
    for run in ma.split(Option::is_none) {
        let mut points = run.iter().flatten().map(|(x, y)| to_px(*x, *y));
        let (Some(first), Some(second)) = (points.next(), points.next()) else {
            continue;
        };
        path.move_to(first.0, first.1).line_to(second.0, second.1);
        for (x, y) in points {
            path.line_to(x, y);
        }
        any = true;
    }
    if !any {
        return Ok(Vec::new());
    }
    Ok(chart
        .env
        .path_item(path.finish()?, None, stroke)?
        .into_iter()
        .collect())
}

#[cfg(test)]
mod tests;
