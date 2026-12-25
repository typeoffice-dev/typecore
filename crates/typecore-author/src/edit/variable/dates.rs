//! The dates a date variable is written from: a date in a display format, and the date that
//! words in a format stand for.
//!
//! A format holds `yyyy` and `yy` for the year, `MM` and `M` for the month, `dd` and `d` for the
//! day, two-letter forms padded with a zero; other text stands as written.

use crate::edit::{EditError, fail};

/// The form a variable's comment writes its date in.
const ISO: &str = "yyyy-MM-dd";

/// A part of a date in a format.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Year { short: bool },
    Month { padded: bool },
    Day { padded: bool },
}

/// The tokens of a format, each before those it starts with.
const TOKENS: [(&str, Part); 6] = [
    ("yyyy", Part::Year { short: false }),
    ("yy", Part::Year { short: true }),
    ("MM", Part::Month { padded: true }),
    ("M", Part::Month { padded: false }),
    ("dd", Part::Day { padded: true }),
    ("d", Part::Day { padded: false }),
];

/// One step of a format: a part of the date, or a character of its own.
enum Step {
    Part(Part),
    Written(char),
}

fn steps(format: &str) -> Vec<Step> {
    let mut out = Vec::new();
    let mut rest = format;
    while let Some(c) = rest.chars().next() {
        match TOKENS.iter().find(|(token, _)| rest.starts_with(token)) {
            Some((token, part)) => {
                out.push(Step::Part(*part));
                rest = &rest[token.len()..];
            }
            None => {
                out.push(Step::Written(c));
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out
}

/// The days of `month` in `year`; none for a month there is not.
fn days_of(year: u32, month: u32) -> Option<u32> {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 if leap => Some(29),
        2 => Some(28),
        _ => None,
    }
}

/// The year, the month and the day `words` write in `format`; none where they are not that
/// format, or name no day of the calendar.
fn read(words: &str, format: &str) -> Option<(u32, u32, u32)> {
    let mut rest = words;
    let (mut year, mut month, mut day) = (None, None, None);
    for step in steps(format) {
        let part = match step {
            Step::Written(c) => {
                rest = rest.strip_prefix(c)?;
                continue;
            }
            Step::Part(part) => part,
        };
        let (least, most) = match part {
            Part::Year { short: false } => (4, 4),
            Part::Year { short: true }
            | Part::Month { padded: true }
            | Part::Day { padded: true } => (2, 2),
            Part::Month { padded: false } | Part::Day { padded: false } => (1, 2),
        };
        let digits = rest
            .bytes()
            .take(most)
            .take_while(u8::is_ascii_digit)
            .count();
        if digits < least {
            return None;
        }
        let number: u32 = rest[..digits].parse().ok()?;
        rest = &rest[digits..];
        let (slot, number) = match part {
            Part::Year { short: true } => (&mut year, 2000 + number),
            Part::Year { short: false } => (&mut year, number),
            Part::Month { .. } => (&mut month, number),
            Part::Day { .. } => (&mut day, number),
        };
        if slot.is_some_and(|before| before != number) {
            return None;
        }
        *slot = Some(number);
    }
    let (year, month, day) = (year?, month?, day?);
    (rest.is_empty() && (1..=days_of(year, month)?).contains(&day)).then_some((year, month, day))
}

/// `date` (`yyyy-mm-dd`) written in `format`.
///
/// # Errors
///
/// A date not written `yyyy-mm-dd`, or that the calendar does not have.
pub fn format_date(date: &str, format: &str) -> Result<String, EditError> {
    let Some((year, month, day)) = read(date, ISO) else {
        return fail(format!("`{date}` is not a date written yyyy-mm-dd"));
    };
    Ok(steps(format)
        .into_iter()
        .map(|step| match step {
            Step::Written(c) => c.to_string(),
            Step::Part(Part::Year { short: false }) => format!("{year:04}"),
            Step::Part(Part::Year { short: true }) => format!("{:02}", year % 100),
            Step::Part(Part::Month { padded: true }) => format!("{month:02}"),
            Step::Part(Part::Day { padded: true }) => format!("{day:02}"),
            Step::Part(Part::Month { padded: false }) => month.to_string(),
            Step::Part(Part::Day { padded: false }) => day.to_string(),
        })
        .collect())
}

/// The date (`yyyy-mm-dd`) that `words` write in `format`; none where they are not that format,
/// where the format leaves out the year, the month or the day, and for a day the calendar does
/// not have. A year of two digits is one of the 2000s.
#[must_use]
pub fn read_date(words: &str, format: &str) -> Option<String> {
    let (year, month, day) = read(words.trim(), format)?;
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_in_a_format_are_the_date_they_write() {
        let date = |words, format| read_date(words, format);
        assert_eq!(
            date("2026년 3월 7일", "yyyy년 M월 d일").unwrap(),
            "2026-03-07"
        );
        assert_eq!(date(" 26.03.07 ", "yy.MM.dd").unwrap(), "2026-03-07");
        assert_eq!(date("2026-10-20", ISO).unwrap(), "2026-10-20");
        assert_eq!(date("2026-10-20", "yyyy.MM.dd"), None);
        assert_eq!(date("2026-10-20까지", ISO), None);
        assert_eq!(date("3/7", "M/d"), None);
        assert_eq!(date("2026-02-29", ISO), None);
        assert_eq!(date("2028-02-29", ISO).unwrap(), "2028-02-29");
        assert_eq!(date("2026-13-01", ISO), None);
    }

    #[test]
    fn a_date_reads_back_from_the_words_its_format_writes() {
        for format in ["yyyy-MM-dd", "yyyy년 M월 d일", "yyyy. M. d.", "yy/MM/dd"] {
            let words = format_date("2026-10-07", format).unwrap();
            assert_eq!(read_date(&words, format).as_deref(), Some("2026-10-07"));
        }
    }
}
