//! How the names of an axis are set: which of them are drawn, how far they turn and where they
//! break into lines.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/axis-readings`, `names`, `turns`, `low`,
//! `region` and `stated-turns`: 280 column, line and bar charts of 2 to 200 names of one to eighty
//! words, in frames of 130 to 720 by 80 to 400 pt, at 10 to 20 pt, with and without a turn or a
//! `c:tickLblSkip` of their own.

use std::f64::consts::FRAC_1_SQRT_2;

use self::breaking::words;
pub(crate) use self::levels::{Group, LevelNames};
pub(crate) use self::room::{END_MARGIN, NameRoom};
pub(crate) use self::round::RoundNames;
use super::names::AxisText;
use crate::chart::common::breaks::{LINE_BREAK, NameLine};
use crate::chart::context::Chart;
use crate::chart::dates::DateStep;

mod breaking;
mod dates;
mod levels;
mod room;
mod round;

/// How far a name leans where the axis states no turn and level names do not fit: up to the right
/// where the names drawn stand that far apart, upright where they stand closer.
const LEANING: f64 = -45.0;
const UPRIGHT: f64 = -90.0;
const LEVEL: f64 = 0.0;

/// How many slots a line of a name set level over its neighbours' is wide.
const OVERLAID_SLOTS: f64 = 5.0;

/// Leaning names that find less room than this share of their length are set level over one another,
/// where the words before the first one wider than a slot make up [`LEAST_LEVEL`] of them.
///
/// Seven words lay level at 0.646 of their length and leaned at 0.661, two words leaned at 0.670
/// (`low` slides 28 to 32, `cut` slides 11 to 19). Of a name whose words before the wide one made up 0.54 of it none leaned at 0.28 to 0.60;
/// at 0.40 and less they leaned however little of them was left, down to a few letters of the first
/// word (`kept`).
const LEAST_KEPT: f64 = 0.655;
const LEAST_LEVEL: f64 = 0.5;

/// The most characters of a name that are set. No page shows more of one, and a document's name
/// can be of any length.
const MAX_NAME_CHARS: usize = 1024;

/// An axis's names as they are set.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Names {
    /// How far they are turned, degrees clockwise.
    pub turn: f64,
    /// The lines of each name, none of a name that is left out.
    pub lines: Vec<Vec<NameLine>>,
    /// How far the names reach away from the axis from where their boxes start, px.
    pub extent: f64,
    /// Where the plot starts and ends, from each end of the room the names were set in.
    pub ends: (f64, f64),
    /// The major step of a date axis stating none.
    pub date_step: Option<DateStep>,
    /// The names of the outer levels of an axis that draws several, the innermost first.
    pub levels: Vec<LevelNames>,
}

/// What sets the names of one axis: their text, measured by the chart they belong to.
struct Setter<'c, 'd, 'e> {
    chart: &'c Chart<'d, 'e>,
    text: &'c AxisText,
    names: &'c [String],
}

impl Names {
    /// `names` set along an axis at the foot or the top of a plot in `room`, every `skip`th of
    /// them drawn where the axis states it.
    pub(crate) fn along(
        chart: &Chart<'_, '_>,
        text: &AxisText,
        names: &[String],
        room: &NameRoom,
        skip: Option<u32>,
    ) -> Self {
        let names = shown(names);
        let setter = Setter {
            chart,
            text,
            names: &names,
        };
        let skip = skip.map(|n| n.max(1) as usize);
        match text.turn {
            Some(turn) if turn.abs() > f64::EPSILON => setter.turned(turn, room, skip),
            Some(_) => setter.level(room, skip),
            None => setter.fitted(room, skip),
        }
    }

    /// `names` set up the side of a plot in `room`, whose `along` runs up the axis from its foot
    /// and whose `across` is the most a line is wide, every `skip`th of them drawn where the axis
    /// states it.
    ///
    /// Names stating no turn stay level, in as many lines as the slots of those drawn hold, and
    /// break within a word wider than the line (`turns` slides 47 to 59, `low` slides 48 to 57). A
    /// stated turn leans them in one line, or stands them on end in lines as long as the slots
    /// (`stated-turns` slides 21 to 27), the fewest left out that let every word stand in those of the names drawn
    /// (`testing/powerpoint-probes/chart-drawing`, `tiers` slides 37 and 38).
    pub(crate) fn beside(
        chart: &Chart<'_, '_>,
        text: &AxisText,
        names: &[String],
        room: &NameRoom,
        skip: Option<u32>,
    ) -> Self {
        let names = shown(names);
        let setter = Setter {
            chart,
            text,
            names: &names,
        };
        let turn = text.turn.unwrap_or(0.0);
        let line = text.line();
        let slot = room.slot(room.taken);
        let level = turn.abs() < f64::EPSILON;
        let apart = if level {
            line
        } else if is_upright(turn) {
            line.max(setter.widest_word())
        } else {
            line / sine(turn).max(cosine(turn))
        };
        let step = skip.map_or_else(|| steps(apart, slot, names.len()), |n| n.max(1) as usize);
        let width = step as f64 * slot;
        let lines = setter.every(step, |name| {
            if level {
                let mut lines = setter.block(name, room.across, lines_in(width, line));
                // The space after a name keeps its line as much further from the axis.
                if name.ends_with(' ') {
                    let last = lines.pop();
                    lines.extend(last.map(NameLine::spaced));
                }
                lines
            } else if is_upright(turn) {
                setter.broken(name, width)
            } else {
                vec![NameLine::from(name.to_owned())]
            }
        });
        let extent = lines
            .iter()
            .filter(|lines| !lines.is_empty())
            .map(|lines| {
                text.block_extent(turn, setter.block_width(lines), lines.len())
                    .0
            })
            .fold(0.0, f64::max);
        let ends = if level {
            room.taken
        } else {
            let run = |name: &str| {
                if is_upright(turn) {
                    setter.block_width(&setter.broken(name, width)) / 2.0
                } else {
                    setter.width(name) * sine(turn)
                }
            };
            room.ends(setter.reach(room, turn, &run, line * cosine(turn)), false)
        };
        Self {
            turn,
            lines,
            extent,
            ends,
            date_step: None,
            levels: Vec::new(),
        }
    }
}

/// As much of each of `names` as is set.
fn shown(names: &[String]) -> Vec<String> {
    names
        .iter()
        .map(|name| name.chars().take(MAX_NAME_CHARS).collect())
        .collect()
}

/// The least number of slots of `slot` px as wide as `least`, at most `count`.
fn steps(least: f64, slot: f64, count: usize) -> usize {
    if slot <= 0.0 {
        return count.max(1);
    }
    ((least / slot).ceil() as usize).clamp(1, count.max(1))
}

/// How many lines `line` px high stand in `room` px, at least one.
fn lines_in(room: f64, line: f64) -> usize {
    ((room / line).floor() as usize).max(1)
}

impl Setter<'_, '_, '_> {
    /// The width of `text`, of its widest line where it has several. A category without a name, of
    /// which a chart may state very many, is not measured.
    fn width(&self, text: &str) -> f64 {
        if text.is_empty() {
            return 0.0;
        }
        text.split(LINE_BREAK)
            .map(|line| self.chart.measure(&self.text.look, line))
            .fold(0.0, f64::max)
    }

    /// The names as an axis stating no turn sets them.
    ///
    /// Level, broken between words, where no word is wider than a name's share of the axis before
    /// the names at the ends take room. Else leaning or upright by how far apart the names drawn stand: every
    /// `step`th, the fewest left out that keep a line's height between two. A stated step is kept
    /// whatever it leaves. Where the lines of level names are higher than the room, or leaning
    /// names would be cut too short ([`LEAST_KEPT`]), they are set level over one another.
    fn fitted(&self, room: &NameRoom, skip: Option<usize>) -> Names {
        let slot = room.slot(room.taken);
        let stated = skip.unwrap_or(1);
        if self.widest_word() <= stated as f64 * room.share() {
            let names = self.level_at(room, stated);
            let high = self.text.box_gap() + names.extent > room.across;
            return if high {
                self.overlaid(room, stated)
            } else {
                names
            };
        }
        let line = self.text.line();
        let step = skip.unwrap_or_else(|| steps(line, slot, self.names.len()));
        let turn = if room.leans && step as f64 * slot >= line / FRAC_1_SQRT_2 {
            LEANING
        } else {
            UPRIGHT
        };
        let limit = self.turned_limit(turn, room);
        let short = self.names.iter().step_by(step).any(|name| {
            let width = self.width(name);
            limit < LEAST_KEPT * width
                && self.before_wide(name, stated as f64 * slot) >= LEAST_LEVEL * width
        });
        if short {
            return self.overlaid(room, stated);
        }
        self.turned_by(turn, room, step)
    }

    /// How high the highest of the level names `lines` stands, px, a line where none is drawn.
    fn highest(&self, lines: &[Vec<NameLine>]) -> f64 {
        lines
            .iter()
            .map(|lines| self.text.height_of(self.chart, lines))
            .fold(self.text.line(), f64::max)
    }

    /// The names of an axis stating that they stand level: the fewest left out that let every word
    /// stand in the slots of the names drawn, as wide as the names at the ends leave them
    /// (`turns` slides 37 to 39, `low` slides 40 to 47).
    fn level(&self, room: &NameRoom, skip: Option<usize>) -> Names {
        if let Some(step) = skip {
            return self.level_at(room, step);
        }
        let widest = self.widest_word();
        let mut step = steps(widest, room.slot(room.taken), self.names.len());
        while step < self.names.len() {
            let after = room.slot(self.level_ends(room, step as f64));
            if widest <= step as f64 * after {
                break;
            }
            step += 1;
        }
        self.level_at(room, step)
    }

    /// Where the plot stands between level names that have `slots` slots each.
    fn level_ends(&self, room: &NameRoom, slots: f64) -> (f64, f64) {
        let width = slots * room.slot(room.taken);
        self.level_reach(room, &|name| self.broken(name, width))
    }

    /// Where the plot stands between level names of the lines `lines` gives: half of the widest
    /// line of the first and of the last, drawn or not.
    fn level_reach(&self, room: &NameRoom, lines: &dyn Fn(&str) -> Vec<NameLine>) -> (f64, f64) {
        let half =
            |name: Option<&String>| name.map_or(0.0, |name| self.block_width(&lines(name)) / 2.0);
        let (first, last) = (half(self.names.first()), half(self.names.last()));
        let reach = if room.reversed {
            (last, first)
        } else {
            (first, last)
        };
        room.ends(reach, false)
    }

    /// Level names, one of every `step`, broken between words where the slots they stand in, as
    /// the names at the ends leave them, are narrower.
    fn level_at(&self, room: &NameRoom, step: usize) -> Names {
        self.level_every(room, step, step as f64)
    }

    /// [`Self::level_at`] of names that have `slots` slots each.
    fn level_every(&self, room: &NameRoom, step: usize, slots: f64) -> Names {
        let width = slots * room.slot(self.level_ends(room, slots));
        let lines = self.every(step, |name| self.broken(name, width));
        Names {
            turn: LEVEL,
            ends: self.level_reach(room, &|name| self.broken(name, width)),
            extent: self.highest(&lines),
            lines,
            date_step: None,
            levels: Vec::new(),
        }
    }

    /// Level names that run over one another, in lines five slots wide, as many as the room across
    /// the axis holds (`cut` slides 39 to 43).
    fn overlaid(&self, room: &NameRoom, step: usize) -> Names {
        let width = OVERLAID_SLOTS * room.slot(room.taken);
        let line = self.text.line();
        let most = lines_in(
            room.across - self.text.box_gap() - self.text.over_line(),
            line,
        );
        let set = |name: &str| self.block(name, width, most);
        let lines = self.every(step, set);
        Names {
            turn: LEVEL,
            ends: self.level_reach(room, &set),
            extent: self.highest(&lines),
            lines,
            date_step: None,
            levels: Vec::new(),
        }
    }

    /// The names turned by `turn`, as the axis states it: the fewest left out that keep the lines
    /// of two names drawn a line's height apart, or their boxes clear of each other where they
    /// lean less than that takes.
    fn turned(&self, turn: f64, room: &NameRoom, skip: Option<usize>) -> Names {
        let step = skip.unwrap_or_else(|| {
            let line = self.text.line();
            let (sin, cos) = (sine(turn), cosine(turn));
            let widest = self
                .names
                .iter()
                .map(|name| self.width(name))
                .fold(0.0, f64::max);
            let apart = (line / sin).min(widest * cos + line * sin);
            steps(apart, room.slot(room.taken), self.names.len())
        });
        self.turned_by(turn, room, step)
    }

    /// The names turned by `turn`, one of every `step`: upright ones in as many lines as their
    /// slots hold, others in one, each cut where the room across the axis ends.
    fn turned_by(&self, turn: f64, room: &NameRoom, step: usize) -> Names {
        let line = self.text.line();
        let upright = is_upright(turn);
        let most = if upright {
            lines_in(step as f64 * room.slot(room.taken), line)
        } else {
            1
        };
        let limit = self.turned_limit(turn, room);
        let lines = self.every(step, |name| self.block(name, limit, most));
        let extent = lines
            .iter()
            .filter(|lines| !lines.is_empty())
            .map(|lines| {
                self.text
                    .block_extent(turn, self.block_width(lines), lines.len())
                    .1
            })
            .fold(0.0, f64::max);
        let reach = if upright {
            (0.0, 0.0)
        } else {
            let run = |name: &str| self.block_width(&self.block(name, limit, most)) * cosine(turn);
            self.reach(room, turn, &run, line * sine(turn))
        };
        let ends = room.ends(reach, true);
        Names {
            turn,
            lines,
            extent,
            ends,
            date_step: None,
            levels: Vec::new(),
        }
    }

    /// How far turned names reach beyond the middles of the first and the last slot. The end of a
    /// leaning name stands on its slot's middle and its start as far off as `run` says, towards
    /// the axis's start where it leans up; the `corner` of its line stands past the middle on the
    /// other side. An upright name reaches as far both ways.
    fn reach(
        &self,
        room: &NameRoom,
        turn: f64,
        run: &dyn Fn(&str) -> f64,
        corner: f64,
    ) -> (f64, f64) {
        let (first, last) = if room.reversed {
            (self.names.last(), self.names.first())
        } else {
            (self.names.first(), self.names.last())
        };
        let long = |name: Option<&String>| name.map_or(0.0, |name| run(name));
        if is_upright(turn) {
            (long(first), long(last))
        } else if turn < 0.0 {
            (long(first), corner)
        } else {
            (corner, long(last))
        }
    }

    /// The longest line of a name turned by `turn` that stays in the room across the axis.
    fn turned_limit(&self, turn: f64, room: &NameRoom) -> f64 {
        let deep = self.text.line() * cosine(turn);
        ((room.across - self.text.box_gap() - deep) / sine(turn)).max(0.0)
    }

    /// The lines `set` gives every `step`th name, none for the others.
    fn every(&self, step: usize, set: impl Fn(&str) -> Vec<NameLine>) -> Vec<Vec<NameLine>> {
        self.names
            .iter()
            .enumerate()
            .map(|(at, name)| {
                if at.is_multiple_of(step.max(1)) && !name.is_empty() {
                    set(name)
                } else {
                    Vec::new()
                }
            })
            .collect()
    }

    fn block_width(&self, lines: &[NameLine]) -> f64 {
        lines
            .iter()
            .map(|line| self.width(line.own()))
            .fold(0.0, f64::max)
    }

    /// The width of the words of `name` before the first one wider than `slot`.
    fn before_wide(&self, name: &str, slot: f64) -> f64 {
        let head: Vec<&str> = words(name)
            .take_while(|word| self.width(word) <= slot)
            .collect();
        self.width(&head.join(" "))
    }

    fn widest_word(&self) -> f64 {
        self.names
            .iter()
            .flat_map(|name| words(name))
            .map(|word| self.width(word))
            .fold(0.0, f64::max)
    }
}

fn sine(turn: f64) -> f64 {
    libm::sin(turn.to_radians()).abs()
}

fn cosine(turn: f64) -> f64 {
    libm::cos(turn.to_radians()).abs()
}

/// Whether `turn` stands text on its end.
pub(crate) fn is_upright(turn: f64) -> bool {
    cosine(turn) < 1e-6
}
