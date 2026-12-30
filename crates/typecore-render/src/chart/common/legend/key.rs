//! The keys a legend draws before its names.

use typecore_draw::Item;
use typecore_model::chart::{ChartSeries, ChartType};

use crate::chart::common::line::TextLine;
use crate::chart::common::pt_px;
use crate::chart::common::stroke::SeriesLine;
use crate::chart::context::Chart;
use crate::chart::dress::{Dress, Dresses, Figure};
use crate::chart::marker::{Marker, Markers};
use crate::chart::paint::{circle, segment};
use crate::chart::scale::Rect;
use crate::error::RenderError;
use crate::spec::OutlineSpec;
use crate::spec::line::DashStyle;

/// The column of the keys is 24 pt wide where an entry draws a line and 31.5 where one draws a line
/// in a preset dash, whatever the size of the text, and a line runs over four fifths of it. Where none
/// draws a line it is nine tenths of the names' line wide.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/side-legend`: keys of 19.2 and 25.2 pt in
/// line, scatter, radar, stock and combined charts and beside trendlines at 8 to 44 pt; a line in a
/// dash of its own (`a:custDash`) took the narrower column.
const LINE_COLUMN_PT: f64 = 24.0;
const DASHED_COLUMN_PT: f64 = 31.5;
const LINE_SHARE: f64 = 0.8;
const COLUMN_SHARE: f64 = 0.9;

/// The side of a filled key, or its height where it is as long as a line, as a share of the names'
/// line: 4.4 to 24.2 pt under 8 to 44 pt Calibri (`side-legend`).
const FILL_SHARE: f64 = 0.45;

/// The widest a key draws a line, pt, for names of `size_pt`: 3 to 15 pt of 20 pt lines under names
/// of 8 to 32 pt, 4 under 10 and 10.5 pt alike (`side-legend`).
fn widest_line_pt(size_pt: f64) -> f64 {
    (size_pt.floor() / 2.0 - 1.0).max(0.0)
}

/// The largest marker a key draws, pt, for names of `size_pt`: 4 to 19 pt of 20 pt markers under
/// names of 8 to 32 pt (`side-legend`), and 10 pt on the longer side of pictures twice as wide as high
/// and twice as high as wide under names of 18 (`chart-styles`, `symbols`).
fn largest_marker_pt(size_pt: f64) -> f64 {
    (size_pt * 0.6).floor()
}

/// The key a legend entry draws before its name.
pub(crate) enum Key {
    /// A shape in the dress of the shapes of the entry, a gradient, a pattern or a picture laid over the
    /// key as it is laid over one of those: a square, a circle where they are bubbles, or a bar as long
    /// as the lines of a legend that draws any. It casts no shadow and no glow, but is bevelled, shaded
    /// inside and softened as they are.
    ///
    /// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-styles` (`own`, `keys`, `pictured`,
    /// `beside`): the keys of thirteen kinds of chart in gradients, patterns, stretched and tiled
    /// pictures and under every chart style.
    Fill { dress: Box<Dress>, round: bool },
    /// The line a series or a trendline is drawn in, `None` for one that is hidden, and the marker
    /// of a series on its middle.
    Line(Option<OutlineSpec>, Option<Box<Marker>>),
}

impl Key {
    /// The key of what `series`, the one at `place` in the chart's, draws a line with.
    pub(crate) fn of_line<'e>(
        chart: &Chart<'_, 'e>,
        place: usize,
        series: &ChartSeries<'e>,
    ) -> Result<Self, RenderError> {
        let marker = Markers::of(chart, place, series)?.whole().clone();
        let line = SeriesLine::of(chart, series)?.whole();
        Ok(Self::Line(line, Some(Box::new(marker))))
    }

    /// The key of the shapes `series` fills.
    pub(crate) fn of_fill<'e>(
        chart: &Chart<'_, 'e>,
        series: &ChartSeries<'e>,
    ) -> Result<Self, RenderError> {
        let dresses = Dresses::of(chart, series)?;
        Ok(Self::dressed(chart, dresses.whole().clone()))
    }

    /// The key of shapes in `dress`.
    fn dressed(chart: &Chart<'_, '_>, dress: Dress) -> Self {
        Self::Fill {
            dress: Box::new(dress),
            round: chart.chart_type == ChartType::Bubble,
        }
    }

    /// The line the key draws.
    fn line(&self) -> Option<&OutlineSpec> {
        match self {
            Self::Fill { .. } => None,
            Self::Line(line, _) => line.as_ref(),
        }
    }

    /// The width of the column in the middle of which each of `keys` stands beside names on the line
    /// `text`, px, and whether one of them draws a line.
    pub(crate) fn column<'k>(keys: impl Iterator<Item = &'k Self>, text: TextLine) -> (f64, bool) {
        let (mut lines, mut dashed) = (false, false);
        for line in keys.filter_map(Self::line) {
            lines = true;
            dashed |= line.dash != DashStyle::Solid;
        }
        let wide = if dashed {
            pt_px(DASHED_COLUMN_PT)
        } else if lines {
            pt_px(LINE_COLUMN_PT)
        } else {
            COLUMN_SHARE * text.height()
        };
        (wide, lines)
    }

    /// The key about the middle of its column, `column` px wide, and of the line `text` of its name. A
    /// filled one is as long as a line where others beside it draw some (`lines`).
    pub(crate) fn drawn(
        &self,
        chart: &Chart<'_, '_>,
        text: TextLine,
        (column, lines): (f64, bool),
    ) -> Result<Vec<Item>, RenderError> {
        let size_pt = text.size / pt_px(1.0);
        let length = LINE_SHARE * column;
        let (line, marker) = match self {
            Self::Fill { dress, round } => {
                let high = FILL_SHARE * text.height();
                let wide = if lines { length } else { high };
                let figure = if *round {
                    Figure::Path(circle(0.0, 0.0, high / 2.0)?)
                } else {
                    Figure::Rect(Rect::new(-wide / 2.0, -high / 2.0, wide, high))
                };
                return chart.alone(dress, figure);
            }
            Self::Line(line, marker) => (line, marker),
        };
        let mut out = Vec::new();
        if let Some(line) = line {
            let mut line = line.clone();
            line.width = line.width.min(pt_px(widest_line_pt(size_pt)));
            let path = segment(-length / 2.0, 0.0, length / 2.0, 0.0)?;
            out.extend(chart.env.path_item(path, None, Some(&line))?);
        }
        if let Some(marker) = marker {
            let shown = Marker::clone(marker).within(pt_px(largest_marker_pt(size_pt)));
            out.extend(shown.drawn(chart, (0.0, 0.0))?);
        }
        Ok(out)
    }
}

/// The keys of the points of one series: what the plot draws of each, its shape or the line into it and
/// its marker.
pub(crate) enum PointKeys<'a, 'd, 'e> {
    Lines {
        chart: &'a Chart<'d, 'e>,
        series: &'a ChartSeries<'e>,
        line: Box<SeriesLine>,
        markers: Box<Markers<'a, 'd, 'e>>,
    },
    Shapes(&'a Chart<'d, 'e>, Box<Dresses<'a, 'd, 'e>>),
}

impl<'a, 'd, 'e> PointKeys<'a, 'd, 'e> {
    /// The keys of the points of `series`, the one at `place` in the chart's.
    pub(crate) fn of(
        chart: &'a Chart<'d, 'e>,
        place: usize,
        series: &'a ChartSeries<'e>,
    ) -> Result<Self, RenderError> {
        if !chart.draws_lines() {
            return Ok(Self::Shapes(chart, Box::new(Dresses::of(chart, series)?)));
        }
        Ok(Self::Lines {
            chart,
            series,
            line: Box::new(SeriesLine::of(chart, series)?),
            markers: Box::new(Markers::of(chart, place, series)?),
        })
    }

    /// The key of point `index`.
    pub(crate) fn at(&self, index: usize) -> Result<Key, RenderError> {
        match self {
            Self::Lines {
                chart,
                series,
                line,
                markers,
            } => {
                let marker = markers.point(index)?.into_owned();
                let line = line.segment_into(chart, series, index)?;
                Ok(Key::Line(line, Some(Box::new(marker))))
            }
            Self::Shapes(chart, dresses) => {
                let dress = dresses.point(index as u32)?;
                Ok(Key::dressed(chart, dress.into_owned()))
            }
        }
    }
}
