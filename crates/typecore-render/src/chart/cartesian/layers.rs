//! The series of a line chart and of a stock chart, and the lines and bars between them, in the order
//! they stand over one another.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `layers`, and
//! `testing/powerpoint-probes/chart-styles`, `shadows-1`, `shadows-2` and `lit`, from below:
//!
//! - the error bars of every series;
//! - the shadows of every series, that of its line and those of its markers;
//! - every series that draws a line, the glows of its markers and its own under it and its markers over it;
//! - the drop lines, the high-low lines, the up bars and the down bars;
//! - the markers of every series that draws no line;
//! - the data labels of every series, its trendlines over them.

use typecore_draw::Item;
use typecore_model::chart::{ChartSeries, ChartType};

use super::category_label;
use super::grid::PlotScale;
use super::points::{category_points, numbers_along};
use crate::chart::common::blanks::{joined, runs};
use crate::chart::common::labels::{hidden_over_max, resolve_series_data_labels};
use crate::chart::common::smooth::line_is_smooth;
use crate::chart::common::stroke::{LaidLine, LineShape, SeriesLine, lay_line};
use crate::chart::common::within::{series_box, shows, within};
use crate::chart::context::Chart;
use crate::chart::decor::{BarsAcross, drop_lines, hi_low_lines, up_down_bars};
use crate::chart::error_bars::{ErrorAxis, error_bars};
use crate::chart::label_place::Host;
use crate::chart::marker::{Markers, StandingMarkers};
use crate::chart::trendline::{Fitted, trendlines};
use crate::error::RenderError;

/// Where the points of a line or a stock chart stand.
pub(crate) struct LinePlot<'p> {
    /// The plot, px.
    pub rect: (f64, f64, f64, f64),
    /// The chart's frame, px.
    pub frame: (f64, f64),
    /// The value axis and the numbers its points stand at.
    pub plot: &'p PlotScale,
    /// The place of every point of every series, `None` for a blank.
    pub points: Vec<Vec<Option<(f64, f64)>>>,
    /// The x of a number along the categories, the first of which is 1.
    pub along: &'p dyn Fn(f64) -> f64,
    /// The width of a category's slot, px.
    pub slot: f64,
    /// Where the drop lines end.
    pub foot: f64,
}

impl LinePlot<'_> {
    /// The series and what stands between them, and what is drawn over the series of every chart of a
    /// combination: the data labels and the trendlines.
    pub(crate) fn drawn(
        &self,
        chart: &Chart<'_, '_>,
    ) -> Result<(Vec<Item>, Vec<Item>), RenderError> {
        let (mut out, mut lined, mut bare, mut words) = (vec![], vec![], vec![], vec![]);
        let mut shadows = Vec::new();
        for (index, (series, places)) in chart.series.iter().zip(&self.points).enumerate() {
            let line = self.line(chart, index, series, places)?;
            let into = if line.drawn.is_empty() {
                &mut bare
            } else {
                &mut lined
            };
            let markers = self.markers(chart, index, series, places)?;
            shadows.extend(line.shadow);
            shadows.extend(markers.shadows);
            into.extend(markers.glows);
            into.extend(line.drawn);
            into.extend(markers.bodies);
            out.extend(self.errors(chart, index, series, places)?);
            words.extend(self.labels(chart, index, series, places)?);
            words.extend(self.trends(chart, index, series)?);
        }
        out.extend(shadows);
        out.extend(lined);
        out.extend(within(self.between(chart)?, series_box(self.rect))?);
        out.extend(bare);
        Ok((out, words))
    }

    /// The y of `value` on the value axis.
    fn up(&self, value: f64) -> f64 {
        let (_, y, _, h) = self.rect;
        y + h - self.plot.scale.ratio(value) * h
    }

    /// The lines and the bars the chart draws between its series.
    fn between(&self, chart: &Chart<'_, '_>) -> Result<Vec<Item>, RenderError> {
        let mut out = Vec::new();
        if let Some(lines) = &chart.drop_lines {
            out.extend(drop_lines(chart, lines, &self.points, self.foot)?);
        }
        if let Some(lines) = &chart.hi_low_lines {
            out.extend(hi_low_lines(chart, lines, &self.points, self.rect)?);
        }
        if let Some(bars) = &chart.up_down_bars {
            let (x, _, w, _) = self.rect;
            let across = BarsAcross {
                slot: self.slot,
                sides: (x, x + w),
                middle: &|point| (self.along)(chart.category_of(point) as f64 + 1.0),
            };
            out.extend(up_down_bars(chart, bars, &self.points, &across)?);
        }
        Ok(out)
    }

    /// The line of one series through its points, over its glow, and its shadow apart from it.
    ///
    /// A chart build shows the segment into each point with that point (PowerPoint 16.114,
    /// `testing/vrt/cases/playback-graphics`: a line built by category drew Q1's marker alone, then the
    /// segment from Q1 to Q2 with Q2's marker), so with its parts apart the line is drawn a segment at a
    /// time, each keyed with the point it ends at.
    fn line(
        &self,
        chart: &Chart<'_, '_>,
        index: usize,
        series: &ChartSeries<'_>,
        places: &[Option<(f64, f64)>],
    ) -> Result<LaidLine, RenderError> {
        let apart = chart.env.marks.is_some();
        let smooth = chart.chart_type != ChartType::Stock && line_is_smooth(series);
        let runs = runs(places, |i| joined(chart, series, i));
        let shape = LineShape { smooth, apart };
        let pieces = SeriesLine::of(chart, series)?.through(chart, series, &runs, shape)?;
        lay_line(chart, (index, series), pieces, places, self.rect)
    }

    /// The markers of one series: one stating no symbol takes the automatic ones. PowerPoint 16.113
    /// for Mac drew a four-series stock chart whose series state no `c:marker` with a diamond, a
    /// square, a triangle and an x, 6.72 pt across on 2.25 pt lines.
    fn markers<'e>(
        &self,
        chart: &Chart<'_, 'e>,
        index: usize,
        series: &ChartSeries<'e>,
        places: &[Option<(f64, f64)>],
    ) -> Result<StandingMarkers, RenderError> {
        let markers = Markers::of(chart, index, series)?;
        let mut out = StandingMarkers::default();
        for (i, place) in places.iter().enumerate() {
            let Some(place) = place.filter(|place| shows(self.rect, *place)) else {
                continue;
            };
            out.push(chart, (index, i), markers.point(i)?.cast(chart, place)?)?;
        }
        Ok(out)
    }

    /// The error bars of one series.
    fn errors(
        &self,
        chart: &Chart<'_, '_>,
        index: usize,
        series: &ChartSeries<'_>,
        places: &[Option<(f64, f64)>],
    ) -> Result<Vec<Item>, RenderError> {
        let (_, y, _, h) = self.rect;
        let up = |value| y + h - self.plot.scale.place(value) * h;
        let axis = ErrorAxis {
            at: &|i, value| self.plot.segment(index, i, value).1,
            unit: &|i| self.plot.unit(i),
            ..ErrorAxis::of(false, &series.values, &up)
        };
        let numbers = numbers_along(chart, index, &|point| chart.category_of(point));
        let along = ErrorAxis::beside(true, &numbers, self.along);
        error_bars(chart, (index, series), places, [&axis, &along], self.rect)
    }

    /// The data labels of one series.
    fn labels<'e>(
        &self,
        chart: &Chart<'_, 'e>,
        index: usize,
        series: &ChartSeries<'e>,
        places: &[Option<(f64, f64)>],
    ) -> Result<Vec<Item>, RenderError> {
        let (_, top, _, h) = self.rect;
        let labels = resolve_series_data_labels(chart, series);
        let markers = Markers::of(chart, index, series)?;
        let mut out = Vec::new();
        for (i, (place, value)) in places.iter().zip(&series.values).enumerate() {
            let Some((x, y)) = *place else {
                continue;
            };
            if hidden_over_max(chart, &self.plot.scale, (top + h - y) / h) {
                continue;
            }
            let radius = markers.point(i)?.clearance();
            let host = Host::Point { x, y, radius };
            let label =
                category_label(chart, labels.as_ref(), series, i, *value, host, self.frame)?;
            out.extend(chart.mark(index, Some(i), "l", label)?);
        }
        Ok(out)
    }

    /// The trendlines of one series.
    fn trends(
        &self,
        chart: &Chart<'_, '_>,
        index: usize,
        series: &ChartSeries<'_>,
    ) -> Result<Vec<Item>, RenderError> {
        let points = category_points(&series.values, &|point| chart.category_of(point));
        let mut place = |number: f64, value: f64| ((self.along)(number), self.up(value));
        let fitted = Fitted {
            points: &points,
            over: &|place| chart.fitted_over(place),
        };
        let boxes = (self.frame, self.rect);
        let trends = trendlines(chart, &series.trendlines, fitted, boxes, &mut place)?;
        chart.mark(index, None, "t", trends)
    }
}
