//! `c:marker` symbols.
//!
//! A marker is drawn at every point of a line, scatter, radar or stock series. Each
//! `ST_MarkerStyle` that names a shape is drawn as that shape; `none` draws nothing, `auto`
//! or no symbol takes the symbol PowerPoint gives the series' place (none on a `filled`
//! radar), and `picture` draws the marker's own `a:blipFill` picture.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::kurbo::{Circle, Shape as _};
use typecore_draw::{Item, Path, PathBuilder};
use typecore_model::chart::{ChartMarker, ChartSeries, MarkerSymbol};

use super::common::axis::{unstated_line_color, unstated_line_px};
use super::common::colors::{point_color, varies_by_point};
use super::common::pt_px;
use super::context::Chart;
use super::paint::{line_or, polygon, rect_path, solid};
use super::scale::Rect;
use crate::error::RenderError;
use crate::spec::{FillSpec, OutlineSpec};

/// A line segment from one point to another, px.
type Segment = ((f64, f64), (f64, f64));

/// The symbols a line or scatter series takes, one per series in turn, where its marker
/// states none: PowerPoint 16.113 for Mac gave eleven such series a diamond, a square, a
/// triangle, an x, a star, a circle, a plus, a dot and a dash, then a diamond and a square
/// again.
pub(crate) const AUTO_SYMBOLS: [MarkerSymbol; 9] = [
    MarkerSymbol::Diamond,
    MarkerSymbol::Square,
    MarkerSymbol::Triangle,
    MarkerSymbol::X,
    MarkerSymbol::Star,
    MarkerSymbol::Circle,
    MarkerSymbol::Plus,
    MarkerSymbol::Dot,
    MarkerSymbol::Dash,
];

/// How wide, in points, PowerPoint 16.113 for Mac drew a marker stating no size, against
/// the width in points of its series' line: measured on line charts under first line styles
/// of 0.25 to 3 pt, with no `c:style`, under styles 2, 9, 17 and 33, and on a series
/// stating a 6 pt line, each width the mean of the diamond and the square drawn. Widths
/// between two rows are read off the straight line joining them; outside the table, the
/// nearest row.
const AUTO_MARKER_PT: [(f64, f64); 12] = [
    (0.75, 3.84),
    (1.25, 4.8),
    (1.5, 5.88),
    (2.25, 6.84),
    (3.0, 9.12),
    (3.75, 9.96),
    (4.5, 12.0),
    (5.0, 12.96),
    (6.0, 15.0),
    (7.5, 17.88),
    (9.0, 21.0),
    (10.0, 23.04),
];

/// The width, in points, of a marker stating no size on a series whose line is `line_pt`
/// wide.
pub(crate) fn auto_marker_pt(line_pt: f64) -> f64 {
    let (first, last) = (AUTO_MARKER_PT[0], AUTO_MARKER_PT[AUTO_MARKER_PT.len() - 1]);
    if line_pt <= first.0 {
        return first.1;
    }
    AUTO_MARKER_PT
        .windows(2)
        .find(|pair| line_pt <= pair[1].0)
        .map_or(last.1, |pair| {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            y0 + (y1 - y0) * (line_pt - x0) / (x1 - x0)
        })
}

/// How a chart's built-in style draws a marker stating no symbol: filled under no style and
/// styles 1 to 16 and 33 to 40, as outlines with no fill under 17 to 24, and not at all
/// under 25 to 32 and 41 to 48, in the plot and the legend alike (PowerPoint 16.113 for Mac,
/// line and radar charts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StyleMarkers {
    Filled,
    Hollow,
    Hidden,
}

impl StyleMarkers {
    /// The markers `style` draws.
    pub(crate) fn of(style: Option<u32>) -> Self {
        match style {
            Some(17..=24) => Self::Hollow,
            Some(25..=32 | 41..=48) => Self::Hidden,
            _ => Self::Filled,
        }
    }
}

/// How one series' markers are drawn where they state nothing: the symbol for its place,
/// the size its line width gives, its automatic colour, an outline in that colour as wide
/// as the chart's unstated lines, and what the chart's style does with them.
///
/// A marker stating no fill took the series' automatic colour even where the series' own
/// `c:spPr` stated another (PowerPoint 16.113 for Mac: a third series stating `70AD47` drew
/// `A5A5A5` markers), stated symbols and sizes included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MarkerLook {
    pub symbol: MarkerSymbol,
    /// The width of a marker stating no size, in points.
    pub size_pt: f64,
    /// The fill and outline colour of a marker stating none.
    pub color: ResolvedColor,
    /// The outline width, px, of a marker stating none.
    pub outline_px: f64,
    pub style: StyleMarkers,
}

impl MarkerLook {
    /// The look of `series`, the one at `index` in the chart's series: its `c:idx` chooses
    /// the symbol and the colour where it states one, its place in the list where it does
    /// not.
    pub(crate) fn of(chart: &Chart<'_, '_>, index: usize, series: &ChartSeries<'_>) -> Self {
        let line_px = chart.series_line_px(series);
        let slot = series.index.map_or(index, |i| i as usize);
        Self {
            symbol: AUTO_SYMBOLS[slot % AUTO_SYMBOLS.len()],
            size_pt: auto_marker_pt(line_px * 72.0 / 96.0),
            color: series.automatic,
            outline_px: unstated_line_px(chart),
            style: StyleMarkers::of(chart.style),
        }
    }

    /// This look of `series` at its point `index`: where the points vary, the symbol and the colour
    /// of the series in that place of as many series as it has points. PowerPoint 16.114 for Mac gave
    /// the points of the only series of a line, a scatter and a radar chart a diamond, a square, a
    /// triangle and an x in the first four accents (`testing/powerpoint-probes/side-legend`).
    pub(crate) fn at(self, chart: &Chart<'_, '_>, series: &ChartSeries<'_>, index: usize) -> Self {
        if !varies_by_point(chart, series) {
            return self;
        }
        Self {
            symbol: AUTO_SYMBOLS[index % AUTO_SYMBOLS.len()],
            color: point_color(chart, series, index as u32),
            ..self
        }
    }
}

/// The marker point `index` of `series` states: its own `c:marker`, with the series' symbol, size and
/// `c:spPr` where it has none, else its series'.
///
/// PowerPoint 16.114 for Mac drew a point stating a size alone in the symbol and the fill of its
/// series' marker, and one whose marker stated a fill without the line its series' marker stated
/// (`testing/powerpoint-probes/side-legend`).
pub(crate) fn point_marker<'e>(series: &ChartSeries<'e>, index: usize) -> Option<ChartMarker<'e>> {
    let own = series.data_point(index as u32).and_then(|p| p.marker);
    let (Some(own), Some(all)) = (own, series.marker) else {
        return own.or(series.marker);
    };
    Some(ChartMarker {
        symbol: own.symbol.or(all.symbol),
        size: own.size.or(all.size),
        look: own.look.or(all.look),
    })
}

/// The size, in points, a marker draws at: its own, held between 2 and 72, else the look's.
fn marker_pt(marker: Option<&ChartMarker<'_>>, look: &MarkerLook) -> f64 {
    marker
        .and_then(|m| m.size)
        .map_or(look.size_pt, |s| f64::from(s.clamp(2, 72)))
}

/// The width, in points, of the marker PowerPoint 16.114 for Mac kept a label clear of where
/// a series states the symbol `none`: the labels above a point stood 7.19 px over it with
/// every line width from 0.75 to 10 pt, as far as a 5 pt marker's would, in a line chart and
/// in a scatter chart alike (`testing/powerpoint-probes/chart-plot-area`, `scatter-labels`).
const NONE_MARKER_PT: f64 = 5.0;

/// The half-width, px, of the marker a point draws: what a label beside it keeps clear of.
/// A series stating the symbol `none` keeps its labels clear of a [`NONE_MARKER_PT`] marker;
/// 0 where the chart's style hides the marker a series states no symbol for.
pub(crate) fn label_clearance(marker: Option<&ChartMarker<'_>>, look: &MarkerLook) -> f64 {
    let size_pt = marker_pt(marker, look);
    match marker.and_then(|m| m.symbol) {
        None | Some(MarkerSymbol::Auto) if look.style == StyleMarkers::Hidden => 0.0,
        Some(MarkerSymbol::None) => NONE_MARKER_PT * 96.0 / 72.0 / 2.0,
        Some(MarkerSymbol::Picture) => size_pt / 2.0,
        _ => size_pt * 96.0 / 72.0 / 2.0,
    }
}

/// How far what [`series_marker`] draws of `marker` reaches from its point, px: half of its size and of
/// the line round it.
pub(crate) fn marker_reach(
    chart: &Chart<'_, '_>,
    marker: Option<&ChartMarker<'_>>,
    look: &MarkerLook,
) -> Result<f64, RenderError> {
    let stated = marker.and_then(|m| m.look).unwrap_or_default();
    let line = chart.env.outline(stated.line)?;
    let line_px = line.map_or(look.outline_px, |line| line.width);
    Ok((marker_pt(marker, look) * 96.0 / 72.0 + line_px) / 2.0)
}

/// One point's marker of a line or scatter series at `(cx, cy)`: what `marker` states, with
/// [`MarkerLook`] filling in what it leaves out. `max_pt` caps the width (a legend key's). A marker
/// stating `none` draws nothing, `picture` the marker's picture fill where it states one, and one
/// stating no symbol draws nothing under a style that hides such markers.
pub(crate) fn series_marker(
    chart: &Chart<'_, '_>,
    marker: Option<&ChartMarker<'_>>,
    look: &MarkerLook,
    center: (f64, f64),
    max_pt: Option<f64>,
) -> Result<Vec<Item>, RenderError> {
    let size_pt = marker_pt(marker, look);
    let size_pt = max_pt.map_or(size_pt, |cap| size_pt.min(cap));
    let symbol = match marker.and_then(|m| m.symbol) {
        None | Some(MarkerSymbol::Auto) if look.style == StyleMarkers::Hidden => {
            return Ok(Vec::new());
        }
        None | Some(MarkerSymbol::Auto) => look.symbol,
        Some(MarkerSymbol::Picture) => {
            return picture(chart, marker, center, size_pt);
        }
        Some(MarkerSymbol::None) => return Ok(Vec::new()),
        Some(stated) => stated,
    };
    let base = look.color;
    let stated = marker.and_then(|m| m.look).unwrap_or_default();
    let stated_fill = chart.env.fill(stated.fill)?;
    let fill = match &stated_fill {
        Some(FillSpec::Solid(c)) => *c,
        _ => base,
    };
    let stated_line = chart.env.outline(stated.line)?;
    let stroke = line_or(stated_line.as_ref(), base, look.outline_px);
    let fill_stated = stated_fill.is_some();
    let shown = (fill_stated || look.style != StyleMarkers::Hollow).then_some(fill);
    symbol_items(
        chart,
        symbol,
        center,
        size_pt * 96.0 / 72.0,
        shown,
        stroke.as_ref(),
    )
}

/// A `picture` marker: the marker's picture stretched over a square centred on the point.
/// PowerPoint 16 for Mac drew the 32 by 32 picture of a size 20 marker 20 px across at
/// 96 dpi (`SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slide 26), so the size reads as
/// pixels here rather than as the points a symbol's does.
fn picture(
    chart: &Chart<'_, '_>,
    marker: Option<&ChartMarker<'_>>,
    (cx, cy): (f64, f64),
    size: f64,
) -> Result<Vec<Item>, RenderError> {
    let Some(look) = marker.and_then(|m| m.look) else {
        return Ok(Vec::new());
    };
    let fill = chart.env.fill(look.fill)?;
    let Some(fill @ FillSpec::Picture(_)) = fill else {
        return Ok(Vec::new());
    };
    let rect = Rect {
        x: cx - size / 2.0,
        y: cy - size / 2.0,
        w: size,
        h: size,
    };
    Ok(chart
        .env
        .path_item(rect_path(rect)?, Some(&fill), None)?
        .into_iter()
        .collect())
}

/// One marker symbol `extent` px across, centred on `(cx, cy)`, in the shapes PowerPoint
/// 16.113 for Mac drew: the x, the star and the plus as strokes (the star an x crossed by
/// an upright), the dot a bar a fifth as tall as it is wide running from the point to half
/// the width on its right, the dash the same bar the full width.
fn symbol_items(
    chart: &Chart<'_, '_>,
    symbol: MarkerSymbol,
    (cx, cy): (f64, f64),
    extent: f64,
    fill: Option<ResolvedColor>,
    stroke: Option<&OutlineSpec>,
) -> Result<Vec<Item>, RenderError> {
    let half = extent / 2.0;
    let fill = fill.map(solid);
    let shape = |path: Option<Path>| -> Result<Vec<Item>, RenderError> {
        match path {
            Some(p) => Ok(chart
                .env
                .path_item(p, fill.as_ref(), stroke)?
                .into_iter()
                .collect()),
            None => Ok(Vec::new()),
        }
    };
    let bar = |left: f64, width: f64| {
        rect_path(Rect {
            x: left,
            y: cy - extent / 10.0,
            w: width,
            h: extent / 5.0,
        })
    };
    let lines = |segments: &[Segment]| -> Result<Vec<Item>, RenderError> {
        let mut b = PathBuilder::new();
        for ((x1, y1), (x2, y2)) in segments {
            b.move_to(*x1, *y1).line_to(*x2, *y2);
        }
        Ok(chart
            .env
            .path_item(b.finish()?, None, stroke)?
            .into_iter()
            .collect())
    };
    let diagonals = [
        ((cx + half, cy + half), (cx - half, cy - half)),
        ((cx - half, cy + half), (cx + half, cy - half)),
    ];
    let upright = ((cx, cy - half), (cx, cy + half));
    let across = ((cx - half, cy), (cx + half, cy));
    match symbol {
        MarkerSymbol::Diamond => shape(polygon(&[
            (cx, cy - half),
            (cx + half, cy),
            (cx, cy + half),
            (cx - half, cy),
        ])?),
        MarkerSymbol::Triangle => shape(polygon(&[
            (cx, cy - half),
            (cx + half, cy + half),
            (cx - half, cy + half),
        ])?),
        MarkerSymbol::Square => shape(Some(rect_path(Rect {
            x: cx - half,
            y: cy - half,
            w: extent,
            h: extent,
        })?)),
        MarkerSymbol::Circle => shape(Some(Path::from_kurbo(
            &Circle::new((cx, cy), half).to_path(0.1),
        )?)),
        MarkerSymbol::X => lines(&diagonals),
        MarkerSymbol::Star => lines(&[diagonals[0], upright, diagonals[1]]),
        MarkerSymbol::Plus => lines(&[upright, across]),
        MarkerSymbol::Dot => shape(Some(bar(cx, half)?)),
        MarkerSymbol::Dash => shape(Some(bar(cx - half, extent)?)),
        MarkerSymbol::None | MarkerSymbol::Picture | MarkerSymbol::Auto => Ok(Vec::new()),
    }
}

/// The width of the line round a negative bar and a negative bubble that state none, pt.
const INVERTED_LINE_PT: f64 = 0.75;

/// The fill and the line of a negative bar where `c:invertIfNegative` is on, and of a negative bubble
/// whatever it is: white, in the border `stated` or, without one, in a line of its own.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `bubbles`: FFFFFF in a line 0.75 pt
/// wide in 000000, whatever colour the series was filled in and though it stated no line.
pub(crate) fn inverted_look(
    chart: &Chart<'_, '_>,
    stated: Option<OutlineSpec>,
) -> (FillSpec, Option<OutlineSpec>) {
    let white = FillSpec::Solid(ResolvedColor::opaque(Rgb::new(0xFF, 0xFF, 0xFF)));
    let own = || line_or(None, unstated_line_color(chart), pt_px(INVERTED_LINE_PT));
    (white, stated.or_else(own))
}

#[cfg(test)]
mod tests;
