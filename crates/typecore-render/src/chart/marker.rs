//! `c:marker` symbols.
//!
//! A marker is drawn at every point of a line, scatter, radar or stock series. Each
//! `ST_MarkerStyle` that names a shape is drawn as that shape; `none` draws nothing, `auto`
//! or no symbol takes the symbol PowerPoint gives the series' place (none on a `filled`
//! radar), and `picture` draws the marker's own `a:blipFill` picture as large as it is.

use std::borrow::Cow;

use typecore_color::ResolvedColor;
use typecore_draw::kurbo::{Circle, Shape as _};
use typecore_draw::{Item, Path, PathBuilder};
use typecore_model::chart::{ChartMarker, ChartSeries, MarkerSymbol, ShapeLook};
use typecore_model::resolve::Fill;

use super::common::axis::unstated_line_px;
use super::common::colors::{point_color, varies_by_point};
use super::common::pt_px;
use super::context::Chart;
use super::dress::{Dress, Figure};
use super::paint::{line_or, polygon, solid};
use super::scale::Rect;
use crate::error::RenderError;
use crate::spec::FillSpec;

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

/// The marker of a point of a series, ready to be drawn wherever the point stands.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Marker {
    /// The shape it is drawn as; `None` for one that is not drawn.
    symbol: Option<MarkerSymbol>,
    /// Its width and its height, px; those a label keeps clear of where it is not drawn.
    size: (f64, f64),
    dress: Dress,
}

impl Marker {
    /// The marker that states `stated`, with `look` in the place of what it leaves out.
    ///
    /// One of the symbol `picture` is its picture at the size it has when nothing scales it, whatever
    /// `c:size` says, and nothing where it states no picture: PowerPoint 16.114 for Mac drew a picture of
    /// 64 by 64 px at 144 dpi 32 pt across at seven sizes from 2 to 72, and ones of 16 to 256 px and of 72
    /// to 300 dpi, wide, tall and cropped as large as they are (`testing/powerpoint-probes/chart-styles`,
    /// `symbols`).
    pub(crate) fn of(
        chart: &Chart<'_, '_>,
        stated: Option<&ChartMarker<'_>>,
        look: &MarkerLook,
    ) -> Result<Self, RenderError> {
        let own = stated.and_then(|marker| marker.look).unwrap_or_default();
        let dress = marker_dress(chart, &own, look)?;
        let side = pt_px(marker_pt(stated, look));
        let symbol = stated.and_then(|marker| marker.symbol);
        let (symbol, size) = match (symbol, &dress.fill) {
            (None | Some(MarkerSymbol::Auto), _) => match look.style {
                StyleMarkers::Hidden => (None, (0.0, 0.0)),
                StyleMarkers::Filled | StyleMarkers::Hollow => (Some(look.symbol), (side, side)),
            },
            (Some(MarkerSymbol::None), _) => {
                let kept = pt_px(NONE_MARKER_PT);
                (None, (kept, kept))
            }
            (picture @ Some(MarkerSymbol::Picture), FillSpec::Picture(spec)) => {
                (picture, spec.data.natural_size())
            }
            (Some(MarkerSymbol::Picture), _) => (None, (side, side)),
            (stated, _) => (stated, (side, side)),
        };
        Ok(Self {
            symbol,
            size,
            dress,
        })
    }

    /// How far from its point a label beside the marker keeps clear of it, px: half its longer side.
    /// PowerPoint 16.114 for Mac set the labels above and beside pictures twice as wide as high and twice
    /// as high as wide alike (`testing/powerpoint-probes/chart-styles`, `symbols`).
    pub(crate) fn clearance(&self) -> f64 {
        self.longer() / 2.0
    }

    fn longer(&self) -> f64 {
        self.size.0.max(self.size.1)
    }

    /// How far the marker reaches from its point across and down, px: half of its size and of the line
    /// round it.
    pub(crate) fn reach(&self) -> (f64, f64) {
        let line = self.dress.border.as_ref().map_or(0.0, |line| line.width);
        ((self.size.0 + line) / 2.0, (self.size.1 + line) / 2.0)
    }

    /// The marker about `center`.
    pub(crate) fn drawn(
        &self,
        chart: &Chart<'_, '_>,
        center: (f64, f64),
    ) -> Result<Vec<Item>, RenderError> {
        match self.symbol {
            Some(symbol) => symbol_items(chart, symbol, center, self.size, &self.dress),
            None => Ok(Vec::new()),
        }
    }

    /// The marker as a key shows it, its longer side `most` px at the longest.
    pub(crate) fn within(mut self, most: f64) -> Self {
        let share = most / self.longer();
        if share < 1.0 {
            self.size = (self.size.0 * share, self.size.1 * share);
        }
        self
    }
}

/// The markers of one series: one for the series, and one of its own for each point that differs from it.
pub(crate) struct Markers<'a, 'd, 'e> {
    chart: &'a Chart<'d, 'e>,
    series: &'a ChartSeries<'e>,
    look: MarkerLook,
    /// Whether each point takes a symbol and a colour of its own.
    varies: bool,
    whole: Marker,
}

impl<'a, 'd, 'e> Markers<'a, 'd, 'e> {
    /// The markers of `series`, the one at `place` in the series of `chart`.
    pub(crate) fn of(
        chart: &'a Chart<'d, 'e>,
        place: usize,
        series: &'a ChartSeries<'e>,
    ) -> Result<Self, RenderError> {
        let look = MarkerLook::of(chart, place, series);
        Ok(Self {
            chart,
            series,
            varies: varies_by_point(chart, series),
            whole: Marker::of(chart, series.marker.as_ref(), &look)?,
            look,
        })
    }

    /// The marker of the series.
    pub(crate) fn whole(&self) -> &Marker {
        &self.whole
    }

    /// The marker of point `index`.
    pub(crate) fn point(&self, index: usize) -> Result<Cow<'_, Marker>, RenderError> {
        let own = self.series.data_point(index as u32);
        if !self.varies && own.is_none_or(|point| point.marker.is_none()) {
            return Ok(Cow::Borrowed(&self.whole));
        }
        let look = self.look.at(self.chart, self.series, index);
        let stated = point_marker(self.series, index);
        Ok(Cow::Owned(Marker::of(self.chart, stated.as_ref(), &look)?))
    }
}

/// What a marker that states `stated` is drawn in: its own fill, whatever kind it is of, laid over the
/// marker as over any other shape, its own line and the effects that lie on the marker itself, each in the
/// place of what `look` gives it.
///
/// PowerPoint 16.114 for Mac (`testing/powerpoint-probes/chart-styles`, `own` and `lit`): square markers in
/// gradients, patterns, stretched and tiled pictures, one with an inner shadow and one with a soft edge.
fn marker_dress(
    chart: &Chart<'_, '_>,
    stated: &ShapeLook<'_>,
    look: &MarkerLook,
) -> Result<Dress, RenderError> {
    let line = chart.env.outline(stated.line)?;
    let own = match stated.fill {
        Some(Fill::None | Fill::Solid(_)) => chart.env.fill(stated.fill)?,
        fill => chart.shaded(fill)?,
    };
    let fill = own.unwrap_or_else(|| {
        if stated.fill.is_none() && look.style == StyleMarkers::Hollow {
            FillSpec::None
        } else {
            solid(look.color)
        }
    });
    Ok(Dress {
        fill: covering(fill),
        border: line_or(line.as_ref(), look.color, look.outline_px),
        effects: chart.env.effects(stated.effects)?,
        bevel: None,
    })
}

/// `fill` as a marker shows it: a picture covers the marker whole, one that states a tile too.
fn covering(mut fill: FillSpec) -> FillSpec {
    if let FillSpec::Picture(picture) = &mut fill {
        picture.tile = None;
    }
    fill
}

/// One marker symbol `size` px across and down, centred on `(cx, cy)`, in the shapes PowerPoint
/// 16.113 for Mac drew: the x, the star and the plus as strokes (the star an x crossed by
/// an upright), the dot a bar a fifth as tall as it is wide running from the point to half
/// the width on its right, the dash the same bar the full width.
fn symbol_items(
    chart: &Chart<'_, '_>,
    symbol: MarkerSymbol,
    (cx, cy): (f64, f64),
    (extent, down): (f64, f64),
    dress: &Dress,
) -> Result<Vec<Item>, RenderError> {
    let half = extent / 2.0;
    let shape = |path: Option<Path>| match path {
        Some(path) => chart.alone(dress, Figure::Closed(path)),
        None => Ok(Vec::new()),
    };
    let rect = |left: f64, top: f64, width: f64, height: f64| {
        let rect = Rect::new(left, top, width, height);
        chart.alone(dress, Figure::Rect(rect))
    };
    let bar = |left: f64, width: f64| rect(left, cy - extent / 10.0, width, extent / 5.0);
    let lines = |segments: &[Segment]| -> Result<Vec<Item>, RenderError> {
        let mut b = PathBuilder::new();
        for ((x1, y1), (x2, y2)) in segments {
            b.move_to(*x1, *y1).line_to(*x2, *y2);
        }
        Ok(chart
            .env
            .path_item(b.finish()?, None, dress.border.as_ref())?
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
        MarkerSymbol::Square | MarkerSymbol::Picture => {
            rect(cx - half, cy - down / 2.0, extent, down)
        }
        MarkerSymbol::Circle => shape(Some(Path::from_kurbo(
            &Circle::new((cx, cy), half).to_path(0.1),
        )?)),
        MarkerSymbol::X => lines(&diagonals),
        MarkerSymbol::Star => lines(&[diagonals[0], upright, diagonals[1]]),
        MarkerSymbol::Plus => lines(&[upright, across]),
        MarkerSymbol::Dot => bar(cx, half),
        MarkerSymbol::Dash => bar(cx - half, extent),
        MarkerSymbol::None | MarkerSymbol::Auto => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests;
