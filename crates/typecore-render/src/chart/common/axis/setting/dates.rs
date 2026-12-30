//! How far apart the labels of a date axis stand that states no step, and how they are set.

use typecore_model::chart::TimeUnit;

use super::{LEANING, LEVEL, NameRoom, Names, Setter, UPRIGHT, cosine, shown, sine};
use crate::chart::common::axis::names::AxisText;
use crate::chart::context::Chart;
use crate::chart::dates::{DateAxis, DateStep};

/// How much farther apart than they are wide the labels of a date axis stand that chooses its own
/// step: `date-steps` keeps every day's label level from 1.215 times the width of the first one
/// (10 days at 14 pt) and not at 1.206 (200 days, every 14th), leaning from 1.22 times what two
/// leaning lines take and not at 1.18, upright from 1.22 times a line and not at 1.19. Of a label of
/// several words the widest counts, and it breaks between them where its slots are narrower
/// (`testing/powerpoint-probes/chart-drawing`, `dates`).
const DATES_APART: f64 = 1.21;

/// The same for leaning labels a number of weeks apart: 170 days lean at 1.46 times it, 180 stand
/// upright at 1.38.
const WEEKS_LEANING_APART: f64 = 1.42;

/// The major step a date axis takes and how far its labels turn.
pub(crate) struct TakenStep {
    pub step: DateStep,
    /// How many slots it spans.
    span: f64,
    turn: f64,
}

impl Names {
    /// The major step the date axis `dates` takes along `room`, and how far its labels turn.
    ///
    /// An axis stating no step takes the least of its kind that keeps the labels apart: turned as
    /// the axis states, or upright where it states no turn; the labels then lean or stand level
    /// where the step leaves room for that. The first label stands for all (`date-steps` slides 130
    /// to 138: days of one and two digits stayed level where the ones of two digits touched).
    /// Labels beside an axis up the plot (`beside`) stay level, as far apart as the lines the first one breaks
    /// into in the slots of a step.
    pub(crate) fn date_step(
        chart: &Chart<'_, '_>,
        text: &AxisText,
        dates: &DateAxis,
        room: &NameRoom,
        beside: bool,
    ) -> TakenStep {
        let slot = room.share();
        let line = text.line();
        let first = shown(&[dates.first_label(&chart.env.numbers, chart.empty)]);
        let setter = Setter {
            chart,
            text,
            names: &first,
        };
        let (width, widest) = (setter.width(&first[0]), setter.widest_word());
        let lines = |taken: f64| {
            if widest > taken {
                1
            } else {
                setter.broken(&first[0], taken).len()
            }
        };
        // How far apart labels stand a step of `taken` px apart.
        let apart = |turn: f64, taken: f64| {
            if beside {
                lines(taken) as f64 * line
            } else if turn.abs() < f64::EPSILON {
                widest
            } else {
                (line / sine(turn)).min(width * cosine(turn) + line * sine(turn))
            }
        };
        let least = text.turn.unwrap_or(UPRIGHT);
        let steps = dates.steps();
        let mut fitting = steps.iter().copied().filter(|(_, span)| {
            let taken = span * slot;
            taken >= DATES_APART * apart(least, taken)
        });
        let last = steps.last().copied();
        let (step, span) = fitting
            .next()
            .or(last)
            .unwrap_or(((TimeUnit::Days, 1.0), 1.0));
        let taken = span * slot;
        let turn = text.turn.unwrap_or_else(|| {
            let weeks = matches!(step, (TimeUnit::Days, days) if days >= 7.0);
            let leaning = if weeks {
                WEEKS_LEANING_APART
            } else {
                DATES_APART
            };
            if beside || taken >= DATES_APART * apart(LEVEL, taken) {
                LEVEL
            } else if taken >= leaning * apart(LEANING, taken) {
                LEANING
            } else {
                UPRIGHT
            }
        });
        TakenStep { step, span, turn }
    }

    /// The labels of a date axis along the foot or the top of a plot, `names` one a slot and empty
    /// where the axis draws none: turned as the step `taken` turns them, each on a line of its own, or level,
    /// broken between words where the slots of a step are narrower.
    pub(crate) fn dated(
        chart: &Chart<'_, '_>,
        text: &AxisText,
        names: &[String],
        room: &NameRoom,
        taken: &TakenStep,
    ) -> Self {
        let names = shown(names);
        let setter = Setter {
            chart,
            text,
            names: &names,
        };
        if taken.turn.abs() > f64::EPSILON {
            return setter.turned_by(taken.turn, room, 1);
        }
        let room = NameRoom {
            named: taken.span,
            ..*room
        };
        setter.level_every(&room, 1, taken.span)
    }
}
