//! The names of a radar chart's categories, set round its web, and what room they take there.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `radars`: webs of two to
//! a hundred spokes in frames of 130 to 720 by 160 to 405 pt, with names of one letter to twelve words
//! at 8 to 44 pt, level and turned by 10 to 90 degrees. The room over and under the web is settled before
//! the lines the names are drawn in, and by other widths: level names take there what they would along
//! the foot of a plot of as many slots as half of the spokes.

use typecore_model::chart::ChartAxis;

use super::{LEVEL, Names, OVERLAID_SLOTS, Setter, cosine, is_upright, lines_in, shown, sine};
use crate::chart::common::axis::names::turned_extent;
use crate::chart::common::axis::{AxisText, axis_text};
use crate::chart::common::breaks::{NameLine, block};
use crate::chart::common::line::face_lines;
use crate::chart::common::pt_px;
use crate::chart::context::Chart;
use crate::chart::text::holds_east_asian;
use crate::error::RenderError;

/// How many lines of a level name are drawn at most: as many as stand in the radius of the web times so
/// much, over the number of its spokes.
const LINES_SHARE: f64 = 4.0;

/// What names keep clear of the web, pt: over and under it a tick mark's length and so much more, beside
/// it a quarter of a line and so much more; and how much of that they do under those of groups.
const CLEAR_UP_PT: f64 = 0.75;
const CLEAR_ACROSS_PT: f64 = 3.0;
const GROUPED_SHARE: f64 = 0.5;

/// How much of what `c:lblOffset` moves names along an axis by it keeps names round a web clear.
const OFFSET_SHARE: f64 = 0.5;

/// The names of the categories of a radar chart.
pub(crate) struct RoundNames<'c, 'd, 'e> {
    chart: &'c Chart<'d, 'e>,
    text: AxisText,
    names: Vec<String>,
    /// One name of so many is drawn.
    step: usize,
    /// The number of the categories.
    count: usize,
    /// The height of a line of them, px: the axis' line, or the highest of the faces the names with East
    /// Asian words are drawn in.
    line: f64,
    /// What they keep clear of the web over and under it and beside it, px.
    clear: (f64, f64),
}

impl<'c, 'd, 'e> RoundNames<'c, 'd, 'e> {
    /// The names `axis` gives the `count` categories of `chart`: their numbers where it states none, and
    /// `None` where every one is empty.
    pub(crate) fn of(
        chart: &'c Chart<'d, 'e>,
        axis: Option<&ChartAxis<'_>>,
        count: usize,
    ) -> Result<Option<Self>, RenderError> {
        let text = axis_text(chart, axis)?;
        let mut names = shown(&chart.grouped_names());
        if names.is_empty() {
            names = (1..=count).map(|place| place.to_string()).collect();
        }
        if names.iter().all(String::is_empty) {
            return Ok(None);
        }
        let line = names
            .iter()
            .filter_map(|name| {
                face_lines(chart, (&text.look, text.metrics), &[name.clone().into()])
            })
            .flatten()
            .map(|face| face.line * text.size)
            .fold(text.line(), f64::max);
        let share = if chart.category_levels.is_empty() {
            1.0
        } else {
            GROUPED_SHARE
        };
        let up = text.mark_length() + OFFSET_SHARE * text.offset;
        Ok(Some(Self {
            clear: (
                share * pt_px(CLEAR_UP_PT) + up,
                share * pt_px(CLEAR_ACROSS_PT) + text.line() / 4.0,
            ),
            chart,
            names,
            step: axis
                .and_then(|axis| axis.tick_label_skip)
                .map_or(1, |n| n.max(1) as usize),
            count,
            line,
            text,
        }))
    }

    fn setter(&self) -> Setter<'_, 'd, 'e> {
        Setter {
            chart: self.chart,
            text: &self.text,
            names: &self.names,
        }
    }

    fn turn(&self) -> f64 {
        self.text.turn.unwrap_or(LEVEL)
    }

    /// The room the names take over and under a web, px, the categories sharing the width `width`, the
    /// names at most `high` px high.
    ///
    /// Level names take the lines they break into between their words in a slot, two shares of the width;
    /// where a word is wider than that or those lines are higher than `high`, the lines they take over one
    /// another. Upright names take their widest line in lines `high` px long, and leaning ones one line
    /// each, cut where it would be higher than that; one with East Asian words that would takes all of it.
    pub(crate) fn over(&self, width: f64, high: f64) -> f64 {
        let setter = self.setter();
        let turn = self.turn();
        let up = if turn.abs() < f64::EPSILON {
            let slot = 2.0 * width / (self.count + 1) as f64;
            (self.level_lines(&setter, slot, high).max(1) as f64 * self.line).min(high)
        } else if is_upright(turn) {
            let on_ems = |line: &str| self.on_ems(line);
            let lines = setter.every(self.step, |name| block(name, high, usize::MAX, on_ems));
            let widths = lines.iter().flatten().map(|line| on_ems(line.own()));
            widths.fold(0.0, f64::max)
        } else {
            let long = self.long(turn, high);
            let past = |name: &String| holds_east_asian(name) && self.on_ems(name) > long;
            if self.names.iter().step_by(self.step).any(past) {
                high
            } else {
                self.extent(turn, setter.widest(&self.leaning(&setter, long)), 1)
                    .1
            }
        };
        self.clear.0 + up
    }

    /// The width of `text` with an em for each of its East Asian letters, px: what turned names count for
    /// where they take room over a web.
    fn on_ems(&self, text: &str) -> f64 {
        let letters: String = text
            .chars()
            .filter(|letter| holds_east_asian(letter.encode_utf8(&mut [0; 4])))
            .collect();
        let width = self.chart.measure(&self.text.look, text);
        if letters.is_empty() {
            return width;
        }
        let ems = letters.chars().count() as f64 * self.text.size;
        width - self.chart.measure(&self.text.look, &letters) + ems
    }

    /// How many lines level names take in slots `slot` px wide, where they are at most `high` px high.
    fn level_lines(&self, setter: &Setter<'_, '_, '_>, slot: f64, high: f64) -> usize {
        let most = |lines: &[Vec<NameLine>]| lines.iter().map(Vec::len).max().unwrap_or(0);
        let level = most(&setter.every(self.step, |name| setter.broken(name, slot)));
        if setter.widest_word() <= slot && level as f64 * self.line <= high {
            return level;
        }
        let over = lines_in(high, self.line);
        most(&setter.every(self.step, |name| {
            setter.block(name, OVERLAID_SLOTS * slot, over)
        }))
    }

    /// How long a line leaning by `turn` is that is `high` px high.
    fn long(&self, turn: f64, high: f64) -> f64 {
        ((high - self.line * cosine(turn)) / sine(turn)).max(0.0)
    }

    /// The names each on one line, cut where it would be longer than `long` px.
    fn leaning(&self, setter: &Setter<'_, '_, '_>, long: f64) -> Vec<Vec<NameLine>> {
        setter.every(self.step, |name| setter.block(name, long, 1))
    }

    /// How far a name of `lines` lines, the widest `width` px, reaches across and up, turned by `turn`.
    fn extent(&self, turn: f64, width: f64, lines: usize) -> (f64, f64) {
        turned_extent(turn, width, lines as f64 * self.line)
    }

    /// The names as they are drawn round a web that the height of its room lets reach `radius` px: level
    /// ones in lines at most `long` px wide, turned ones at most `long` px high, and in no more lines than
    /// they find room for. The lines of upright names are as long as the slots of level ones would be in a
    /// plot as wide as that web.
    pub(crate) fn drawn(&self, long: f64, radius: f64) -> Names {
        let setter = self.setter();
        let turn = self.turn();
        let lines = if turn.abs() < f64::EPSILON {
            let most = lines_in(LINES_SHARE * radius / self.count.max(1) as f64, self.line);
            setter.every(self.step, |name| setter.block(name, long.max(0.0), most))
        } else if is_upright(turn) {
            let slot = 4.0 * radius / (self.count + 1) as f64;
            let most = lines_in(long, self.line);
            setter.every(self.step, |name| setter.block(name, slot, most))
        } else {
            self.leaning(&setter, self.long(turn, long))
        };
        Names {
            turn,
            lines,
            extent: 0.0,
            ends: (0.0, 0.0),
            date_step: None,
            levels: Vec::new(),
        }
    }

    /// The room `names` take beside the web, px.
    pub(crate) fn beside(&self, names: &Names) -> f64 {
        let widest = self.setter().widest(&names.lines);
        let most = names.lines.iter().map(Vec::len).max().unwrap_or(0);
        self.clear_beside() + self.extent(names.turn, widest, most).0
    }

    /// What names keep clear of the web beside it, px.
    pub(crate) fn clear_beside(&self) -> f64 {
        self.clear.1
    }
}

impl Setter<'_, '_, '_> {
    /// The width of the widest of the lines of all names, px.
    fn widest(&self, lines: &[Vec<NameLine>]) -> f64 {
        lines
            .iter()
            .map(|lines| self.block_width(lines))
            .fold(0.0, f64::max)
    }
}
