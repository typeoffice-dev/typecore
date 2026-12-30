//! The lines of a chart's series: what the line of one and each segment of it are drawn in, and the
//! paths a line runs in.

use std::borrow::Cow;
use std::ops::Range;

use typecore_color::ResolvedColor;
use typecore_draw::Item;
use typecore_model::chart::ChartSeries;
use typecore_model::schema::a;

use super::axis::theme_line_pt;
use super::blanks::Run;
use super::colors::{point_color, varies_by_point};
use super::pt_px;
use super::smooth::line_path;
use crate::chart::context::Chart;
use crate::chart::paint::{line_or, plain_line, polygon};
use crate::error::RenderError;
use crate::spec::OutlineSpec;
use crate::spec::line::{Cap, Join, LineFill};

impl Chart<'_, '_> {
    /// The colour a series' `a:ln` states in a solid fill; `None` for no line, a line of
    /// no fill or a fill of another kind.
    pub(crate) fn line_color(
        &self,
        series: &ChartSeries<'_>,
    ) -> Result<Option<ResolvedColor>, RenderError> {
        Ok(self
            .env
            .drawn_outline(series.look.line)?
            .and_then(|o| o.solid()))
    }

    /// The pattern a series' `a:ln` fills its line with, where it states `a:pattFill`.
    ///
    /// PowerPoint 16.114 for Mac drew a line series' `a:pattFill` line and a column series'
    /// `a:pattFill` border in the pattern's two colours, tiled as a shape's outline is
    /// (`testing/powerpoint-probes/chart-3d`, `patterns`).
    pub(crate) fn line_pattern(
        &self,
        series: &ChartSeries<'_>,
    ) -> Result<Option<LineFill>, RenderError> {
        Ok(self
            .env
            .drawn_outline(series.look.line)?
            .and_then(|o| o.fill)
            .filter(|f| matches!(f, LineFill::Pattern(_))))
    }

    /// `a:ln @w` of a series, px; `None` where its line states no width.
    pub(crate) fn line_width(&self, series: &ChartSeries<'_>) -> Option<f64> {
        series
            .look
            .line
            .and_then(|ln| ln.w)
            .filter(|w| w.0 >= 0)
            .map(|w| crate::units::px(w.0))
    }

    /// Whether a series' `a:ln` holds `a:noFill`, which hides its line. An `a:ln` stating
    /// no fill at all leaves the line to the chart's automatic colour.
    pub(crate) fn line_hidden(&self, series: &ChartSeries<'_>) -> bool {
        series
            .look
            .line
            .is_some_and(|ln| matches!(ln.choice, Some(a::LinePropertiesChoiceChoice::NoFill(_))))
    }

    /// The colour a series' line is drawn in: the one its `a:ln` states, else the series
    /// colour (a single-series chart whose `c:spPr` held only `a:ln` in 123456 drew the
    /// whole line in 123456 while each marker took its own accent).
    pub(crate) fn series_line_color(
        &self,
        series: &ChartSeries<'_>,
    ) -> Result<ResolvedColor, RenderError> {
        Ok(self.line_color(series)?.unwrap_or(series.color))
    }

    /// The line of a series drawn `px` wide in `color`: in the pattern and the dash its `a:ln`
    /// states, with its `@cap`, and round joins. A series that states no cap is drawn with round
    /// ends, not the schema's square ones: PowerPoint for Mac 16.113 drew `chart-look.pptx` slide
    /// 15's unstated `sysDot` as round dots, exactly as slide 16's `cap rnd`, and slide 17's `cap
    /// flat` as square-ended ones. 16.114 drew a dash of its own (`a:custDash`) of 3 and 1 as wide
    /// as the line in lengths of 6.75 and 2.25 pt along a 2.25 pt line, and in its key
    /// (`testing/powerpoint-probes/side-legend`).
    pub(crate) fn series_stroke(
        &self,
        series: &ChartSeries<'_>,
        color: &ResolvedColor,
        px: f64,
    ) -> Result<OutlineSpec, RenderError> {
        let mut line = plain_line(*color, px);
        if let Some(stated) = self.env.drawn_outline(series.look.line)? {
            if let Some(pattern @ LineFill::Pattern(_)) = stated.fill {
                line.fill = pattern;
            }
            line.dash = stated.dash;
            line.custom_dash = stated.custom_dash;
            line.cap = stated.cap;
        }
        line.cap.get_or_insert(Cap::Round);
        line.join = Some(Join::Round);
        Ok(line)
    }

    /// The width a series' line is drawn at, px: what `a:ln @w` states, else
    /// [`series_line_factor`] times the theme's first line style.
    ///
    /// Measured in PowerPoint for Mac 16.113 on line and scatter series: `w` of 1, 3 and
    /// 6 pt came out 1.33, 4 and 8 px, and a series with no `c:spPr`, or with an `a:ln`
    /// stating no width, came out three times the first line style with no style, five
    /// times under style 9 and seven times under 26.
    pub(crate) fn series_line_px(&self, series: &ChartSeries<'_>) -> f64 {
        self.line_width(series)
            .unwrap_or_else(|| self.unstated_series_line_px())
    }

    /// The width of a series' line that states none, px.
    fn unstated_series_line_px(&self) -> f64 {
        pt_px(theme_line_pt(self) * series_line_factor(self.style))
    }
}

/// How many times the theme's first line style a built-in chart style draws a series line
/// stating no width: 3 under no style and rows 1 and 2 but 9 to 16, 5 under 9 to 24 and 33
/// to 48, 7 under 25 to 32 (a factor, not a width: under a 2 pt first style, styles 2, 9,
/// 17 and 33 drew 6, 10, 10 and 10 pt).
pub(crate) fn series_line_factor(style: Option<u32>) -> f64 {
    match style {
        Some(9..=24 | 33..=48) => 5.0,
        Some(25..=32) => 7.0,
        _ => 3.0,
    }
}

/// How a series' line is drawn.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LineShape {
    /// Smoothed, or straight from each point to the next.
    pub smooth: bool,
    /// Each segment by itself, as a chart shows its line point by point.
    pub apart: bool,
}

/// What the line of a series is drawn in.
///
/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/side-legend`, in line, scatter and radar
/// charts alike:
///
/// - where the points vary ([`varies_by_point`]) each segment is a line by itself, its dashes begun
///   anew, in the colour the series' `a:ln` states, else in the automatic colour of the point it ends
///   at;
/// - the `c:spPr` of a point's own `c:dPt` takes the place of the series' whole for the segment into
///   that point: what its `a:ln` does not state, or all of it where it has none, is the point's
///   automatic colour, the width of a line that states none and no dash, not what the series states.
///   It is drawn also where the series' line is hidden, and an `a:noFill` in it hides that segment;
/// - the segments between those run on in one line, that of an outline through the point it begins
///   at.
pub(crate) struct SeriesLine {
    /// The line the segments share, `None` for a hidden one.
    shared: Option<OutlineSpec>,
    /// Whether each segment is drawn by itself.
    varies: bool,
    /// Whether one drawn by itself takes the colour of its point: no `a:ln` states another.
    colored: bool,
}

/// What one segment of a series' line is drawn in.
enum Segment {
    /// The line it shares with the segments beside it.
    Shared,
    /// A line by itself, `None` for a hidden one.
    Own(Option<OutlineSpec>),
}

impl SeriesLine {
    /// The line of `series`.
    pub(crate) fn of(chart: &Chart<'_, '_>, series: &ChartSeries<'_>) -> Result<Self, RenderError> {
        let shared = if chart.line_hidden(series) {
            None
        } else {
            let color = chart.series_line_color(series)?;
            Some(chart.series_stroke(series, &color, chart.series_line_px(series))?)
        };
        let stated = chart.line_color(series)?.is_some() || chart.line_pattern(series)?.is_some();
        Ok(Self {
            shared,
            varies: varies_by_point(chart, series),
            colored: !stated,
        })
    }

    /// The line of the whole series, `None` for a hidden one.
    pub(crate) fn whole(self) -> Option<OutlineSpec> {
        self.shared
    }

    /// What the segment into point `index` of `series` is drawn in.
    fn segment(
        &self,
        chart: &Chart<'_, '_>,
        series: &ChartSeries<'_>,
        index: usize,
    ) -> Result<Segment, RenderError> {
        let index = index as u32;
        if let Some(own) = series.data_point(index).and_then(|p| p.look) {
            let stated = chart.env.outline(own.line)?;
            let color = point_color(chart, series, index);
            let line = line_or(stated.as_ref(), color, chart.unstated_series_line_px());
            return Ok(Segment::Own(line.map(|line| OutlineSpec {
                cap: line.cap.or(Some(Cap::Round)),
                join: Some(Join::Round),
                ..line
            })));
        }
        if !self.varies {
            return Ok(Segment::Shared);
        }
        Ok(Segment::Own(self.shared.clone().map(|line| {
            if self.colored {
                let fill = LineFill::Solid(point_color(chart, series, index));
                OutlineSpec { fill, ..line }
            } else {
                line
            }
        })))
    }

    /// The line the segment into point `index` of `series` is drawn in, which the key of that point
    /// draws; `None` for a hidden one.
    pub(crate) fn segment_into(
        &self,
        chart: &Chart<'_, '_>,
        series: &ChartSeries<'_>,
        index: usize,
    ) -> Result<Option<OutlineSpec>, RenderError> {
        Ok(match self.segment(chart, series, index)? {
            Segment::Shared => self.shared.clone(),
            Segment::Own(line) => line,
        })
    }

    /// The line through `runs`, the points of `series`, in pieces in their order, each with the point
    /// it ends at. A run that ends at the point it begins at is closed.
    pub(crate) fn through(
        &self,
        chart: &Chart<'_, '_>,
        series: &ChartSeries<'_>,
        runs: &[Run],
        shape: LineShape,
    ) -> Result<Vec<(usize, Vec<Item>)>, RenderError> {
        let mut out = Vec::new();
        for run in runs {
            let segments = run.len().saturating_sub(1);
            let closed = segments > 1 && run[0].0 == run[segments].0;
            let mut into = (0..segments)
                .map(|at| self.segment(chart, series, run[at + 1].0))
                .collect::<Result<Vec<Segment>, RenderError>>()?;
            let mut run = Cow::Borrowed(run);
            // A closed line is told in pieces from its first segment drawn by itself on.
            let own = |segment: &Segment| matches!(segment, Segment::Own(_));
            if let Some(first) = into.iter().position(own).filter(|_| closed) {
                into.rotate_left(first);
                let run = run.to_mut();
                run.pop();
                run.rotate_left(first);
                run.push(run[0]);
            }
            let places: Vec<(f64, f64)> = run.iter().map(|(_, place)| *place).collect();
            let mut draw = |part: Range<usize>, line: Option<&OutlineSpec>| {
                let Some(line) = line.filter(|_| !part.is_empty()) else {
                    return Ok(());
                };
                let end = run[part.end].0;
                let path = if closed && part.len() == segments {
                    polygon(&places[..segments])?
                } else {
                    line_path(&places, part, shape.smooth)?
                };
                if let Some(path) = path {
                    let drawn = chart.env.path_item(path, None, Some(line))?;
                    out.push((end, drawn.into_iter().collect()));
                }
                Ok::<(), RenderError>(())
            };
            // Where the piece the segments share begins.
            let mut begun = 0;
            for (at, segment) in into.into_iter().enumerate() {
                let own = match segment {
                    Segment::Own(line) => line,
                    Segment::Shared if shape.apart => self.shared.clone(),
                    Segment::Shared => continue,
                };
                draw(begun..at, self.shared.as_ref())?;
                draw(at..at + 1, own.as_ref())?;
                begun = at + 1;
            }
            draw(begun..segments, self.shared.as_ref())?;
        }
        Ok(out)
    }
}
