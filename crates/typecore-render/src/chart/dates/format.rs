//! Days and times of day written through a spreadsheet's formats.
//!
//! A section of a format code writes a day by its runs of `y`, `m` and `d` and the day of the week by `aaa`
//! and `aaaa`, a time by `h`, `m` beside an hour or a second, `s` and `AM/PM`, and by a count of hours,
//! minutes or seconds in brackets. Quoted text and escaped characters are written as they stand, and other
//! brackets (a language, a colour, a condition) as nothing.

use std::fmt::Write as _;

use super::calendar::civil_from_days;

/// The milliseconds of a day.
const DAY_MS: i64 = 86_400_000;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The names of the days of the week from the one 1970-01-01 fell on.
const WEEKDAYS: [&str; 7] = [
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
];

/// What `aaaa` writes in the languages that have the format for their own names: the short names of the
/// days, from the one 1970-01-01 fell on, and what the long ones add before and after them. `aaa` adds the
/// second pair.
struct OwnWeekdays {
    language: &'static str,
    short: [&'static str; 7],
    long: (&'static str, &'static str),
    brief: (&'static str, &'static str),
}

const OWN_WEEKDAYS: [OwnWeekdays; 3] = [
    OwnWeekdays {
        language: "ko",
        short: [
            "\u{BAA9}", "\u{AE08}", "\u{D1A0}", "\u{C77C}", "\u{C6D4}", "\u{D654}", "\u{C218}",
        ],
        long: ("", "\u{C694}\u{C77C}"),
        brief: ("", ""),
    },
    OwnWeekdays {
        language: "ja",
        short: [
            "\u{6728}", "\u{91D1}", "\u{571F}", "\u{65E5}", "\u{6708}", "\u{706B}", "\u{6C34}",
        ],
        long: ("", "\u{66DC}\u{65E5}"),
        brief: ("", ""),
    },
    OwnWeekdays {
        language: "zh",
        short: [
            "\u{56DB}", "\u{4E94}", "\u{516D}", "\u{65E5}", "\u{4E00}", "\u{4E8C}", "\u{4E09}",
        ],
        long: ("\u{661F}\u{671F}", ""),
        brief: ("\u{5468}", ""),
    },
];

/// A moment a number of a chart states.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::chart) struct Moment {
    /// The number: days, a share of a day after the point.
    pub serial: f64,
    /// The day it falls on, in days since 1970-01-01.
    pub day: i64,
}

/// One part of a section of a format code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// A character written as it stands.
    Text(char),
    Year(usize),
    /// A run of `m` that stands for a month, and one that stands for minutes.
    Month(usize),
    Minute(usize),
    /// `d`, `dd`, `ddd`, `dddd`.
    Day(usize),
    /// `aaa`, `aaaa`.
    Weekday(usize),
    Hour(usize),
    Second(usize),
    /// So many decimals of a second.
    Decimals(usize),
    /// `AM/PM` and `A/P`.
    Half(bool),
    /// All the units of so many milliseconds the number holds, in so many digits.
    Count(i64, usize),
}

impl Part {
    /// Whether the part writes a day.
    const fn is_date(self) -> bool {
        matches!(
            self,
            Self::Year(_) | Self::Month(_) | Self::Day(_) | Self::Weekday(_)
        )
    }

    /// Whether it writes a time of day.
    const fn is_time(self) -> bool {
        matches!(
            self,
            Self::Hour(_) | Self::Minute(_) | Self::Second(_) | Self::Half(_) | Self::Count(..)
        )
    }
}

/// The sections of `code`, which a `;` outside quoted text, escapes and brackets parts.
fn sections(code: &str) -> Vec<&str> {
    let (mut found, mut start) = (Vec::new(), 0);
    let (mut quoted, mut bracketed, mut escaped) = (false, false, false);
    for (at, c) in code.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => quoted = !quoted,
            '[' if !quoted => bracketed = true,
            ']' if !quoted => bracketed = false,
            ';' if !quoted && !bracketed => {
                found.push(&code[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    found.push(&code[start..]);
    found
}

/// The parts of `section`.
fn parts(section: &str) -> Vec<Part> {
    let chars: Vec<char> = section.chars().collect();
    let mut out: Vec<Part> = Vec::new();
    let mut at = 0;
    while let Some(&c) = chars.get(at) {
        let rest = &chars[at..];
        // Only a letter of a date or a time reads its run; any other character stands for itself.
        let run = || {
            rest.iter()
                .take_while(|x| x.eq_ignore_ascii_case(&c))
                .count()
        };
        let says = |word: &str| {
            let mut own = rest.iter();
            word.chars()
                .all(|w| own.next().is_some_and(|x| x.eq_ignore_ascii_case(&w)))
        };
        let (part, taken) = match c.to_ascii_lowercase() {
            '"' => {
                let inside = rest[1..].iter().take_while(|x| **x != '"');
                out.extend(inside.clone().map(|x| Part::Text(*x)));
                (None, inside.count() + 2)
            }
            '\\' => (rest.get(1).map(|next| Part::Text(*next)), 2),
            '[' => {
                let inside: Vec<char> = rest[1..]
                    .iter()
                    .take_while(|x| **x != ']')
                    .copied()
                    .collect();
                (count(&inside), inside.len() + 2)
            }
            // A blank as wide as the character after it, and one that fills the cell.
            '_' => (Some(Part::Text(' ')), 2),
            '*' => (None, 2),
            _ if says("general") => {
                out.extend(rest[..7].iter().map(|x| Part::Text(*x)));
                (None, 7)
            }
            'a' if says("am/pm") => (Some(Part::Half(true)), 5),
            'a' if says("a/p") => (Some(Part::Half(false)), 3),
            'a' if run() >= 3 => (Some(Part::Weekday(run())), run()),
            'y' => (Some(Part::Year(run())), run()),
            'm' => (Some(Part::Month(run())), run()),
            'd' => (Some(Part::Day(run())), run()),
            'h' => (Some(Part::Hour(run())), run()),
            's' => (Some(Part::Second(run())), run()),
            '.' if matches!(out.last(), Some(Part::Second(_))) && rest.get(1) == Some(&'0') => {
                let decimals = rest[1..].iter().take_while(|x| **x == '0').count();
                (Some(Part::Decimals(decimals)), decimals + 1)
            }
            _ => (Some(Part::Text(c)), 1),
        };
        out.extend(part);
        at += taken;
    }
    minutes(&mut out);
    out
}

/// What the characters `inside` brackets write: all the hours, minutes or seconds of a number, or nothing.
fn count(inside: &[char]) -> Option<Part> {
    let first = inside.first()?.to_ascii_lowercase();
    let unit = match first {
        'h' => 3_600_000,
        'm' => 60_000,
        's' => 1_000,
        _ => return None,
    };
    let same = inside.iter().all(|x| x.eq_ignore_ascii_case(&first));
    same.then_some(Part::Count(unit, inside.len()))
}

/// Turns the runs of `m` that stand after an hour or before a second into minutes.
fn minutes(parts: &mut [Part]) {
    let written: Vec<usize> = (0..parts.len())
        .filter(|at| parts[*at].is_date() || parts[*at].is_time())
        .collect();
    for (k, &at) in written.iter().enumerate() {
        let Part::Month(run @ 1..=2) = parts[at] else {
            continue;
        };
        let before = k.checked_sub(1).map(|k| parts[written[k]]);
        let after = written.get(k + 1).map(|at| parts[*at]);
        let after_hour = matches!(before, Some(Part::Hour(_) | Part::Count(3_600_000, _)));
        if after_hour || matches!(after, Some(Part::Second(_))) {
            parts[at] = Part::Minute(run);
        }
    }
}

/// Whether the format `code` writes a day: any of its sections holds a year, a month, a day or a day of the
/// week. PowerPoint 16.114 for Mac takes the cells of such a code for days
/// (`testing/powerpoint-probes/chart-drawing`, `dates`: `d`, `mmm`, `yyyy`, `dddd`, `aaaa`, `m/d/yyyy h:mm` and
/// `General;d`, but not `h:mm`, `mm:ss`, `0 "d"` or `[Red]0`).
pub(in crate::chart) fn writes_date(code: &str) -> bool {
    sections(code)
        .into_iter()
        .any(|section| parts(section).into_iter().any(Part::is_date))
}

/// `moment` written through the first section of the format `code`, the days of the week `aaa` and `aaaa` name in
/// `language`; `None` where the section writes neither a day nor a time.
pub(in crate::chart) fn format_moment(
    code: &str,
    moment: Moment,
    language: Option<&str>,
) -> Option<String> {
    let parts = parts(sections(code).first()?);
    if !parts.iter().any(|part| part.is_date() || part.is_time()) {
        return None;
    }
    let (year, month, day) = civil_from_days(moment.day);
    let month_name = MONTHS.get(usize::try_from(month.checked_sub(1)?).ok()?)?;
    let weekday = usize::try_from(moment.day.rem_euclid(7)).ok()?;
    let whole = moment.serial.floor();
    let ms = (((moment.serial - whole) * DAY_MS as f64).round() as i64).clamp(0, DAY_MS - 1);
    let (hour, minute, second) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1_000 % 60);
    let halved = parts.iter().any(|part| matches!(part, Part::Half(_)));
    let mut out = String::new();
    for part in parts {
        // Writing into a string cannot fail.
        let _ = match part {
            Part::Text(c) => {
                out.push(c);
                Ok(())
            }
            Part::Year(..=2) => write!(out, "{:02}", year.rem_euclid(100)),
            Part::Year(_) => write!(out, "{year}"),
            Part::Month(1) => write!(out, "{month}"),
            Part::Month(2) => write!(out, "{month:02}"),
            Part::Month(3) => write!(out, "{:.3}", month_name),
            Part::Month(5) => write!(out, "{:.1}", month_name),
            Part::Month(_) => write!(out, "{month_name}"),
            Part::Day(1) => write!(out, "{day}"),
            Part::Day(2) => write!(out, "{day:02}"),
            Part::Day(3) => write!(out, "{:.3}", WEEKDAYS[weekday]),
            Part::Day(_) => write!(out, "{}", WEEKDAYS[weekday]),
            Part::Weekday(run) => {
                out.push_str(&own_weekday(weekday, run, language));
                Ok(())
            }
            Part::Hour(run) => {
                let shown = if halved { (hour + 11) % 12 + 1 } else { hour };
                write!(out, "{shown:0run$}")
            }
            Part::Minute(run) => write!(out, "{minute:0run$}"),
            Part::Second(run) => write!(out, "{second:0run$}"),
            Part::Decimals(count) => {
                let digits = format!("{:03}", ms % 1_000);
                write!(out, ".{digits:0<count$.count$}")
            }
            Part::Half(whole) => {
                let half = if hour < 12 { "AM" } else { "PM" };
                write!(out, "{}", if whole { half } else { &half[..1] })
            }
            Part::Count(unit, run) => {
                let all = whole as i64 * DAY_MS + ms;
                write!(out, "{:0run$}", all.div_euclid(unit))
            }
        };
    }
    Some(out)
}

/// The day of the week `weekday` as a run of `run` letters `a` writes it: a language that has the format for its own
/// names by those, another by the names `ddd` and `dddd` write.
fn own_weekday(weekday: usize, run: usize, language: Option<&str>) -> String {
    let own = OWN_WEEKDAYS
        .iter()
        .find(|own| language.is_some_and(|language| language.starts_with(own.language)));
    let long = run != 3;
    match own {
        Some(own) => {
            let (before, after) = if long { own.long } else { own.brief };
            format!("{before}{}{after}", own.short[weekday])
        }
        None if long => WEEKDAYS[weekday].to_owned(),
        None => WEEKDAYS[weekday][..3].to_owned(),
    }
}

#[cfg(test)]
mod tests;
