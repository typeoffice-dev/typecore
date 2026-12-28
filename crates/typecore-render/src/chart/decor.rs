//! The lines and bars a chart draws around its plot.
//!
//! `c:dropLines`, `c:hiLowLines` and `c:upDownBars` join points a series has already placed,
//! so each of these takes the pixel positions the caller computed rather than recomputing
//! the scale. `c:dTable` is drawn by [`crate::chart::table`].

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::Item;
use typecore_model::chart::{ChartLines, ChartSurface, ChartUpDownBars};

use crate::chart::context::Chart;
use crate::chart::paint::{line_or, rect_path, segment, solid};
use crate::chart::scale::Rect;
use crate::error::RenderError;
use crate::spec::{FillSpec, OutlineSpec};

/// The colour of a drop line stating none.
const UNSTATED_DROP_LINE: Rgb = Rgb::new(0xBF, 0xBF, 0xBF);

/// One row of plotted points: `points[series][category]`, `None` where a series has none.
pub(crate) type PlottedPoints = [Vec<Option<(f64, f64)>>];

/// `c:dropLines`: from every point straight down to the axis at `axis_y`.
pub(crate) fn drop_lines(
    chart: &Chart<'_, '_>,
    lines: &ChartLines<'_>,
    points: &PlottedPoints,
    axis_y: f64,
) -> Result<Vec<Item>, RenderError> {
    let stated = chart.env.outline(lines.line)?;
    let line = line_or(
        stated.as_ref(),
        ResolvedColor::opaque(UNSTATED_DROP_LINE),
        1.0,
    );
    let mut out = Vec::new();
    for series_points in points {
        for (px, py) in series_points.iter().flatten() {
            out.extend(chart.env.path_item(
                segment(*px, *py, *px, axis_y)?,
                None,
                line.as_ref(),
            )?);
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
        out.extend(
            chart
                .env
                .mark(0, Some(c), "v", drawn.into_iter().collect())?,
        );
    }
    Ok(out)
}

/// `c:upDownBars`: the bar between the first and the last series of each category, filled
/// one way when the last value is the higher and the other way when it is the lower. A category
/// where either has no point has no bar.
pub(crate) fn up_down_bars(
    chart: &Chart<'_, '_>,
    bars: &ChartUpDownBars<'_>,
    points: &PlottedPoints,
    slot_w: f64,
    default: ResolvedColor,
    default_px: f64,
) -> Result<Vec<Item>, RenderError> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return Ok(Vec::new());
    };
    // `c:gapWidth` is a percentage of the bar's own width, so the bar takes the slot
    // divided by one plus that fraction.
    let gap = bars.gap_width.unwrap_or(150.0).max(0.0);
    let bar_w = (slot_w / (1.0 + gap / 100.0)).max(1.0);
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
    let mut out = Vec::new();
    for (from, to) in first.iter().zip(last) {
        let (Some((fx, fy)), Some((_, ly))) = (from, to) else {
            continue;
        };
        if (ly - fy).abs() < 1e-9 {
            continue;
        }
        // The last value is higher on screen when its y is smaller.
        let rising = *ly < *fy;
        let top = fy.min(*ly);
        let height = (fy - ly).abs();
        let (fill, line) = if rising { &up } else { &down };
        let rect = Rect::new(fx - bar_w / 2.0, top, bar_w, height);
        out.extend(
            chart
                .env
                .path_item(rect_path(rect)?, Some(fill), line.as_ref())?,
        );
    }
    Ok(out)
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
