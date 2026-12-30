//! The lines of a chart's series: what the line of one and each segment of it are drawn in, and the
//! paths a line runs in.

use std::borrow::Cow;
use std::ops::Range;

use typecore_color::ResolvedColor;
use typecore_draw::Item;
use typecore_model::chart::{ChartSeries, ChartType};

use super::blanks::Run;
use super::colors::{point_color, varies_by_point};
use super::pt_px;
use super::smooth::{line_box, line_is_smooth, line_path};
use super::within::series_box;
use crate::chart::context::Chart;
use crate::chart::paint::{Outline, UNSTATED_LINE_PT, line_or, polygon};
use crate::chart::style;
use crate::error::RenderError;
use crate::spec::OutlineSpec;
use crate::spec::line::{Cap, Join};
use crate::units::px;

impl Chart<'_, '_> {
    /// The line of a series whose `a:ln` is `stated` and whose automatic colour is `color`: what that leaves
    /// out is the chart style's line of a series, and its corners are round whatever it says of them.
    ///
    /// A line stating no cap has round ends, not the schema's square ones: PowerPoint for Mac 16.113 drew
    /// `chart-look.pptx` slide 15's unstated `sysDot` as round dots, exactly as slide 16's `cap rnd`, and
    /// slide 17's `cap flat` as square-ended ones. 16.114 drew a dash of its own (`a:custDash`) of 3 and 1
    /// as wide as the line in lengths of 6.75 and 2.25 pt along a 2.25 pt line, and in its key
    /// (`testing/powerpoint-probes/side-legend`).
    fn series_line(
        &self,
        stated: Option<&Outline>,
        color: ResolvedColor,
    ) -> Result<Option<OutlineSpec>, RenderError> {
        let paints = self.env.paints();
        let style = style::series_line(self.data, color, &paints, self.env.schemes.formats)?;
        Ok(line_or(stated, style.as_ref()).map(|line| OutlineSpec {
            cap: line.cap.or(Some(Cap::Round)),
            join: Some(Join::Round),
            ..line
        }))
    }

    /// The width a series' line is drawn at, px: what `a:ln @w` states, else the chart style's.
    ///
    /// Measured in PowerPoint for Mac 16.113 on line and scatter series: `w` of 1, 3 and
    /// 6 pt came out 1.33, 4 and 8 px, and a series with no `c:spPr`, or with an `a:ln`
    /// stating no width, came out as wide as the style draws one.
    pub(crate) fn series_line_px(&self, series: &ChartSeries<'_>) -> f64 {
        self.series_line_width(series)
            .unwrap_or(pt_px(UNSTATED_LINE_PT))
    }

    /// [`Self::series_line_px`]; `None` where neither the series nor the theme's first line style states a
    /// width.
    pub(crate) fn series_line_width(&self, series: &ChartSeries<'_>) -> Option<f64> {
        let stated = series.look.line.and_then(|ln| ln.w);
        match stated.filter(|width| width.0 >= 0) {
            Some(width) => Some(px(width.0)),
            None => style::series_line_width(self.data, self.env.schemes.formats),
        }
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
///   anew, in the fill the series' `a:ln` states, else in the automatic colour of the point it ends
///   at;
/// - the `c:spPr` of a point's own `c:dPt` takes the place of the series' whole for the segment into
///   that point: what its `a:ln` does not state, or all of it where it has none, is the style's line of a
///   series in the point's automatic colour, not what the series states. It is drawn also where the series'
///   line is hidden, and an `a:noFill` in it hides that segment;
/// - the segments between those run on in one line, that of an outline through the point it begins
///   at.
pub(crate) struct SeriesLine {
    /// What the series' `a:ln` states.
    stated: Option<Outline>,
    /// The line the segments share, `None` for a hidden one.
    shared: Option<OutlineSpec>,
    /// Whether each segment is drawn by itself.
    varies: bool,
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
        let stated = chart.env.outline(series.look.line)?;
        Ok(Self {
            shared: chart.series_line(stated.as_ref(), series.automatic)?,
            stated,
            varies: varies_by_point(chart, series),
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
        let color = point_color(chart, series, index);
        if let Some(own) = series.data_point(index).and_then(|p| p.look) {
            let stated = chart.env.outline(own.line)?;
            return Ok(Segment::Own(chart.series_line(stated.as_ref(), color)?));
        }
        if !self.varies {
            return Ok(Segment::Shared);
        }
        let line = chart.series_line(self.stated.as_ref(), color)?;
        Ok(Segment::Own(line))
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

/// The line of a series as it is drawn.
#[derive(Default)]
pub(crate) struct LaidLine {
    /// Its shadow, for the caller to draw under the lines and the markers of every series.
    pub shadow: Vec<Item>,
    /// The line over its glow.
    pub drawn: Vec<Item>,
}

/// The line of `series`, the one numbered `index`, whose `pieces` run through `places`, cut at `plot` with
/// what its effects draw. The pieces of a build are keyed one by one, each with its point.
///
/// PowerPoint 16.113.2 drew a leaning shadow of a line up to the plot's right side and a flipped one down to
/// its bottom.
pub(crate) fn lay_line(
    chart: &Chart<'_, '_>,
    (index, series): (usize, &ChartSeries<'_>),
    pieces: Vec<(usize, Vec<Item>)>,
    places: &[Option<(f64, f64)>],
    plot: (f64, f64, f64, f64),
) -> Result<LaidLine, RenderError> {
    let whole: Vec<Item> = pieces
        .iter()
        .flat_map(|(_, piece)| piece)
        .cloned()
        .collect();
    let held: Vec<(f64, f64)> = places.iter().flatten().copied().collect();
    let smooth = chart.chart_type != ChartType::Stock && line_is_smooth(series);
    let under = match line_box(&held, smooth) {
        Some(through) => chart.under_line(series, &whole, through)?,
        None => return Ok(LaidLine::default()),
    };
    let cut_at = series_box(plot);
    let shadow = chart.mark_within((index, None, "h"), under.shadow, cut_at)?;
    let mut drawn = chart.mark_within((index, None, "g"), under.glow, cut_at)?;
    if chart.env.marks.is_some() {
        for (point, segment) in pieces {
            drawn.extend(chart.mark_within((index, Some(point), "s"), segment, cut_at)?);
        }
    } else {
        drawn.extend(whole);
    }
    Ok(LaidLine {
        shadow: chart.within(shadow, cut_at)?,
        drawn: chart.within(drawn, cut_at)?,
    })
}
