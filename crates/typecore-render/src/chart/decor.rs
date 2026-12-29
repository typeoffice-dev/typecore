//! The lines and bars a chart draws around its plot.
//!
//! `c:dropLines`, `c:hiLowLines` and `c:upDownBars` join points a series has already placed,
//! so each of these takes the pixel positions the caller computed rather than recomputing
//! the scale. `c:dTable` is drawn by [`crate::chart::table`].

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::Item;
use typecore_model::chart::{ChartLines, ChartSurface, ChartUpDownBars};

use crate::chart::common::within::series_box;
use crate::chart::context::Chart;
use crate::chart::paint::{line_or, rect_path, segment, solid};
use crate::chart::scale::Rect;
use crate::chart::snap;
use crate::error::RenderError;
use crate::spec::{FillSpec, OutlineSpec};

/// One row of plotted points: `points[series][category]`, `None` where a series has none.
pub(crate) type PlottedPoints = [Vec<Option<(f64, f64)>>];

/// `c:dropLines`: from the highest point of each category straight down to the axis at `axis_y`, and up
/// to it from the lowest where one stands under it. Lines stating none are the chart's other unstated ones,
/// which the caller passes as `default` and `default_px`
/// (`testing/powerpoint-probes/chart-drawing`, `layers`).
pub(crate) fn drop_lines(
    chart: &Chart<'_, '_>,
    lines: &ChartLines<'_>,
    points: &PlottedPoints,
    axis_y: f64,
    default: ResolvedColor,
    default_px: f64,
) -> Result<Vec<Item>, RenderError> {
    let stated = chart.env.outline(lines.line)?;
    let line = line_or(stated.as_ref(), default, default_px);
    let mut out = Vec::new();
    let categories = points.iter().map(Vec::len).max().unwrap_or(0);
    for c in 0..categories {
        let held = points.iter().filter_map(|series| *series.get(c)?);
        let ends = held.fold(None, |ends: Option<(f64, f64, f64)>, (x, y)| {
            let (_, top, foot) = ends.unwrap_or((x, axis_y, axis_y));
            Some((x, top.min(y), foot.max(y)))
        });
        if let Some((x, top, foot)) = ends {
            let path = segment(x, top, x, foot)?;
            out.extend(chart.env.path_item(path, None, line.as_ref())?);
        }
    }
    Ok(out)
}

/// `c:hiLowLines`: from the lowest to the highest point of each category, over every
/// series.
///
/// PowerPoint for Mac 16.113 drew a `c:hiLowLines` stating no line as the chart's other
/// unstated lines, `tx1` as wide as the theme's first line style, which the caller passes
/// as `default` and `default_px`, and joined the extremes whichever series held them: an
/// open-high-low-close category whose open stood above its high ran from the open.
pub(crate) fn hi_low_lines(
    chart: &Chart<'_, '_>,
    lines: &ChartLines<'_>,
    points: &PlottedPoints,
    plot: (f64, f64, f64, f64),
    default: ResolvedColor,
    default_px: f64,
) -> Result<Vec<Item>, RenderError> {
    let stated = chart.env.outline(lines.line)?;
    let line = line_or(stated.as_ref(), default, default_px);
    let mut out = Vec::new();
    let categories = points.iter().map(Vec::len).max().unwrap_or(0);
    for c in 0..categories {
        let mut x = None;
        let mut low = f64::NEG_INFINITY;
        let mut high = f64::INFINITY;
        for series_points in points {
            if let Some(Some((px, py))) = series_points.get(c) {
                x.get_or_insert(*px);
                // y grows downward, so the visual high point is the smallest y.
                low = low.max(*py);
                high = high.min(*py);
            }
        }
        let (Some(px), true) = (x, low.is_finite() && high.is_finite()) else {
            continue;
        };
        if (low - high).abs() < 1e-9 {
            continue;
        }
        let drawn = chart
            .env
            .path_item(segment(px, high, px, low)?, None, line.as_ref())?;
        // A chart build shows a category's high-low line with the first series' point
        // (PowerPoint 16.114, `testing/vrt/cases/playback-graphics`: a stock chart built by
        // series drew every line with the high markers, by category each with its markers).
        let drawn = drawn.into_iter().collect();
        out.extend(chart.mark_within((0, Some(c), "v"), drawn, series_box(plot))?);
    }
    Ok(out)
}

/// Where the up and the down bars of a chart may stand across its plot, px.
pub(crate) struct BarsAcross<'a> {
    /// The width of a category's slot.
    pub slot: f64,
    /// The left and the right of the plot.
    pub sides: (f64, f64),
    /// The middle of the slot a point of a series stands in, by the number of the point.
    pub middle: &'a dyn Fn(usize) -> f64,
}

/// `c:upDownBars`: the bar between the first and the last series of each category, filled
/// one way when the last value is the higher and the other way when it is the lower. A category
/// where either has no point has no bar. Every up bar stands under every down bar, and the outlines of
/// either over their fills. A bar whose points stand nearer to one of the sides of the plot than half of
/// its width stands against that side, as wide as the others, and one whose points lie past it is not drawn
/// (`testing/powerpoint-probes/chart-drawing`, `layers`).
pub(crate) fn up_down_bars(
    chart: &Chart<'_, '_>,
    bars: &ChartUpDownBars<'_>,
    points: &PlottedPoints,
    across: &BarsAcross<'_>,
    default: ResolvedColor,
    default_px: f64,
) -> Result<Vec<Item>, RenderError> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Ok(Vec::new());
    };
    // `c:gapWidth` is a percentage of the bar's own width, so the bar takes the slot
    // divided by one plus that fraction.
    let gap = bars.gap_width.unwrap_or(150.0).max(0.0);
    let wide = (across.slot / (1.0 + gap / 100.0)).max(1.0);
    // PowerPoint for Mac 16.113 filled an up bar stating nothing F9F9F9 and a down bar
    // 3F3F3F, each outlined as the chart's other unstated lines are, `tx1` as wide as the
    // theme's first line style.
    let up = surface(
        chart,
        bars.up_bars.as_ref(),
        Rgb::new(0xF9, 0xF9, 0xF9),
        default,
        default_px,
    )?;
    let down = surface(
        chart,
        bars.down_bars.as_ref(),
        Rgb::new(0x3F, 0x3F, 0x3F),
        default,
        default_px,
    )?;
    let (left, right) = across.sides;
    let (mut rising, mut falling) = (Vec::new(), Vec::new());
    for (point, (from, to)) in first.iter().zip(last).enumerate() {
        let (Some((_, from)), Some((_, to))) = (from, to) else {
            continue;
        };
        let middle = (across.middle)(point);
        let stands = (left - 1e-3..=right + 1e-3).contains(&middle);
        if !stands || (to - from).abs() < 1e-9 {
            continue;
        }
        let at = (middle - wide / 2.0).min(right - wide).max(left);
        let bar = Rect::new(at, from.min(*to), wide, (from - to).abs());
        // The last value is higher on screen when its y is smaller.
        let bars = if to < from { &mut rising } else { &mut falling };
        bars.push(bar);
    }
    let furthest = |of: fn(&Rect) -> f64, pick: fn(f64, f64) -> f64| {
        rising.iter().chain(&falling).map(of).reduce(pick)
    };
    let (Some(left), Some(right), Some(top)) = (
        furthest(|bar| bar.x, f64::min),
        furthest(|bar| bar.x + bar.w, f64::max),
        furthest(|bar| bar.y, f64::min),
    ) else {
        return Ok(Vec::new());
    };
    let (env, mut out) = (&chart.env, Vec::new());
    for (bars, (fill, line)) in [(&rising, &up), (&falling, &down)] {
        let bars = on_the_grid(bars, (left, right), top);
        for bar in &bars {
            out.extend(env.path_item(rect_path(*bar)?, Some(fill), None)?);
        }
        for bar in &bars {
            out.extend(env.path_item(rect_path(*bar)?, None, line.as_ref())?);
        }
    }
    Ok(out)
}

/// `bars`, which all rise or all fall, with their sides on the grid of the positions in a chart, but for the
/// ones that reach furthest, which stay where they are: the `ends` across the plot and the `top` of all up and
/// down bars of the chart, and the foot of these. PowerPoint 16.114 drew them so
/// (`testing/powerpoint-probes/chart-drawing`, `layers`).
fn on_the_grid(bars: &[Rect], ends: (f64, f64), top: f64) -> Vec<Rect> {
    let feet = bars.iter().map(|bar| bar.y + bar.h);
    let foot = feet.fold(f64::NEG_INFINITY, f64::max);
    let along = |from: f64, size: f64, place: &dyn Fn(f64) -> f64| {
        let start = place(from);
        (start, (place(from + size) - start).max(0.0))
    };
    bars.iter()
        .map(|bar| {
            let (x, w) = along(bar.x, bar.w, &|x| snap::along_x(x, ends.0, ends.1));
            let (y, h) = along(bar.y, bar.h, &|y| snap::along_y(y, top, foot));
            Rect::new(x, y, w, h)
        })
        .collect()
}

/// The fill and line of a `c:upBars` or `c:downBars` surface: its solid fill, else
/// `default_rgb`, and its line, else a `default` line `default_px` wide.
fn surface(
    chart: &Chart<'_, '_>,
    surface: Option<&ChartSurface<'_>>,
    default_rgb: Rgb,
    default: ResolvedColor,
    default_px: f64,
) -> Result<(FillSpec, Option<OutlineSpec>), RenderError> {
    let color = match chart.env.fill(surface.and_then(|s| s.look.fill))? {
        Some(FillSpec::Solid(color)) => color,
        _ => ResolvedColor::opaque(default_rgb),
    };
    let stated = chart.env.outline(surface.and_then(|s| s.look.line))?;
    Ok((solid(color), line_or(stated.as_ref(), default, default_px)))
}

#[cfg(test)]
mod tests;
