//! How far apart the labels of a date axis stand that states no step, and how they are set.

use typecore_model::chart::TimeUnit;

use super::{LEANING, LEVEL, NameLine, NameRoom, Names, Setter, UPRIGHT, cosine, shown, sine};
use crate::chart::common::axis::names::AxisText;
use crate::chart::context::Chart;
use crate::chart::dates::{DateStep, DateSteps};

/// How much farther apart than they are wide the labels of a date axis stand that chooses its own
/// step: `date-steps` keeps every day's label level from 1.215 times the width of the first one
/// (10 days at 14 pt) and not at 1.206 (200 days, every 14th), leaning from 1.22 times what two
/// leaning lines take and not at 1.18, upright from 1.22 times a line and not at 1.19.
const DATES_APART: f64 = 1.21;

/// The same for leaning labels a number of weeks apart: 170 days lean at 1.46 times it, 180 stand
/// upright at 1.38.
const WEEKS_LEANING_APART: f64 = 1.42;

impl Names {
    /// The major step a date axis takes along `room` and how far its labels turn.
    ///
    /// An axis stating no step takes the least of its kind that keeps the labels apart: turned as
    /// the axis states, or upright where it states no turn; the labels then lean or stand level
    /// where the step leaves room for that. The first label stands for all (`date-steps` slides 130
    /// to 138: days of one and two digits stayed level where the ones of two digits touched).
    /// Labels beside an axis up the plot (`beside`) stay level.
    pub(crate) fn date_step(
        chart: &Chart<'_, '_>,
        text: &AxisText,
        dates: &DateSteps,
        room: &NameRoom,
        beside: bool,
    ) -> (Option<DateStep>, f64) {
        let slot = room.along_whole() / dates.slots.max(1) as f64;
        let line = text.line();
        let width = chart.measure(&text.look, &dates.first);
        let level = if beside { line } else { width };
        let apart = |turn: f64| {
            if turn.abs() < f64::EPSILON {
                level
            } else {
                (line / sine(turn)).min(width * cosine(turn) + line * sine(turn))
            }
        };
        let least = if beside {
            LEVEL
        } else {
            text.turn.unwrap_or(UPRIGHT)
        };
        let taken = dates
            .steps
            .iter()
            .find(|(_, span)| span * slot >= DATES_APART * apart(least))
            .or(dates.steps.last());
        let Some(&(step, span)) = taken else {
            return (None, LEVEL);
        };
        let turn = text.turn.unwrap_or_else(|| {
            let weeks = matches!(step, (TimeUnit::Days, days) if days >= 7.0);
            let leaning = if weeks {
                WEEKS_LEANING_APART
            } else {
                DATES_APART
            };
            if beside || span * slot >= DATES_APART * level {
                LEVEL
            } else if span * slot >= leaning * apart(LEANING) {
                LEANING
            } else {
                UPRIGHT
            }
        });
        (Some(step), turn)
    }

    /// The labels of a date axis along the foot or the top of a plot, `names` one a slot and empty
    /// where the axis draws none, each on a line of its own turned by `turn`.
    pub(crate) fn dated(
        chart: &Chart<'_, '_>,
        text: &AxisText,
        names: &[String],
        room: &NameRoom,
        turn: f64,
    ) -> Self {
        let names = shown(names);
        let setter = Setter {
            chart,
            text,
            names: &names,
        };
        if turn.abs() > f64::EPSILON {
            return setter.turned_by(turn, room, 1);
        }
        let whole = |name: &str| vec![NameLine::from(name.to_owned())];
        Self {
            turn: LEVEL,
            lines: setter.every(1, whole),
            extent: text.line(),
            ends: setter.level_reach(room, &whole),
            date_step: None,
        }
    }
}
