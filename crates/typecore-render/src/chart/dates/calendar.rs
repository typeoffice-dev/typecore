//! The civil calendar, and dates written through a spreadsheet's formats.

use std::fmt::Write as _;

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
const WEEKDAYS: [&str; 7] = [
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
];

/// `day` (days since 1970-01-01) written through the spreadsheet date
/// format `code`: `yyyy` `yy`, `mmmm` `mmm` `mm` `m`, `dddd` `ddd` `dd`
/// `d`, quoted text and `\`-escaped characters, any other character as
/// itself. The first section of a sectioned code is used. Returns `None`
/// for a code that names no date part, which is a number format.
pub(in crate::chart) fn format_date(code: &str, day: i64) -> Option<String> {
    let code = code.split(';').next().unwrap_or(code);
    let (y, m, d) = civil_from_days(day);
    let month = usize::try_from(m.saturating_sub(1)).ok()?;
    let weekday = usize::try_from(day.rem_euclid(7)).ok()?;
    let mut out = String::new();
    let mut dated = false;
    let chars: Vec<char> = code.chars().collect();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        // Only a date part reads its run of letters; any other character
        // stands for itself, so a long run of one is walked once.
        let run = if matches!(c.to_ascii_lowercase(), 'y' | 'm' | 'd') {
            chars[i..]
                .iter()
                .take_while(|x| x.eq_ignore_ascii_case(&c))
                .count()
        } else {
            1
        };
        match c.to_ascii_lowercase() {
            '"' => {
                let close = chars[i + 1..].iter().position(|x| *x == '"');
                let end = close.map_or(chars.len(), |p| i + 1 + p);
                out.extend(&chars[i + 1..end]);
                i = end + 1;
                continue;
            }
            '\\' => {
                if let Some(next) = chars.get(i + 1) {
                    out.push(*next);
                }
                i += 2;
                continue;
            }
            '[' => {
                // A locale, colour or condition: drawn as nothing.
                let close = chars[i..].iter().position(|x| *x == ']');
                i = close.map_or(chars.len(), |p| i + p + 1);
                continue;
            }
            'y' => {
                dated = true;
                if run <= 2 {
                    let _ = write!(out, "{:02}", y.rem_euclid(100));
                } else {
                    let _ = write!(out, "{y}");
                }
            }
            'm' => {
                dated = true;
                match run {
                    1 => out.push_str(&m.to_string()),
                    2 => {
                        let _ = write!(out, "{m:02}");
                    }
                    3 => out.push_str(MONTHS[month].get(..3)?),
                    5 => out.push_str(MONTHS[month].get(..1)?),
                    _ => out.push_str(MONTHS[month]),
                }
            }
            'd' => {
                dated = true;
                match run {
                    1 => out.push_str(&d.to_string()),
                    2 => {
                        let _ = write!(out, "{d:02}");
                    }
                    3 => out.push_str(WEEKDAYS[weekday].get(..3)?),
                    _ => out.push_str(WEEKDAYS[weekday]),
                }
            }
            _ => {
                out.push(c);
                i += 1;
                continue;
            }
        }
        i += run;
    }
    dated.then_some(out)
}

/// Whether the spreadsheet format `code` writes a time of day, which [`format_date`] does not: an hour or
/// a second outside its quoted text, its escaped characters and its brackets, or a count of hours, minutes
/// or seconds, which stands in brackets.
pub(super) fn writes_time(code: &str) -> bool {
    let time = |c: char| matches!(c, 'h' | 'H' | 's' | 'S');
    let mut chars = code.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                let _ = chars.by_ref().find(|c| *c == '"');
            }
            '\\' => {
                let _ = chars.next();
            }
            '[' => {
                let inside: Vec<char> = chars.by_ref().take_while(|c| *c != ']').collect();
                let counts = |c: &char| time(*c) || matches!(c, 'm' | 'M');
                if !inside.is_empty() && inside.iter().all(counts) {
                    return true;
                }
            }
            c if time(c) => return true,
            _ => {}
        }
    }
    false
}

/// The civil date `(year, month, day)` of day number `z` (days since
/// 1970-01-01), by Howard Hinnant's `civil_from_days`.
pub(super) fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (
        y,
        u32::try_from(m).unwrap_or(1),
        u32::try_from(d).unwrap_or(1),
    )
}

/// The day number of the civil date `(y, m, d)`, a day past the end of the
/// month carried into the next (`days_from_civil`, Howard Hinnant).
pub(super) fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
