//! The date axis: where the points of a chart stand whose categories are days, and what the axis writes.
//!
//! Read from `SlideGlance/slideglance:testing/corpus/decks/probes/chart-series.pptx` slides 19 to
//! 22. A date axis lays out one slot per base time unit from the earliest
//! date to the latest, empty slots included, and stands each point in the
//! slot of its date: under `months` every date in a month shares its
//! month's slot, under `years` its year's. The labels name
//! every `majorUnit`-th slot, centred on the
//! slot, and the major tick marks stand at the same step; an axis stating
//! no major unit takes the least step of its kind that leaves its labels
//! room ([`DateAxis::steps`]).
//!
//! The points are drawn and joined in the order of their days, those of one day in the order they are
//! written, and one whose cell holds no day is left out. A slot is named by its first day, at midnight.
//! PowerPoint 16.114 for Mac drew columns, lines and areas over days out of their order, twice, with hours
//! and without a cell so (`testing/powerpoint-probes/chart-drawing`, `dates`). Which axes are date axes is
//! settled by the cells of the categories ([`cells`]).
//!
//! The major tick marks and gridlines stand on the slot boundaries the major
//! steps reach, and the minor ones on the boundaries `c:minorUnit` steps of
//! `c:minorTimeUnit` reach from the first slot, except where a major one
//! stands; an axis stating no minor unit has its minor marks halfway
//! between two major ones. PowerPoint 16.114 for Mac drew a day axis with
//! major 7 days and minor 1, 2 or 7 days, a month major over 7-day minors
//! and a year major over 3-month minors so (`testing/powerpoint-probes/chart-3d`,
//! `dates`).
//!
//! A chart over a date axis is drawn as one whose points stand in that order ([`DatedChart::chart`]), each in the
//! slot [`Chart::category_of`] gives.

use typecore_model::chart::{
    AxisGroup, AxisKind, ChartAxis, ChartData, PointName, PointOrder, TimeUnit,
};

pub(crate) use self::along::{category_of, held_slots};
use self::calendar::{DateSystem, advance, unit_index, unit_start};
use self::format::{Moment, format_moment};
use super::cartesian::EmptySlots;
use super::common::values::{stated_code, value_text};
use super::scale::axis_is_deleted;

mod along;
mod calendar;
pub(super) mod cells;
mod format;

/// A chart over a date axis, laid out along it.
pub(crate) struct DatedChart<'a> {
    /// The chart with the points of the series over a date axis in the order of their days, those without a day left
    /// out.
    pub(crate) chart: ChartData<'a>,
    /// The date axes the series of the first and of the second pair of axes stand along.
    dates: [Option<DateAxis>; 2],
}

/// The slots of a date axis and the points that stand in them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DateAxis {
    /// The points that have a day, in the order of their days.
    order: PointOrder,
    /// The slot each of them stands in, from that of the first day.
    slots: Vec<usize>,
    /// The unit a slot holds.
    base: TimeUnit,
    /// The number of the unit the first day falls in.
    origin: i64,
    /// How many slots there are from that of the first day to that of the last.
    count: usize,
    /// The major and the minor step the axis states.
    major: Option<DateStep>,
    minor: Option<DateStep>,
    /// The code the axis writes its days by.
    code: String,
    system: DateSystem,
    language: Option<String>,
}

/// The slot boundaries of a date axis's tick marks and gridlines: boundary `b`
/// is where slot `b` starts, the last one where the last slot ends.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DateTicks {
    pub(crate) major: Vec<usize>,
    /// `None` where the axis states no minor unit: its minor marks then stand
    /// halfway between two major ones.
    pub(crate) minor: Option<Vec<usize>>,
}

/// The largest number of slots a date axis is laid out in. Beyond it the
/// axis is drawn as an ordinary category axis, one slot per point.
const MAX_SLOTS: i64 = 100_000;

/// The longest number format code a day is written by, the longest a spreadsheet accepts. A date axis writes
/// every label by its code: the text of a longer one would be copied into every one of up to [`MAX_SLOTS`]
/// labels.
const MAX_FORMAT_CHARS: usize = 255;

/// The longest major step a date axis is walked with, in any unit: more
/// days than [`MAX_SLOTS`] years hold.
const MAX_STEP: f64 = (MAX_SLOTS * 366) as f64;

pub(crate) const DATES_PAST_PAGE: &str =
    "a date axis past the most points of a page, drawn as a category axis";

/// A major step of a date axis: so many of a unit.
pub(crate) type DateStep = (TimeUnit, f64);

/// Where `pair` stands in an array of one entry for each pair of axes.
pub(crate) const fn pair_index(pair: AxisGroup) -> usize {
    match pair {
        AxisGroup::Primary => 0,
        AxisGroup::Secondary => 1,
    }
}

impl<'a> DatedChart<'a> {
    /// `chart` along its category axes, the series of the second pair along that of the first where their own is not
    /// drawn; `None` where neither is a date axis ([`DateAxis::of`]).
    pub(crate) fn of(chart: &ChartData<'a>) -> Option<Self> {
        let along = |axis: Option<&ChartAxis<'_>>| DateAxis::of(chart, axis?);
        let first = along(chart.category_axis.as_ref());
        let second = chart.secondary_category_axis.as_ref();
        let second = if axis_is_deleted(second) || second.is_none() {
            first.clone()
        } else {
            along(second)
        };
        if first.is_none() && second.is_none() {
            return None;
        }
        let dates = [first, second];
        let mut chart = chart.clone();
        for series in &mut chart.series {
            let dates = &dates[pair_index(series.axis_group.unwrap_or_default())];
            // The points of a scatter among the charts of a combination have numbers of their own.
            if let (Some(dates), None) = (dates, &series.x_values) {
                dates.order.put(series);
            }
        }
        Some(Self { chart, dates })
    }

    /// The date axes the series of the first and of the second pair of axes stand along.
    pub(crate) fn dates(&self) -> [Option<&DateAxis>; 2] {
        self.dates.each_ref().map(Option::as_ref)
    }
}

impl DateAxis {
    /// The slots of `axis`, a category axis of `chart`; `None` where it is no date axis, no category has a day,
    /// or the days lie too far apart ([`MAX_SLOTS`]).
    pub(crate) fn of(chart: &ChartData<'_>, axis: &ChartAxis<'_>) -> Option<Self> {
        let cells = chart.category_numbers.as_ref()?;
        if axis.kind != AxisKind::Date {
            return None;
        }
        let system = DateSystem::of(chart);
        let day = |name: &PointName| match name {
            PointName::Number { value, .. } => system.day_number(*value),
            PointName::Text(_) => None,
        };
        let numbered = cells.names.iter().enumerate();
        let mut points: Vec<(i64, usize)> = numbered
            .filter_map(|(point, name)| Some((day(name)?, point)))
            .collect();
        points.sort_by_key(|(day, _)| *day);
        let (first, last) = (points.first()?.0, points.last()?.0);
        let base = axis
            .base_time_unit
            .unwrap_or_else(|| automatic_base(points.iter().map(|(day, _)| *day)));
        let origin = unit_index(base, first);
        let slot = |day| usize::try_from(unit_index(base, day) - origin).ok();
        let count = 1 + slot(last).filter(|last| (*last as i64) < MAX_SLOTS)?;
        let step = |unit: Option<TimeUnit>, step: Option<f64>| {
            let step = step.filter(|step| step.is_finite() && *step >= 1.0)?;
            Some((unit.unwrap_or(base), step.min(MAX_STEP)))
        };
        Some(Self {
            slots: points.iter().filter_map(|(day, _)| slot(*day)).collect(),
            order: PointOrder::of(points.into_iter().map(|(_, point)| point).collect()),
            base,
            origin,
            count,
            major: step(axis.major_time_unit, axis.major_unit),
            minor: step(axis.minor_time_unit, axis.minor_unit),
            code: stated_code(axis)
                .or(cells.format.as_deref())
                .filter(|code| !is_overlong(code))
                .unwrap_or(LONG_CODE_INSTEAD)
                .to_owned(),
            system,
            language: chart.language.clone(),
        })
    }

    /// How many slots it has from that of the first day to that of the last.
    pub(crate) const fn count(&self) -> usize {
        self.count
    }

    /// How many points stand in its slots.
    pub(crate) const fn points(&self) -> usize {
        self.slots.len()
    }

    /// Whether its slots are those of `other`.
    pub(crate) fn has_slots_of(&self, other: &Self) -> bool {
        (self.base, self.origin, self.count) == (other.base, other.origin, other.count)
    }

    /// The slot of the point `point` in the order of the days.
    fn slot(&self, point: usize) -> usize {
        self.slots.get(point).copied().unwrap_or(point)
    }

    /// The number along it of the day `serial` falls in, that of the first day being 1.
    fn number_of(&self, serial: f64) -> Option<f64> {
        let day = self.system.day_number(serial)?;
        Some((unit_index(self.base, day) - self.origin + 1) as f64)
    }

    /// The days from the start of its first slot to the place `number` along it, counted from 1 as the number is:
    /// a part of a slot is as much of that slot's own days.
    ///
    /// The slots past those an axis can hold are as long as they are on average, whatever a document states a
    /// curve runs on by.
    fn days_to(&self, number: f64) -> f64 {
        let most = MAX_SLOTS as f64;
        let held = number.clamp(-most, 2.0 * most);
        let slot = (held - 1.0).floor();
        let unit = self.origin + slot as i64;
        let start = |unit| unit_start(self.base, unit);
        let (from, to) = (start(unit), start(unit + 1));
        let days = (from - start(self.origin)) as f64 + (held - 1.0 - slot) * (to - from) as f64;
        1.0 + days + (number - held) * slots_of(self.base, TimeUnit::Days)
    }

    /// The major step it states, or the ones it chooses among, the least first, each with the slots it spans.
    pub(crate) fn steps(&self) -> Vec<(DateStep, f64)> {
        match self.major {
            Some((unit, step)) => {
                let span = step * slots_of(unit, self.base);
                vec![((unit, step), span.max(1.0))]
            }
            None => steps_of(self.base),
        }
    }

    /// The first of its labels, `empty` slots standing at its ends.
    pub(crate) fn first_label(&self, empty: EmptySlots) -> String {
        self.day_text(&self.code, unit_start(self.base, self.first_unit(empty)))
    }

    /// The number of the unit of its first slot, one of the `empty` ones where it has any there.
    fn first_unit(&self, empty: EmptySlots) -> i64 {
        self.origin - empty.before as i64
    }

    /// `day` at midnight written by `code`: as a number where that writes no date.
    fn day_text(&self, code: &str, day: i64) -> String {
        let serial = self.system.serial(day);
        format_moment(code, Moment { serial, day }, self.language.as_deref())
            .unwrap_or_else(|| value_text(serial, Some(code)))
    }

    /// The name of the point `point` in the order of the days: the first day of its slot in the format of its
    /// cell, one of the categories of `chart`.
    fn name(&self, chart: &ChartData<'_>, point: usize) -> Option<String> {
        let cells = chart.category_numbers.as_ref()?;
        let PointName::Number { format, .. } = cells.names.get(*self.order.places().get(point)?)?
        else {
            return None;
        };
        let day = unit_start(self.base, self.origin + *self.slots.get(point)? as i64);
        let code = format.as_deref().filter(|code| !is_overlong(code));
        Some(self.day_text(code.unwrap_or(&self.code), day))
    }

    /// The major step it is drawn with: the one it states, else `automatic`, else one slot.
    fn step(&self, automatic: Option<DateStep>) -> DateStep {
        self.major.or(automatic).unwrap_or((self.base, 1.0))
    }

    /// Walks its slots, the `empty` ones at its ends among them, in steps of so many of a unit, from the start of
    /// the first to the end of the last: the day and the slot boundary each step reaches.
    fn walk(&self, (unit, step): DateStep, empty: EmptySlots, every: &mut dyn FnMut(i64, usize)) {
        let first = self.first_unit(empty);
        let start = unit_start(self.base, first);
        for k in 0..=MAX_SLOTS {
            let day = advance(start, unit, (step * k as f64).round() as i64);
            let slot = unit_index(self.base, day) - first;
            let Some(slot) = usize::try_from(slot).ok().filter(|slot| {
                let ahead = k == 0 || *slot > 0;
                ahead && *slot <= self.count + empty.both()
            }) else {
                break;
            };
            every(day, slot);
        }
    }

    /// The labels of its slots, the `empty` ones at its ends among them, each step the axis takes naming the day it
    /// reaches and the slots between without one.
    pub(crate) fn labels(&self, automatic: Option<DateStep>, empty: EmptySlots) -> Vec<String> {
        let mut labels = vec![String::new(); self.count + empty.both()];
        self.walk(self.step(automatic), empty, &mut |day, slot| {
            if let Some(label) = labels.get_mut(slot) {
                *label = self.day_text(&self.code, day);
            }
        });
        labels
    }

    /// The boundaries the marks of the axis stand on, `empty` slots standing at its ends.
    ///
    /// Each slot boundary is marked once: a unit finer than the base reaches one boundary many
    /// times, and a minor mark is looked up against the major ones in a table, not a list, so
    /// the marks cost one step per boundary whatever the axis states.
    pub(crate) fn ticks(&self, automatic: Option<DateStep>, empty: EmptySlots) -> DateTicks {
        let mut taken = vec![false; self.count + empty.both() + 1];
        let mut reached = |step: DateStep| {
            let mut out = Vec::new();
            self.walk(step, empty, &mut |_, slot| {
                if let Some(taken) = taken.get_mut(slot).filter(|taken| !**taken) {
                    *taken = true;
                    out.push(slot);
                }
            });
            out
        };
        DateTicks {
            major: reached(self.step(automatic)),
            minor: self.minor.map(reached),
        }
    }
}

/// What a day is written by whose format is longer than a spreadsheet accepts.
const LONG_CODE_INSTEAD: &str = "m/d/yyyy";

/// Whether `code` is longer than a spreadsheet accepts.
fn is_overlong(code: &str) -> bool {
    code.chars().count() > MAX_FORMAT_CHARS
}

/// `value` written in the format `code` as the moment of `chart` whose serial it is; `None` where `code`
/// writes neither a date nor a time, or is longer than a spreadsheet accepts.
pub(crate) fn serial_text(chart: &ChartData<'_>, code: &str, value: f64) -> Option<String> {
    if is_overlong(code) {
        return None;
    }
    let moment = Moment {
        serial: value,
        day: DateSystem::of(chart).day_number(value)?,
    };
    format_moment(code, moment, chart.language.as_deref())
}

/// How many `base` slots a `unit` spans, on average.
fn slots_of(unit: TimeUnit, base: TimeUnit) -> f64 {
    let days = |unit| match unit {
        TimeUnit::Days => 1.0,
        TimeUnit::Months => DAYS_OF_YEAR / 12.0,
        TimeUnit::Years => DAYS_OF_YEAR,
    };
    days(unit) / days(base)
}

/// The steps an axis of `base` slots may take by itself, and how many slots each spans.
///
/// PowerPoint 16.114 for Mac labelled axes of 13 to 3000 days by 1, 2, 7 and 14 days, 1, 2, 3 and 4
/// months and a year, and axes of months by 1 and 2 months
/// (`testing/powerpoint-probes/axis-readings`, `date-names` and `date-steps`).
fn steps_of(base: TimeUnit) -> Vec<(DateStep, f64)> {
    let days = [1.0, 2.0, 7.0, 14.0].map(|n| (TimeUnit::Days, n));
    let months = [1.0, 2.0, 3.0, 4.0, 6.0].map(|n| (TimeUnit::Months, n));
    let years = [1.0, 10.0, 100.0, 1000.0, 10_000.0]
        .into_iter()
        .flat_map(|ten| [ten, 2.0 * ten, 5.0 * ten])
        .map(|n| (TimeUnit::Years, n));
    let finer: Vec<DateStep> = match base {
        TimeUnit::Days => days.into_iter().chain(months).collect(),
        TimeUnit::Months => months.to_vec(),
        TimeUnit::Years => Vec::new(),
    };
    finer
        .into_iter()
        .chain(years)
        .map(|(unit, n)| ((unit, n), n * slots_of(unit, base)))
        .collect()
}

/// The days of a year, on average.
const DAYS_OF_YEAR: f64 = 365.25;

/// The base unit a date axis stating none counts in: days when two of its `days`, in their order,
/// are under four weeks apart, months when under a year, years otherwise.
fn automatic_base(days: impl Iterator<Item = i64> + Clone) -> TimeUnit {
    let next = days.clone().skip(1);
    let gaps = days.zip(next).map(|(day, next)| next - day);
    match gaps.filter(|gap| *gap > 0).min() {
        Some(gap) if gap < 28 => TimeUnit::Days,
        Some(gap) if gap < 365 => TimeUnit::Months,
        Some(_) => TimeUnit::Years,
        None => TimeUnit::Days,
    }
}

#[cfg(test)]
mod tests;
