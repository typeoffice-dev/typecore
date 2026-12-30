//! The lines of an axis's tick labels set where they stand: under and over an axis along the plot, beside
//! one up it.

use typecore_draw::Item;
use typecore_text::drawn::label::Anchor;

use super::AxisText;
use crate::chart::common::axis::setting::is_upright;
use crate::chart::common::breaks::NameLine;
use crate::chart::common::line::face_lines;
use crate::chart::context::Chart;
use crate::chart::text::holds_east_asian;
use crate::error::RenderError;

/// How far a name that reads upward is turned, degrees clockwise.
const READING_UP: f64 = -90.0;

/// The axis line the names of an axis along the plot stand under or over, px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Stand {
    Under(f64),
    Over(f64),
}

impl AxisText {
    /// The first baseline of `lines` lines whose block's middle stands at `middle`.
    fn first_baseline(&self, middle: f64, lines: usize) -> f64 {
        middle + self.ascent() - lines as f64 * self.line() / 2.0
    }

    /// How high each of `lines`, the lines of one name, is and how far under the top of the first each
    /// stands its baseline, px. Those of a name with East Asian words are as high as the lines of the
    /// faces they are drawn in.
    pub(in crate::chart::common::axis) fn stood(
        &self,
        chart: &Chart<'_, '_>,
        lines: &[NameLine],
    ) -> Vec<(f64, f64)> {
        let Some(faces) = face_lines(chart, (&self.look, self.metrics), lines) else {
            let line = self.line();
            let baseline = |at: usize| self.ascent() + at as f64 * line;
            return (0..lines.len()).map(|at| (line, baseline(at))).collect();
        };
        let baselines = self.text_line().on_whole_points(&faces);
        let high = faces.iter().map(|face| face.line * self.size);
        high.zip(baselines).collect()
    }

    /// How high `lines`, the lines of one level name, stand together, px: a name with East Asian words as high
    /// as the lines of the faces it is drawn in.
    pub(crate) fn height_of(&self, chart: &Chart<'_, '_>, lines: &[NameLine]) -> f64 {
        match face_lines(chart, (&self.look, self.metrics), lines) {
            Some(faces) => faces.iter().map(|face| face.line * self.size).sum(),
            None => lines.len() as f64 * self.line(),
        }
    }

    /// The lines of one name, turned by `turn`, at the foot or the top of a plot, its category's
    /// slot `slot` px wide around `cx`.
    ///
    /// The box of level lines starts two thirds of the ascent from the axis, each line aligned in
    /// the slot. A turned name's box starts there too: the end nearer the axis stands on the tick,
    /// upright ones their middle, their lines beside one another and centred in their box.
    ///
    /// Under the axis the lines of a level name with East Asian words are as high as those of their faces:
    /// PowerPoint 16.114 for Mac stood Korean names of 18 pt 34.5 pt under the axis of a chart in Calibri and
    /// kept 9.15 pt more room for them than for Latin ones
    /// (`testing/powerpoint-probes/chart-drawing`, `dates` slide 65).
    pub(crate) fn set_along(
        &self,
        chart: &Chart<'_, '_>,
        (turn, lines): (f64, &[NameLine]),
        (cx, slot): (f64, f64),
        stand: Stand,
    ) -> Result<Vec<Item>, RenderError> {
        let count = lines.len();
        if turn.abs() < f64::EPSILON {
            let (x, anchor) = self.in_slot(cx, slot);
            let first = match stand {
                Stand::Under(axis_y) => {
                    if let Some(faces) = face_lines(chart, (&self.look, self.metrics), lines) {
                        let top = self.below(axis_y) - self.ascent();
                        let baselines = self.text_line().on_whole_points(&faces);
                        let baselines = baselines.iter().map(|baseline| top + baseline);
                        return self.lines_on(chart, lines, (x, baselines), anchor, None);
                    }
                    self.below(axis_y)
                }
                Stand::Over(axis_y) => {
                    self.above(axis_y) - count.saturating_sub(1) as f64 * self.line()
                }
            };
            return self.lines(chart, lines, (x, first), anchor, None);
        }
        let width = self.widest_of(chart, lines);
        let (_, across) = self.block_extent(turn, width, count);
        let away = self.box_gap() + self.offset + across / 2.0;
        let along = libm::cos(turn.to_radians()) * width / 2.0;
        let lean = if is_upright(turn) {
            0.0
        } else {
            along.copysign(turn)
        };
        let (x, y) = match stand {
            Stand::Under(axis_y) => (cx + lean, axis_y + away),
            Stand::Over(axis_y) => (cx - lean, axis_y - away),
        };
        self.lines(
            chart,
            lines,
            (x, self.first_baseline(y, count)),
            Anchor::Middle,
            Some((turn, x, y)),
        )
    }

    /// The lines of one label, turned by `turn`, beside an axis up the plot, `tick_y` its tick and
    /// `near_x` where its box ends on the side of the axis, `right` of it or left.
    ///
    /// A leaning label's end stands level with the tick, an upright one's middle. The lines of a
    /// label of several are centred in their box.
    pub(crate) fn set_beside(
        &self,
        chart: &Chart<'_, '_>,
        (turn, lines): (f64, &[NameLine]),
        (near_x, tick_y): (f64, f64),
        right: bool,
    ) -> Result<Vec<Item>, RenderError> {
        let count = lines.len();
        let level = turn.abs() < f64::EPSILON;
        if level && count == 1 {
            let anchor = if right { Anchor::Start } else { Anchor::End };
            let baselines = self.baselines_beside(chart, lines, tick_y).into_iter();
            return self.lines_on(chart, lines, (near_x, baselines), anchor, None);
        }
        let width = self.widest_of(chart, lines);
        let (across, _) = self.block_extent(turn, width, count);
        let outward = if right { 1.0 } else { -1.0 };
        let x = near_x + outward * across / 2.0;
        if level {
            let baselines = self.baselines_beside(chart, lines, tick_y).into_iter();
            return self.lines_on(chart, lines, (x, baselines), Anchor::Middle, None);
        }
        let y = if is_upright(turn) {
            tick_y
        } else {
            tick_y + outward * libm::sin(turn.to_radians()) * width / 2.0
        };
        self.lines(
            chart,
            lines,
            (x, self.first_baseline(y, count)),
            Anchor::Middle,
            Some((turn, x, y)),
        )
    }

    /// The baselines of `lines`, the lines of one level name beside an axis up the plot, the middle of their box
    /// on its tick at `tick_y`.
    ///
    /// The lines of a name with East Asian words are as high as those of the faces they are drawn in: PowerPoint
    /// 16.114 for Mac stood Korean names of 18 pt 1.2 to 1.4 pt lower beside the bars of a chart in Calibri than
    /// Latin ones (`testing/powerpoint-probes/chart-drawing`, `tiers` slide 46).
    fn baselines_beside(&self, chart: &Chart<'_, '_>, lines: &[NameLine], tick_y: f64) -> Vec<f64> {
        if let Some(faces) = face_lines(chart, (&self.look, self.metrics), lines) {
            let deep: f64 = faces.iter().map(|face| face.line * self.size).sum();
            let top = tick_y - (deep + self.over_line()) / 2.0;
            let baselines = self.text_line().on_whole_points(&faces);
            return baselines.iter().map(|baseline| top + baseline).collect();
        }
        let line = self.line();
        let first = self.beside(tick_y) - lines.len().saturating_sub(1) as f64 * line / 2.0;
        let baseline = |at: usize| first + at as f64 * line;
        (0..lines.len()).map(baseline).collect()
    }

    /// How high the lines of the name of a group are together, and how far under the top of the first each stands
    /// its baseline, px.
    ///
    /// They keep the gap between them that their face states: PowerPoint 16.114 for Mac stood two lines of 18 pt
    /// Arial 20.7 pt apart, 0.6 pt more than the face's extent, in a row as much higher
    /// (`testing/powerpoint-probes/chart-drawing`, `tiers` slide 9). The line of a face with East Asian words holds
    /// its own.
    pub(crate) fn group_lines(&self, chart: &Chart<'_, '_>, lines: &[NameLine]) -> (f64, Vec<f64>) {
        let stood = self.stood(chart, lines);
        let gap = if lines.iter().any(|line| holds_east_asian(&line.text)) {
            0.0
        } else {
            (self.size * self.metrics.hhea_line - self.line()).max(0.0)
        };
        let high: f64 = stood.iter().map(|(high, _)| high).sum();
        let baselines = stood.iter().enumerate();
        let baselines = baselines.map(|(at, (_, baseline))| baseline + at as f64 * gap);
        let between = lines.len().saturating_sub(1) as f64 * gap;
        (high + between, baselines.collect())
    }

    /// `lines`, the lines of the name of a group that reads upward, side by side from `left`, their middles at
    /// `middle`.
    pub(crate) fn set_upward(
        &self,
        chart: &Chart<'_, '_>,
        lines: &[NameLine],
        (left, middle): (f64, f64),
    ) -> Result<Vec<Item>, RenderError> {
        let (_, baselines) = self.group_lines(chart, lines);
        let baselines = baselines.iter().map(|baseline| middle + baseline);
        let turn = Some((READING_UP, left, middle));
        self.lines_on(chart, lines, (left, baselines), Anchor::Middle, turn)
    }

    /// The widest of `lines`, px.
    pub(in crate::chart::common::axis) fn widest_of(
        &self,
        chart: &Chart<'_, '_>,
        lines: &[NameLine],
    ) -> f64 {
        lines
            .iter()
            .map(|line| chart.measure(&self.look, line.own()))
            .fold(0.0, f64::max)
    }

    /// `lines` one under another from the baseline `first`, all turned about one point.
    fn lines(
        &self,
        chart: &Chart<'_, '_>,
        lines: &[NameLine],
        (x, first): (f64, f64),
        anchor: Anchor,
        turn: Option<(f64, f64, f64)>,
    ) -> Result<Vec<Item>, RenderError> {
        let baselines = (0..lines.len()).map(|at| first + at as f64 * self.line());
        self.lines_on(chart, lines, (x, baselines), anchor, turn)
    }

    /// `lines` each on its baseline of `baselines`, all turned about one point.
    fn lines_on(
        &self,
        chart: &Chart<'_, '_>,
        lines: &[NameLine],
        (x, baselines): (f64, impl Iterator<Item = f64>),
        anchor: Anchor,
        turn: Option<(f64, f64, f64)>,
    ) -> Result<Vec<Item>, RenderError> {
        let widest = self.widest_of(chart, lines);
        let mut out = Vec::new();
        for (line, baseline) in lines.iter().zip(baselines) {
            out.extend(self.one_line(chart, (line, widest), (x, baseline), anchor, turn)?);
        }
        Ok(out)
    }

    /// One line of a name whose lines are `widest` px wide, on the baseline `y`, turned about a point. One
    /// that is cut stands where it would without its ellipsis, which hangs past its end; of one with East
    /// Asian words hangs only what is wider than the name's lines
    /// (`testing/powerpoint-probes/chart-drawing`, `radars`).
    pub(in crate::chart::common::axis) fn one_line(
        &self,
        chart: &Chart<'_, '_>,
        (line, widest): (&NameLine, f64),
        (x, y): (f64, f64),
        anchor: Anchor,
        turn: Option<(f64, f64, f64)>,
    ) -> Result<Vec<Item>, RenderError> {
        let whole = chart.measure(&self.look, &line.text);
        let past = if holds_east_asian(line.own()) {
            (whole - widest).max(0.0)
        } else {
            whole - chart.measure(&self.look, line.own())
        };
        let x = match anchor {
            Anchor::Start => x,
            Anchor::Middle => x + past / 2.0,
            Anchor::End => x + past,
        };
        chart.label(&self.look, &line.text, (x, y), anchor, turn)
    }
}
