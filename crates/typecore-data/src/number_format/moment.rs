//! Dates and times: a serial number written by the letters of a code.

use super::FormatError;
use super::brackets::{Bracket, Unit};
use super::calendar::{Calendar, Date, DateSystem, Day, Era, is_hebrew_leap};
use super::general::General;
use super::locale::{Locale, Region};
use super::names::Names;
use super::numerals::Numerals;
use super::tokens::{Halves, Letter, Place, Token};

const DAY_SECONDS: f64 = 86_400.0;

/// The most decimals a second is written with.
const MOST_DECIMALS: usize = 3;

/// A part of a moment, a run of letters by how many they are.
#[derive(Debug, Clone, PartialEq)]
enum Part {
    Text(String),
    Letters(Letter, usize),
    Minute(usize),
    Halves(Halves),
    /// Every hour, minute or second the value holds, with so many digits at least.
    Elapsed(Unit, usize),
    /// So many decimals of a second.
    Decimals(usize),
    General,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Moment {
    parts: Vec<Part>,
    /// The most decimals of a second it writes.
    decimals: usize,
    /// Whether it tells the halves of a day apart.
    halved: bool,
    /// Whether a part names a day or a time of day: `General` then writes the seconds that are left.
    parted: bool,
    calendar: Calendar,
    /// The names of its months, its days and the halves of a day; the code's own words where it names no language.
    names: Option<Names>,
    beside_day: bool,
    /// The names of `aaa`.
    weekdays: Names,
    /// Whether the eras of Japan count its years.
    eras: bool,
    /// How many years later the Buddhist era counts than its calendar.
    buddhist: i64,
}

/// A value taken apart.
struct Clock {
    day: Day,
    date: Date,
    hour: i64,
    minute: i64,
    /// The seconds left.
    seconds: f64,
}

impl Moment {
    pub(super) fn of(
        tokens: Vec<Token>,
        locale: &Locale,
        region: Region,
        slash: &str,
    ) -> Result<Self, FormatError> {
        let mut parts: Vec<Part> = Vec::new();
        let mut calendar = locale.calendar;
        let mut hijri = false;
        let mut tokens = tokens.into_iter().peekable();
        while let Some(token) = tokens.next() {
            let part = match token {
                Token::Text(text) => Part::Text(text),
                Token::Digit(digit) => Part::Text(digit.to_string()),
                Token::Comma => Part::Text(",".to_owned()),
                Token::Colon => Part::Text(":".to_owned()),
                Token::Slash => Part::Text(slash.to_owned()),
                Token::Point => {
                    let mut decimals = 0;
                    while tokens
                        .next_if(|token| *token == Token::Place(Place::Zero))
                        .is_some()
                    {
                        decimals += 1;
                    }
                    let behind = parts.iter().any(|part| !matches!(part, Part::Text(_)));
                    if decimals > MOST_DECIMALS || decimals > 0 && !behind {
                        return Err(FormatError(
                            "a second has one to three decimals, behind the parts of a time"
                                .to_owned(),
                        ));
                    }
                    parts.push(Part::Text(".".to_owned()));
                    if decimals == 0 {
                        continue;
                    }
                    Part::Decimals(decimals)
                }
                Token::Letters(letter, run) => Part::Letters(letter, run),
                Token::Halves(halves) => Part::Halves(halves),
                Token::General => Part::General,
                Token::Bracket(Bracket::Elapsed(unit, run)) => Part::Elapsed(unit, run),
                Token::Hijri(stated) => {
                    hijri = stated;
                    calendar = if stated {
                        Calendar::Hijri
                    } else {
                        Calendar::Gregorian
                    };
                    continue;
                }
                Token::Place(_)
                | Token::Percent
                | Token::Exponent { .. }
                | Token::Words
                | Token::Bracket(_) => {
                    return Err(FormatError(
                        "places for digits do not stand beside the parts of a date".to_owned(),
                    ));
                }
            };
            parts.push(part);
        }
        name_minutes(&mut parts);
        count_elapsed(&mut parts)?;
        let japanese = locale.lcid & 0x3FF == 0x11 && !locale.states_calendar;
        let stated = locale.names.is_some();
        Ok(Self {
            decimals: parts
                .iter()
                .map(|part| match part {
                    Part::Decimals(decimals) => *decimals,
                    _ => 0,
                })
                .max()
                .unwrap_or(0),
            halved: parts.iter().any(|part| matches!(part, Part::Halves(_))),
            parted: parts
                .iter()
                .any(|part| !matches!(part, Part::Text(_) | Part::Elapsed(..) | Part::General)),
            parts,
            calendar,
            names: locale.names,
            beside_day: locale.beside_day,
            weekdays: locale.names.unwrap_or_else(|| region.weekdays()),
            eras: japanese || calendar == Calendar::Japanese,
            buddhist: if stated && !hijri { 0 } else { 543 },
        })
    }

    /// Whether it writes a day, a month, a year or an era.
    pub(super) fn has_day(&self) -> bool {
        self.parts.iter().any(|part| {
            matches!(part, Part::Letters(letter, _) if !matches!(letter, Letter::Hour | Letter::Second))
        })
    }

    /// The moment `value` counts in days, or none where it counts none: below zero, behind the last day of the year
    /// 9999.
    pub(super) fn write(
        &self,
        value: f64,
        system: DateSystem,
        numerals: Numerals,
    ) -> Option<String> {
        if value < 0.0 {
            return None;
        }
        let mut out = String::new();
        // Half of the last place it writes: a time is rounded once and then taken apart.
        let half = 0.5 / power_of_ten(self.decimals) / DAY_SECONDS;
        let mut clock = None;
        for part in &self.parts {
            match part {
                Part::Text(text) => out.push_str(text),
                Part::Elapsed(unit, width) => {
                    // Behind another part the days are gone: PowerPoint counts the seconds left as if they were days.
                    let days = match &clock {
                        None => value,
                        Some(Clock { seconds, .. }) => *seconds,
                    };
                    let count = ((days + half) * unit.in_a_day()).floor();
                    if count < 1e15 {
                        numerals.count(count as i64, *width, &mut out);
                    } else {
                        numerals.digits(&format!("{count}"), &mut out);
                    }
                }
                Part::General if !self.parted => {
                    numerals.digits(&General::LABEL.write(value, false), &mut out);
                }
                part => {
                    if clock.is_none() {
                        clock = self.clock(value + half, system);
                    }
                    self.write_part(part, clock.as_ref()?, numerals, &mut out);
                }
            }
        }
        Some(out)
    }

    /// `value` taken apart; none where it is no moment of the calendar.
    fn clock(&self, value: f64, system: DateSystem) -> Option<Clock> {
        let day = Day::of(value, system)?;
        let date = self.calendar.date(day)?;
        let mut rest = (value - value.floor()) * DAY_SECONDS;
        let hour = (rest / 3600.0).floor();
        rest -= hour * 3600.0;
        let minute = (rest / 60.0).floor();
        rest -= minute * 60.0;
        Some(Clock {
            day,
            date,
            hour: hour as i64,
            minute: minute as i64,
            seconds: rest,
        })
    }

    fn write_part(&self, part: &Part, clock: &Clock, numerals: Numerals, out: &mut String) {
        let mut count = |number: i64, width: usize| numerals.count(number, width, out);
        match part {
            Part::Letters(Letter::Hour, run) => {
                let hour = if self.halved {
                    (clock.hour + 11) % 12 + 1
                } else {
                    clock.hour
                };
                count(hour, (*run).min(2));
            }
            Part::Minute(run) => count(clock.minute, *run),
            Part::Letters(Letter::Second, run) => {
                count(clock.seconds.floor() as i64, (*run).min(2));
            }
            Part::Decimals(decimals) => {
                let part = clock.seconds - clock.seconds.floor();
                let part = (part * power_of_ten(*decimals)).floor();
                numerals.digits(&format!("{part:0decimals$}"), out);
            }
            Part::General => numerals.digits(&General::LABEL.write(clock.seconds, false), out),
            Part::Halves(halves) => {
                let after_noon = clock.hour >= 12;
                out.push_str(match (self.names, after_noon) {
                    (Some(names), _) => names.half(after_noon),
                    (None, false) => &halves.before_noon,
                    (None, true) => &halves.after_noon,
                });
            }
            Part::Letters(letter, run) => self.write_date(*letter, *run, clock, numerals, out),
            Part::Text(_) | Part::Elapsed(..) => {}
        }
    }

    fn write_date(
        &self,
        letter: Letter,
        run: usize,
        clock: &Clock,
        numerals: Numerals,
        out: &mut String,
    ) {
        let date = clock.date;
        let names = self.names.unwrap_or(Names::ENGLISH);
        let year = |year: i64, out: &mut String| {
            if self.calendar == Calendar::Japanese {
                numerals.count(year, 2, out);
            } else if run <= 2 && self.calendar != Calendar::Taiwan {
                numerals.count(year.rem_euclid(100), 2, out);
            } else {
                numerals.digits(&format!("{year:04}"), out);
            }
        };
        match letter {
            Letter::Year => year(date.year, out),
            Letter::Buddhist => {
                let counted = date.year + self.buddhist;
                // The last two of the first four digits.
                let long = run <= 2 && counted > 9999;
                year(if long { counted / 10 } else { counted }, out);
            }
            Letter::EraYear => match Era::of(clock.day).filter(|_| self.eras) {
                Some((_, year)) => numerals.count(year, run.min(2), out),
                None => numerals.digits(&format!("{}", clock.day.civil().year), out),
            },
            Letter::Era => {
                if let Some((era, _)) = Era::of(clock.day).filter(|_| self.eras) {
                    out.push_str(match run {
                        1 => era.letter,
                        2 => &era.name[..era.name.chars().next().map_or(0, char::len_utf8)],
                        _ => era.name,
                    });
                }
            }
            Letter::Month if run <= 2 => numerals.count(date.month as i64, run, out),
            Letter::Month => {
                let name = self.month(names, date, run == 3);
                match name.chars().next().filter(|_| run == 5) {
                    Some(first) => out.push(first),
                    None => out.push_str(name),
                }
            }
            Letter::Day if run <= 2 => numerals.count(date.day.into(), run, out),
            Letter::Day => out.push_str(names.weekday(clock.day.weekday(), run == 3)),
            Letter::Weekday => {
                out.push_str(self.weekdays.weekday(clock.day.weekday(), run == 3));
            }
            Letter::Hour | Letter::Second => {}
        }
    }

    /// The name of a month: of the calendar where it has months of its own.
    fn month(&self, names: Names, date: Date, short: bool) -> &'static str {
        let month = date.month - 1;
        match self.calendar {
            Calendar::Hijri | Calendar::UmmAlQura => HIJRI_MONTHS[month.min(11)],
            Calendar::Hebrew => {
                // Without the leap month the sixth is the second Adar, which is called Adar alone.
                let skipped = usize::from(!is_hebrew_leap(date.year) && month >= 5);
                match month + skipped {
                    6 if skipped == 1 => HEBREW_ADAR,
                    month => HEBREW_MONTHS[month.min(12)],
                }
            }
            _ if self.beside_day && !short => names.month_beside_day(month),
            _ => names.month(month, short),
        }
    }
}

/// Ten for each of the decimals of a second.
fn power_of_ten(decimals: usize) -> f64 {
    f64::from(10_u32.pow(decimals as u32))
}

/// The months of the Islamic calendars.
const HIJRI_MONTHS: [&str; 12] = [
    "محرم",
    "صفر",
    "ربيع الأول",
    "ربيع الثاني",
    "جمادى الأولى",
    "جمادى الثانية",
    "رجب",
    "شعبان",
    "رمضان",
    "شوال",
    "ذو القعدة",
    "ذو الحجة",
];

/// The months of a Hebrew leap year.
const HEBREW_MONTHS: [&str; 13] = [
    "תשרי",
    "חשון",
    "כסלו",
    "טבת",
    "שבט",
    "אדר א",
    "אדר ב",
    "ניסן",
    "אייר",
    "סיון",
    "תמוז",
    "אב",
    "אלול",
];
const HEBREW_ADAR: &str = "אדר";

impl Unit {
    fn in_a_day(self) -> f64 {
        match self {
            Self::Hours => 24.0,
            Self::Minutes => 1440.0,
            Self::Seconds => DAY_SECONDS,
        }
    }
}

/// Takes `m` and `mm` for minutes where they follow an hour or a second, or stand before a second (ECMA-376 Part 1,
/// 18.8.31).
fn name_minutes(parts: &mut [Part]) {
    let lettered: Vec<usize> = (0..parts.len())
        .filter(|at| {
            matches!(
                parts[*at],
                Part::Letters(..) | Part::Elapsed(..) | Part::Halves(_)
            )
        })
        .collect();
    for (place, at) in lettered.iter().enumerate() {
        let Part::Letters(Letter::Month, run @ 1..=2) = parts[*at] else {
            continue;
        };
        let before = place.checked_sub(1).map(|place| &parts[lettered[place]]);
        let after = lettered.get(place + 1).map(|at| &parts[*at]);
        let follows = matches!(
            before,
            Some(
                Part::Letters(Letter::Hour | Letter::Second, _)
                    | Part::Elapsed(Unit::Hours | Unit::Seconds, _)
            )
        );
        if follows || matches!(after, Some(Part::Letters(Letter::Second, _))) {
            parts[*at] = Part::Minute(run);
        }
    }
}

/// Gives the brackets of `[h]`, `[m]` or `[s]` to the largest unit of the time, as PowerPoint 16.114 counts it: `[m] h`
/// writes the minutes of the hour and every hour.
fn count_elapsed(parts: &mut [Part]) -> Result<(), FormatError> {
    let brackets = parts
        .iter()
        .filter(|part| matches!(part, Part::Elapsed(..)));
    let brackets = brackets.count();
    if brackets == 0 {
        return Ok(());
    }
    let halved = parts.iter().any(|part| matches!(part, Part::Halves(_)));
    let hour = |part: &Part| matches!(part, Part::Letters(Letter::Hour, _));
    let mut before = parts
        .iter()
        .take_while(|part| !matches!(part, Part::Elapsed(..)));
    if brackets > 1 || halved || before.any(hour) {
        return Err(FormatError(
            "a time counts every hour, minute or second once, and before its hours".to_owned(),
        ));
    }
    let unit_of = |part: &Part| match part {
        Part::Elapsed(unit, run) => Some((*unit, *run)),
        Part::Letters(Letter::Hour, run) => Some((Unit::Hours, *run)),
        Part::Minute(run) => Some((Unit::Minutes, *run)),
        Part::Letters(Letter::Second, run) => Some((Unit::Seconds, *run)),
        _ => None,
    };
    let units = parts.iter().filter_map(unit_of).map(|(unit, _)| unit);
    let largest = units.max_by(|a, b| b.in_a_day().total_cmp(&a.in_a_day()));
    for part in parts {
        let Some((unit, run)) = unit_of(part) else {
            continue;
        };
        *part = if Some(unit) == largest {
            Part::Elapsed(unit, run)
        } else {
            match unit {
                Unit::Hours => Part::Letters(Letter::Hour, run),
                Unit::Minutes => Part::Minute(run.min(2)),
                Unit::Seconds => Part::Letters(Letter::Second, run),
            }
        };
    }
    Ok(())
}
