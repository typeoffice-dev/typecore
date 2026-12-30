//! `c:marker` symbols.
//!
//! A marker is drawn at every point of a line, scatter, radar or stock series. Each
//! `ST_MarkerStyle` that names a shape is drawn as that shape; `none` draws nothing, `auto`
//! or no symbol takes the symbol PowerPoint gives the series' place (none on a `filled`
//! radar), and `picture` draws the marker's own `a:blipFill` picture as large as it is.

use std::borrow::Cow;

use typecore_color::ResolvedColor;
use typecore_draw::{Item, PathBuilder};
use typecore_model::chart::{ChartMarker, ChartSeries, MarkerSymbol, ShapeLook};

use super::common::colors::{point_color, varies_by_point};
use super::common::pt_px;
use super::context::Chart;
use super::dress::{Dress, Figure};
use super::paint::{circle, polygon, solid};
use super::scale::Rect;
use super::style::Shaped;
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

/// The size, in points, of a marker stating none on a line whose width its theme does not state, and of one
/// that states its symbol alone, whatever its line: PowerPoint 16.114 for Mac,
/// `testing/powerpoint-probes/chart-styles`, `graded` and `parts-2`.
const UNSTATED_MARKER_PT: f64 = 5.0;

/// The size, in points, of a marker stating none on a series whose line is `line_pt` wide: twice as large as
/// the line is wide and three more, in whole points.
///
/// PowerPoint for Mac drew markers of 4, 5, 6, 7, 9, 10, 12, 13, 15, 18, 21 and 23 pt on lines of 0.75, 1.25,
/// 1.5, 2.25, 3, 3.75, 4.5, 5, 6, 7.5, 9 and 10 pt (16.113), of 8 and 10 pt on lines of 2.5 and 3.5 pt and of
/// 3 pt on the points of a series whose line is 0 pt wide (16.114, `testing/powerpoint-probes/chart-styles`,
/// `parts-2`, `told-1` and `bare-widths`), whether the series stated the width or the chart's style gave it.
pub(crate) fn auto_marker_pt(line_pt: f64) -> f64 {
    // A width that is a whole number of points in the file is one here but for its last bits.
    const LAST_BITS: f64 = 1e-6;
    (2.0 * line_pt + 3.0 + LAST_BITS).floor()
}

/// How one series' markers are drawn where they state nothing: the symbol for its place,
/// the size its line width gives, and its automatic colour, which the chart's style draws them in
/// ([`crate::chart::style`]).
///
/// A marker stating no fill took the series' automatic colour even where the series' own
/// `c:spPr` stated another (PowerPoint 16.113 for Mac: a third series stating `70AD47` drew
/// `A5A5A5` markers), stated symbols and sizes included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MarkerLook {
    pub symbol: MarkerSymbol,
    /// The width of a marker stating no size, in points.
    pub size_pt: f64,
    /// The colour the style of the chart fills and outlines it in.
    pub color: ResolvedColor,
}

impl MarkerLook {
    /// The look of `series`, the one at `index` in the chart's series: its `c:idx` chooses
    /// the symbol and the colour where it states one, its place in the list where it does
    /// not.
    pub(crate) fn of(chart: &Chart<'_, '_>, index: usize, series: &ChartSeries<'_>) -> Self {
        let line = chart.series_line_width(series);
        let slot = series.index.map_or(index, |i| i as usize);
        Self {
            symbol: AUTO_SYMBOLS[slot % AUTO_SYMBOLS.len()],
            size_pt: line.map_or(UNSTATED_MARKER_PT, |px| auto_marker_pt(px / pt_px(1.0))),
            color: series.automatic,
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

/// The size, in points, a marker draws at: its own, held between 2 and 72, else [`UNSTATED_MARKER_PT`] where
/// it states a symbol, else the look's.
fn marker_pt(marker: Option<&ChartMarker<'_>>, look: &MarkerLook) -> f64 {
    let symbol = marker.and_then(|marker| marker.symbol);
    let unstated = match symbol {
        None | Some(MarkerSymbol::Auto) => look.size_pt,
        Some(_) => UNSTATED_MARKER_PT,
    };
    marker
        .and_then(|marker| marker.size)
        .map_or(unstated, |size| f64::from(size.clamp(2, 72)))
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
        let mut dress = marker_dress(chart, &own, look)?;
        let side = pt_px(marker_pt(stated, look));
        let symbol = stated.and_then(|marker| marker.symbol);
        let (symbol, size) = match (symbol, &dress.fill) {
            (None | Some(MarkerSymbol::Auto), _) => (Some(look.symbol), (side, side)),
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
        if symbol.is_some_and(|symbol| LINES.contains(&symbol)) {
            dress.fill = FillSpec::None;
        }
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

    /// The marker about `center`, without what it casts.
    pub(crate) fn drawn(
        &self,
        chart: &Chart<'_, '_>,
        center: (f64, f64),
    ) -> Result<Vec<Item>, RenderError> {
        match self.figure(center)? {
            Some(figure) => chart.alone(&self.dress, figure),
            None => Ok(Vec::new()),
        }
    }

    /// The marker about `center` with its shadow, which lies under the lines of every series, and its glow,
    /// which lies under the line of its own.
    ///
    /// PowerPoint 16.114 for Mac (`testing/powerpoint-probes/chart-styles`, `shadows-1`, `shadows-2` and
    /// `lit`).
    pub(crate) fn cast(
        &self,
        chart: &Chart<'_, '_>,
        center: (f64, f64),
    ) -> Result<CastMarker, RenderError> {
        let Some(figure) = self.figure(center)? else {
            return Ok(CastMarker::default());
        };
        Ok(CastMarker {
            shadow: chart.shadow(&self.dress, &figure)?,
            glow: chart.glow(&self.dress, &figure)?,
            body: chart.alone(&self.dress, figure)?,
        })
    }

    /// The outline of the marker about `center`; `None` for one that is not drawn.
    fn figure(&self, center: (f64, f64)) -> Result<Option<Figure>, RenderError> {
        match self.symbol {
            Some(symbol) => figure_of(symbol, center, self.size),
            None => Ok(None),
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

/// A marker with what it casts.
#[derive(Clone, Debug, Default)]
pub(crate) struct CastMarker {
    pub shadow: Vec<Item>,
    pub glow: Vec<Item>,
    pub body: Vec<Item>,
}

/// The markers of one series where its points stand, each part in the order of the points.
#[derive(Default)]
pub(crate) struct StandingMarkers {
    /// Their shadows, for the caller to draw under the lines of every series.
    pub shadows: Vec<Item>,
    /// Their glows, for the caller to draw under the line of their series.
    pub glows: Vec<Item>,
    pub bodies: Vec<Item>,
}

impl StandingMarkers {
    /// Adds the marker of point `index` of the series at `place` in the series of `chart`, each part of it
    /// keyed with that point.
    pub(crate) fn push(
        &mut self,
        chart: &Chart<'_, '_>,
        (place, index): (usize, usize),
        marker: CastMarker,
    ) -> Result<(), RenderError> {
        let mark = |part, items| chart.mark(place, Some(index), part, items);
        self.shadows.extend(mark("h", marker.shadow)?);
        self.glows.extend(mark("g", marker.glow)?);
        self.bodies.extend(mark("", marker.body)?);
        Ok(())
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
/// marker as over any other shape, its own line and its own effects, each in the place of what the chart's
/// style draws in the colour of `look`.
///
/// PowerPoint 16.114 for Mac (`testing/powerpoint-probes/chart-styles`, `own` and `lit`): square markers in
/// gradients, patterns, stretched and tiled pictures, one with an inner shadow and one with a soft edge.
fn marker_dress(
    chart: &Chart<'_, '_>,
    stated: &ShapeLook<'_>,
    look: &MarkerLook,
) -> Result<Dress, RenderError> {
    let mut style = chart.style_of(Shaped::Marker, look.color)?;
    style.fill.get_or_insert(solid(look.color));
    let mut dress = chart.over_style(stated, chart.stated_fill(stated.fill)?, style)?;
    dress.fill = covering(dress.fill);
    Ok(dress)
}

/// `fill` as a marker shows it: a picture covers the marker whole, one that states a tile too.
fn covering(mut fill: FillSpec) -> FillSpec {
    if let FillSpec::Picture(picture) = &mut fill {
        picture.tile = None;
    }
    fill
}

/// The symbols drawn as lines, which have no fill.
const LINES: [MarkerSymbol; 3] = [MarkerSymbol::X, MarkerSymbol::Star, MarkerSymbol::Plus];

/// The outline of one marker symbol `extent` px across and `down` px down, centred on `(cx, cy)`, in the
/// shapes PowerPoint 16.113 for Mac drew: the x, the star and the plus as strokes (the star an x crossed by
/// an upright), the dot a bar a fifth as tall as it is wide running from the point to half
/// the width on its right, the dash the same bar the full width.
fn figure_of(
    symbol: MarkerSymbol,
    (cx, cy): (f64, f64),
    (extent, down): (f64, f64),
) -> Result<Option<Figure>, RenderError> {
    let half = extent / 2.0;
    let rect = |left: f64, top: f64, width: f64, height: f64| {
        Some(Figure::Rect(Rect::new(left, top, width, height)))
    };
    let bar = |left: f64, width: f64| rect(left, cy - extent / 10.0, width, extent / 5.0);
    let lines = |segments: &[Segment]| -> Result<Option<Figure>, RenderError> {
        let mut b = PathBuilder::new();
        for ((x1, y1), (x2, y2)) in segments {
            b.move_to(*x1, *y1).line_to(*x2, *y2);
        }
        Ok(Some(Figure::Path(b.finish()?)))
    };
    let diagonals = [
        ((cx + half, cy + half), (cx - half, cy - half)),
        ((cx - half, cy + half), (cx + half, cy - half)),
    ];
    let upright = ((cx, cy - half), (cx, cy + half));
    let across = ((cx - half, cy), (cx + half, cy));
    Ok(match symbol {
        MarkerSymbol::Diamond => polygon(&[
            (cx, cy - half),
            (cx + half, cy),
            (cx, cy + half),
            (cx - half, cy),
        ])?
        .map(Figure::Path),
        MarkerSymbol::Triangle => polygon(&[
            (cx, cy - half),
            (cx + half, cy + half),
            (cx - half, cy + half),
        ])?
        .map(Figure::Path),
        MarkerSymbol::Square | MarkerSymbol::Picture => {
            rect(cx - half, cy - down / 2.0, extent, down)
        }
        MarkerSymbol::Circle => Some(Figure::Path(circle(cx, cy, half)?)),
        MarkerSymbol::X => lines(&diagonals)?,
        MarkerSymbol::Star => lines(&[diagonals[0], upright, diagonals[1]])?,
        MarkerSymbol::Plus => lines(&[upright, across])?,
        MarkerSymbol::Dot => bar(cx, half),
        MarkerSymbol::Dash => bar(cx - half, extent),
        MarkerSymbol::None | MarkerSymbol::Auto => None,
    })
}

#[cfg(test)]
mod tests;
