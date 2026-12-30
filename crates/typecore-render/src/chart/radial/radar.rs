//! Radar charts: each series an outline or an area through the spokes of a web, one spoke per
//! category.

use std::iter::repeat;

use typecore_draw::Item;
use typecore_model::chart::{ChartData, ChartSeries, MarkerSymbol, RadarStyle};

use self::web::Web;
use crate::chart::cartesian::value_extent;
use crate::chart::common::axis::{axis_text, cut_at_frame};
use crate::chart::common::blanks::{Run, joined, runs};
use crate::chart::common::colors::point_color;
use crate::chart::common::drawn_label::point_label;
use crate::chart::common::effects::UnderLine;
use crate::chart::common::labels::{PointFacts, PointFormats, resolve_series_data_labels};
use crate::chart::common::numbers::Written;
use crate::chart::common::smooth::line_box;
use crate::chart::common::stroke::{LaidLine, LineShape, SeriesLine};
use crate::chart::common::values::TickNumbers;
use crate::chart::common::within::{series_box, within};
use crate::chart::context::Chart;
use crate::chart::dress::{Cast, Dresses, Figure};
use crate::chart::label_place::Host;
use crate::chart::marker::{Markers, StandingMarkers};
use crate::chart::paint::polygon;
use crate::chart::scale::{AutoRange, AxisScale, MAX_INTERVALS, Padding, build_scale, draws_nth};
use crate::error::RenderError;

#[cfg(test)]
mod tests;
mod web;

/// How far out on its spoke past its point the middle of a data label stands, in radii of the web,
/// whatever the marker there.
const LABELS_OUT: f64 = 0.2;

/// How far past the rim, in radii, a point of the axis' greatest value may come to stand.
const RIM_WITHIN: f64 = 1e-9;

/// The runs the outline of `s` is drawn in, its points `placed` by spoke: it begins at the last spoke's
/// point, where that one and the first's are held, and closes there where no blank breaks it. Under
/// `span` PowerPoint 16.114 closed no outline past a blank first or last spoke.
///
/// PowerPoint 16.114 for Mac began the dashes of an outline at the last spoke's point, and drew the side
/// from there to the first's apart from the others where the point after it states a line of its own
/// (`testing/powerpoint-probes/side-legend`).
fn outline(chart: &Chart<'_, '_>, s: &ChartSeries<'_>, placed: &[Option<(f64, f64)>]) -> Vec<Run> {
    let mut runs = runs(placed, |i| joined(chart, s, i));
    if let [Some(_), .., Some(last)] = placed
        && let Some(run) = runs.first_mut()
    {
        run.insert(0, (placed.len() - 1, *last));
    }
    runs
}

/// How many categories the web of `chart` has: one for each value of its longest series, whatever number
/// of names they hold. PowerPoint 16.114 for Mac drew three spokes for three values under five names,
/// five for five values under four, and one across from the spoke of the only value of a chart
/// (`testing/powerpoint-probes/chart-drawing`, `radars`).
pub(crate) fn places(chart: &ChartData<'_>) -> usize {
    let values = chart.series.iter().map(|series| series.values.len()).max();
    values.unwrap_or(0)
}

/// The fewest spokes of a web.
const LEAST_SPOKES: usize = 2;

/// How far the labels of the value axis stand apart at least, in heights of their line.
///
/// PowerPoint 16.114 for Mac took between 1.1025 and 1.1235: ten intervals of labels at 12 pt found no
/// room in 161.5 pt, eight of 18 pt did in 197.5 (`testing/powerpoint-probes/chart-drawing`, `radars`).
const LABELS_APART: f64 = 1.11;

/// The scale of the value axis from the centre of the web to its rim. An automatic one has as many
/// intervals at most as labels of it stand over one another in `half`, half the shorter side of the box
/// the web stands in with its names, whether they are drawn or not.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `radars`: 85 charts of values
/// up to 2 to 10 in five frames, some in stated boxes, their labels at 10 to 40 pt.
fn radar_scale(chart: &Chart<'_, '_>, half: f64) -> Result<AxisScale, RenderError> {
    let axis = chart.value_axis.as_ref();
    let (low, high) = value_extent(&chart.series);
    let labels = (half / (LABELS_APART * axis_text(chart, axis)?.line())).floor();
    let auto = AutoRange::Fitted {
        budget: labels.clamp(1.0, MAX_INTERVALS) as u32,
        padding: Padding::Radar,
    };
    Ok(build_scale(axis, low, high, auto))
}

/// The labels of the ticks `scale` gives the value axis of `chart`, each beside the place of its tick, in
/// radii of the web.
fn value_labels(chart: &Chart<'_, '_>, scale: &AxisScale) -> Vec<(f64, Written)> {
    let axis = chart.value_axis.as_ref();
    let numbers = TickNumbers::of(chart, axis);
    let skip = axis.and_then(|axis| axis.tick_label_skip);
    let ticks = scale.ticks.iter().enumerate();
    ticks
        .filter(|(index, _)| draws_nth(*index, skip))
        .map(|(_, &tick)| (scale.ratio(tick), numbers.label(tick)))
        .filter(|(at, _)| (-WITHIN_RIM..=1.0 + WITHIN_RIM).contains(at))
        .collect()
}

/// How far past the centre and the rim, in radii of the web, a tick may come to stand.
const WITHIN_RIM: f64 = 0.001;

/// The width of the widest label of the value axis of `chart`, whose web stands in a box twice `half` px
/// on its shorter side.
pub(crate) fn widest_value_label(chart: &Chart<'_, '_>, half: f64) -> Result<f64, RenderError> {
    let scale = radar_scale(chart, half)?;
    let look = axis_text(chart, chart.value_axis.as_ref())?.look;
    let widths = value_labels(chart, &scale);
    let widths = widths
        .iter()
        .map(|(_, label)| chart.measure(&look, &label.text));
    Ok(widths.fold(0.0, f64::max))
}

/// A series of a radar chart where its points stand.
struct Placed<'c, 'e> {
    index: usize,
    series: &'c ChartSeries<'e>,
    /// How far out on its spoke each point stands, in radii of the web, `None` for a blank.
    outs: Vec<Option<f64>>,
    /// The place of each point.
    places: Vec<Option<(f64, f64)>>,
}

/// A radar chart in the square `plot` of a frame `frame` px.
///
/// What stands over what, in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/chart-drawing`,
/// `radars`): the rings, the spokes, each series' line and its markers, or in a filled chart the areas
/// of all series and the spokes over them; then the data labels, the labels of the value axis and the
/// names of the categories. `half` is [`ChartLayout::web_half`](crate::chart::layout::ChartLayout).
pub(crate) fn radar_chart(
    chart: &Chart<'_, '_>,
    plot: (f64, f64, f64, f64),
    frame: (f64, f64),
    half: Option<f64>,
) -> Result<Vec<Item>, RenderError> {
    if chart.series.iter().all(|series| series.values.is_empty()) {
        return Ok(Vec::new());
    }
    let web = Web::of(chart, plot, places(chart).max(LEAST_SPOKES));
    let scale = radar_scale(chart, half.unwrap_or(web.radius()))?;
    let all: Vec<Placed<'_, '_>> = chart
        .series
        .iter()
        .enumerate()
        .map(|(index, series)| Placed::on(&web, &scale, index, series))
        .collect();
    let mut out = web.rings(chart, &scale)?;
    // The shadows of all areas and of all markers lie under every area and every line.
    if chart.radar_style == Some(RadarStyle::Filled) {
        let (mut areas, mut symbols) = (Vec::new(), Vec::new());
        for placed in &all {
            let area = placed.area(chart)?;
            out.extend(placed.shown(chart, plot, "h", area.shadow)?);
            areas.extend(placed.shown(chart, plot, "", area.shape)?);
            // A stated symbol is drawn on a filled radar as well.
            if placed.states_symbol() {
                let markers = placed.markers(chart, frame)?;
                out.extend(markers.shadows);
                symbols.extend(markers.glows);
                symbols.extend(markers.bodies);
            }
        }
        out.extend(areas);
        out.extend(web.spokes(chart)?);
        out.extend(symbols);
    } else {
        out.extend(web.spokes(chart)?);
        let mut lined = Vec::new();
        for placed in &all {
            let line = placed.line(chart, plot)?;
            let markers = placed.markers(chart, frame)?;
            out.extend(line.shadow);
            out.extend(markers.shadows);
            lined.extend(markers.glows);
            lined.extend(line.drawn);
            lined.extend(markers.bodies);
        }
        out.extend(lined);
    }
    for placed in &all {
        out.extend(placed.labels(chart, &web, frame)?);
    }
    out.extend(web.value_labels(chart, &scale)?);
    out.extend(web.names(chart, frame)?);
    Ok(out)
}

impl<'c, 'e> Placed<'c, 'e> {
    /// `series`, the chart's `index`th, on the spokes of `web`. A value under the axis' least runs
    /// through the centre to the other side, and a spoke past the last value of the series has no point.
    fn on(web: &Web, scale: &AxisScale, index: usize, series: &'c ChartSeries<'e>) -> Self {
        let values = series.values.iter().copied().map(Some);
        let values = values.chain(repeat(None)).take(web.count());
        let outs: Vec<Option<f64>> = values
            .map(|value| value.filter(|value| !value.is_nan()))
            .map(|value| value.map(|value| scale.ratio(value)))
            .collect();
        let place = |(i, out): (usize, &Option<f64>)| out.map(|out| web.at(i, out));
        Self {
            index,
            series,
            places: outs.iter().enumerate().map(place).collect(),
            outs,
        }
    }

    /// The area of a filled chart. It covers what is behind it in the dress of its series, whether its
    /// points would vary or not: PowerPoint 16.114 for Mac printed four series one inside the other so,
    /// and drew the only series of a chart in the first accent (`testing/powerpoint-probes/side-legend`).
    fn area(&self, chart: &Chart<'_, 'e>) -> Result<Cast, RenderError> {
        let corners: Vec<(f64, f64)> = self.places.iter().flatten().copied().collect();
        match polygon(&corners)? {
            Some(path) => {
                let dresses = Dresses::of(chart, self.series)?;
                chart.cast(dresses.whole(), Figure::Path(path))
            }
            None => Ok(Cast::default()),
        }
    }

    /// The line through the points of the series.
    fn line(
        &self,
        chart: &Chart<'_, '_>,
        plot: (f64, f64, f64, f64),
    ) -> Result<LaidLine, RenderError> {
        let straight = LineShape {
            smooth: false,
            apart: false,
        };
        let runs = outline(chart, self.series, &self.places);
        let pieces =
            SeriesLine::of(chart, self.series)?.through(chart, self.series, &runs, straight)?;
        let line: Vec<Item> = pieces.into_iter().flat_map(|(_, piece)| piece).collect();
        let corners: Vec<(f64, f64)> = self.places.iter().flatten().copied().collect();
        let under = match line_box(&corners, false) {
            Some(through) => chart.under_line(self.series, &line, through)?,
            None => UnderLine::default(),
        };
        let mut drawn = self.shown(chart, plot, "g", under.glow)?;
        drawn.extend(self.shown(chart, plot, "", line)?);
        Ok(LaidLine {
            shadow: self.shown(chart, plot, "h", under.shadow)?,
            drawn,
        })
    }

    /// `drawn` of the whole series, its part `suffix`, as the plot shows it. PowerPoint 16.114 for Mac cut
    /// the lines and the areas of a radar chart as it cuts those of every chart, and drew the markers whole
    /// (`testing/powerpoint-probes/chart-drawing`, `radars`).
    fn shown(
        &self,
        chart: &Chart<'_, '_>,
        plot: (f64, f64, f64, f64),
        suffix: &str,
        drawn: Vec<Item>,
    ) -> Result<Vec<Item>, RenderError> {
        let shown = within(drawn, series_box(plot))?;
        chart.env.mark(self.index, None, suffix, shown)
    }

    /// Whether the series states a symbol for its markers.
    fn states_symbol(&self) -> bool {
        let marker = self.series.marker.as_ref();
        marker
            .and_then(|marker| marker.symbol)
            .is_some_and(|symbol| symbol != MarkerSymbol::Auto)
    }

    /// The markers of the series: PowerPoint 16.113 for Mac drew the automatic ones of a line chart at
    /// the vertices of `standard` and `marker` radars whose series state no symbol (a diamond, a square
    /// and a triangle for three series, filled, outlined and sized as a line chart's), and none on a
    /// `filled` radar. A point past the rim has none, and one is cut at the sides of the frame.
    fn markers(
        &self,
        chart: &Chart<'_, 'e>,
        frame: (f64, f64),
    ) -> Result<StandingMarkers, RenderError> {
        let markers = Markers::of(chart, self.index, self.series)?;
        let mut out = StandingMarkers::default();
        for (i, (place, at)) in self.places.iter().zip(&self.outs).enumerate() {
            let Some(place) = place.filter(|_| at.is_some_and(|at| at <= 1.0 + RIM_WITHIN)) else {
                continue;
            };
            let marker = markers.point(i)?;
            let mut cast = marker.cast(chart, place)?;
            cast.body = cut_at_frame(cast.body, place, marker.reach(), frame)?;
            out.push(chart, (self.index, i), cast)?;
        }
        Ok(out)
    }

    /// The data labels of the series, those of points past the rim with them, each kept in the frame
    /// `frame` px.
    fn labels(
        &self,
        chart: &Chart<'_, 'e>,
        web: &Web,
        frame: (f64, f64),
    ) -> Result<Vec<Item>, RenderError> {
        let markers = Markers::of(chart, self.index, self.series)?;
        let labels = resolve_series_data_labels(chart, self.series);
        let mut out = Vec::new();
        for (i, (place, at)) in self.places.iter().zip(&self.outs).enumerate() {
            let (Some((x, y)), Some(at)) = (*place, *at) else {
                continue;
            };
            let Some(point) = chart.point_label_of(labels.as_ref(), self.series, i as u32) else {
                continue;
            };
            let category = chart.point_name(i);
            let facts = PointFacts {
                value: self.series.values.get(i).copied().unwrap_or(0.0),
                category: category.as_deref(),
                percent: None,
                bubble_size: None,
                x: None,
                formats: PointFormats::of(self.series, i),
            };
            let Some(written) = point.text(&facts, &chart.env.numbers) else {
                continue;
            };
            let host = Host::Spoke {
                x,
                y,
                radius: markers.point(i)?.clearance(),
                out: web.at(i, at + LABELS_OUT),
            };
            let color = point_color(chart, self.series, i as u32);
            let label = point_label(chart, point, &written, (host, color), frame)?;
            out.extend(chart.env.mark(self.index, Some(i), "l", label)?);
        }
        Ok(out)
    }
}
