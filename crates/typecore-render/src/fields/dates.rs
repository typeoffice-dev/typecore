//! What a `datetime{N}` field prints, by the language of its run.
//!
//! The tables are `PowerPoint`'s own (16.113, macOS), read from its PDF of
//! `SlideGlance/slideglance:testing/corpus/decks/probes/fields.pptx`, which sets every date
//! variant once per language: one slide each for en-US, de-DE, ko-KR,
//! ja-JP, zh-CN and zh-TW. A language with no table prints the en-US
//! one, as ko-KR, ja-JP and the Chinese variants print `datetime1` and
//! `datetime5`.
//!
//! CJK equality: Korean, Japanese, Simplified and Traditional Chinese each
//! have a table of their own, read from their own slide.
//!
//! **What the reference fixes and what it leaves open.** The export ran
//! on 10 October 2026, a date whose month and day are both `10`, so the
//! slide alone cannot tell month-first from day-first or whether a
//! one-digit number is padded. Two cells are fixed by an earlier export
//! on 9 October 2026 (`corpus/decks/generated/locale-formats.pptx`):
//! `datetime1` prints `10/9/26` under ko-KR, so the short date is
//! month-first and unpadded, and `09.10.26` under de-DE, so the German
//! short date is day-first and padded. The other numeric cells follow
//! the order and padding of the short date of their language: de-DE's
//! `datetime3` (`10/10/2026`) and `datetime5` (`26-10-10`) are taken as
//! `dd/MM/yyyy` and `yy-MM-dd`, and the Korean, Japanese and Chinese
//! year-month-day forms as unpadded.
//!
//! The time variants (`datetime8` to `datetime13`) are not in the probe:
//! two exports print two different seconds, so no export of them is a
//! reference. They print the form MS-OI29500 Part 1 §21.1.2.2.4 gives,
//! in every language, after the short date of the run's language.

use super::Timestamp;

/// The tables there are; any other language prints [`Locale::English`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Locale {
    English,
    German,
    Korean,
    Japanese,
    SimplifiedChinese,
    TraditionalChinese,
}

impl Locale {
    /// The table a run's `lang` (a BCP 47 tag) prints with. Chinese is
    /// told apart by its region or script: `TW`, `HK`, `MO` and `Hant`
    /// are Traditional, everything else Simplified.
    fn of(lang: Option<&str>) -> Self {
        let Some(lang) = lang else {
            return Self::English;
        };
        let mut parts = lang.split(['-', '_']);
        let primary = parts.next().unwrap_or_default().to_ascii_lowercase();
        match primary.as_str() {
            "de" => Self::German,
            "ko" => Self::Korean,
            "ja" => Self::Japanese,
            "zh" => {
                let traditional = parts.any(|p| {
                    let p = p.to_ascii_lowercase();
                    matches!(p.as_str(), "tw" | "hk" | "mo" | "hant")
                });
                if traditional {
                    Self::TraditionalChinese
                } else {
                    Self::SimplifiedChinese
                }
            }
            _ => Self::English,
        }
    }
}

/// What `field_type` prints for `ts` in a run whose language is `lang`,
/// or `None` for a variant no table names or a month outside the
/// calendar.
pub fn format_datetime(field_type: &str, lang: Option<&str>, ts: &Timestamp) -> Option<String> {
    if !(1..=12).contains(&ts.month) {
        return None;
    }
    let locale = Locale::of(lang);
    let short = short_date(locale, ts);
    let (h12, meridiem) = to_12_hour(ts.hour);
    let out = match field_type {
        "datetime" | "datetimeFigureOut" | "datetime1" => short,
        "datetime2" => long_with_weekday(locale, ts)?,
        "datetime3" => datetime3(locale, ts)?,
        "datetime4" => datetime4(locale, ts)?,
        "datetime5" => datetime5(locale, ts)?,
        "datetime6" => datetime6(locale, ts)?,
        "datetime7" => datetime7(locale, ts)?,
        "datetime8" => format!("{short} {h12}:{:02} {meridiem}", ts.minute),
        "datetime9" => format!("{short} {h12}:{:02}:{:02} {meridiem}", ts.minute, ts.second),
        "datetime10" => format!("{:02}:{:02}", ts.hour, ts.minute),
        "datetime11" => format!("{:02}:{:02}:{:02}", ts.hour, ts.minute, ts.second),
        "datetime12" => format!("{h12}:{:02} {meridiem}", ts.minute),
        "datetime13" => format!("{h12}:{:02}:{:02} {meridiem}", ts.minute, ts.second),
        _ => return None,
    };
    Some(out)
}

fn two_digit_year(ts: &Timestamp) -> i32 {
    ts.year.rem_euclid(100)
}

/// `datetime`, `datetimeFigureOut` and `datetime1`: `M/d/yy`, and
/// `dd.MM.yy` in German.
fn short_date(locale: Locale, ts: &Timestamp) -> String {
    match locale {
        Locale::German => format!("{:02}.{:02}.{:02}", ts.day, ts.month, two_digit_year(ts)),
        _ => format!("{}/{}/{:02}", ts.month, ts.day, two_digit_year(ts)),
    }
}

/// `datetime2`. Korean names the month in English, as the reference
/// shows it.
fn long_with_weekday(locale: Locale, ts: &Timestamp) -> Option<String> {
    Some(match locale {
        Locale::German => format!(
            "{}, {}. {} {}",
            weekday_de(ts.weekday)?,
            ts.day,
            month_de(ts.month)?,
            ts.year
        ),
        Locale::Korean => format!(
            "{}년 {} {}일 {}",
            ts.year,
            month_en(ts.month)?,
            ts.day,
            weekday_ko(ts.weekday)?
        ),
        _ => format!(
            "{}, {} {}, {}",
            weekday_en(ts.weekday)?,
            month_en(ts.month)?,
            ts.day,
            ts.year
        ),
    })
}

fn datetime3(locale: Locale, ts: &Timestamp) -> Option<String> {
    Some(match locale {
        Locale::German => format!("{:02}/{:02}/{}", ts.day, ts.month, ts.year),
        Locale::Korean => format!("단기 {}년 {}월 {}일", dangi_year(ts), ts.month, ts.day),
        Locale::Japanese => {
            let (era, year) = japanese_era(ts)?;
            format!("{era}{year}年{}月{}日", ts.month, ts.day)
        }
        Locale::SimplifiedChinese => format!(
            "{}年{}月{}日{}",
            ts.year,
            ts.month,
            ts.day,
            weekday_zh(ts.weekday)?
        ),
        Locale::TraditionalChinese => format!("{}年{}月{}日", ts.year, ts.month, ts.day),
        Locale::English => format!("{} {} {}", ts.day, month_en(ts.month)?, ts.year),
    })
}

fn datetime4(locale: Locale, ts: &Timestamp) -> Option<String> {
    Some(match locale {
        Locale::German => format!("{}. {} {}", ts.day, month_de(ts.month)?, ts.year),
        Locale::Korean => format!("{}년 {}월 {}일", ts.year, ts.month, ts.day),
        Locale::Japanese => format!("{}年{}月{}日", ts.year, ts.month, ts.day),
        Locale::SimplifiedChinese | Locale::TraditionalChinese => format!(
            "{}年{}月{}日{}",
            ts.year,
            ts.month,
            ts.day,
            weekday_zh(ts.weekday)?
        ),
        Locale::English => format!("{} {}, {}", month_en(ts.month)?, ts.day, ts.year),
    })
}

fn datetime5(locale: Locale, ts: &Timestamp) -> Option<String> {
    Some(match locale {
        Locale::German => format!("{:02}-{:02}-{:02}", two_digit_year(ts), ts.month, ts.day),
        _ => format!(
            "{}-{}-{:02}",
            ts.day,
            month_en_short(ts.month)?,
            two_digit_year(ts)
        ),
    })
}

fn datetime6(locale: Locale, ts: &Timestamp) -> Option<String> {
    Some(match locale {
        Locale::German => format!("{} {:02}", month_de(ts.month)?, two_digit_year(ts)),
        Locale::Korean => format!("{}년 {}월", ts.year, ts.month),
        Locale::Japanese => {
            let (era, year) = japanese_era(ts)?;
            format!("{era}{year}年{}月", ts.month)
        }
        Locale::SimplifiedChinese => format!("{}年{}月", ts.year, ts.month),
        Locale::TraditionalChinese => chinese_numeral_date(ts)?,
        Locale::English => format!("{} {:02}", month_en(ts.month)?, two_digit_year(ts)),
    })
}

fn datetime7(locale: Locale, ts: &Timestamp) -> Option<String> {
    Some(match locale {
        Locale::German => format!("{}-{:02}", month_de_short(ts.month)?, two_digit_year(ts)),
        Locale::Korean => format!("단기 {}년 {}월", dangi_year(ts), ts.month),
        Locale::Japanese => {
            let (era, year) = japanese_era(ts)?;
            format!(
                "{era}{}年{}月{}日",
                kanji_number(year)?,
                kanji_number(ts.month)?,
                kanji_number(ts.day)?
            )
        }
        Locale::TraditionalChinese => chinese_numeral_date(ts)?,
        Locale::SimplifiedChinese | Locale::English => {
            format!("{}-{:02}", month_en_short(ts.month)?, two_digit_year(ts))
        }
    })
}

/// The Dangi year Korean `datetime3` and `datetime7` print: the Gregorian
/// year plus 2333.
fn dangi_year(ts: &Timestamp) -> i32 {
    ts.year.saturating_add(2333)
}

/// The Japanese era and the year within it. Reiwa from 1 May 2019,
/// Heisei from 8 January 1989, Showa from 25 December 1926; `None`
/// before that, where nothing here names the era.
fn japanese_era(ts: &Timestamp) -> Option<(&'static str, u32)> {
    let on_or_after = |y: i32, m: u32, d: u32| (ts.year, ts.month, ts.day) >= (y, m, d);
    let (era, first) = if on_or_after(2019, 5, 1) {
        ("令和", 2019)
    } else if on_or_after(1989, 1, 8) {
        ("平成", 1989)
    } else if on_or_after(1926, 12, 25) {
        ("昭和", 1926)
    } else {
        return None;
    };
    u32::try_from(ts.year - first + 1)
        .ok()
        .map(|year| (era, year))
}

const KANJI_DIGITS: [&str; 10] = ["〇", "一", "二", "三", "四", "五", "六", "七", "八", "九"];

/// 1 to 99 in kanji: `八`, `十`, `十二`, `二十`, `二十三`.
fn kanji_number(n: u32) -> Option<String> {
    let digit = |d: u32| KANJI_DIGITS.get(usize::try_from(d).ok()?).copied();
    Some(match n {
        1..=9 => digit(n)?.to_owned(),
        10..=99 => {
            let (tens, ones) = (n / 10, n % 10);
            let mut out = String::new();
            if tens > 1 {
                out.push_str(digit(tens)?);
            }
            out.push('十');
            if ones > 0 {
                out.push_str(digit(ones)?);
            }
            out
        }
        _ => return None,
    })
}

/// Traditional Chinese `datetime6` and `datetime7`: the year digit by
/// digit with `○` for zero, then the month and day as numerals and the
/// weekday: `二○二六年十月十日星期六`.
fn chinese_numeral_date(ts: &Timestamp) -> Option<String> {
    const DIGITS: [char; 10] = ['○', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
    let year: String = ts
        .year
        .to_string()
        .chars()
        .map(|c| c.to_digit(10).and_then(|d| DIGITS.get(d as usize).copied()))
        .collect::<Option<String>>()?;
    Some(format!(
        "{year}年{}月{}日{}",
        kanji_number(ts.month)?,
        kanji_number(ts.day)?,
        weekday_zh(ts.weekday)?
    ))
}

fn pick<T: Copy>(table: &[T], index: u32) -> Option<T> {
    table.get(usize::try_from(index).ok()?).copied()
}

fn month_en(m: u32) -> Option<&'static str> {
    pick(
        &[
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
        ],
        m.checked_sub(1)?,
    )
}

fn month_en_short(m: u32) -> Option<&'static str> {
    pick(
        &[
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ],
        m.checked_sub(1)?,
    )
}

fn month_de(m: u32) -> Option<&'static str> {
    pick(
        &[
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ],
        m.checked_sub(1)?,
    )
}

fn month_de_short(m: u32) -> Option<&'static str> {
    pick(
        &[
            "Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez",
        ],
        m.checked_sub(1)?,
    )
}

fn weekday_en(w: u8) -> Option<&'static str> {
    pick(
        &[
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ],
        u32::from(w),
    )
}

fn weekday_de(w: u8) -> Option<&'static str> {
    pick(
        &[
            "Montag",
            "Dienstag",
            "Mittwoch",
            "Donnerstag",
            "Freitag",
            "Samstag",
            "Sonntag",
        ],
        u32::from(w),
    )
}

fn weekday_ko(w: u8) -> Option<&'static str> {
    pick(
        &[
            "월요일",
            "화요일",
            "수요일",
            "목요일",
            "금요일",
            "토요일",
            "일요일",
        ],
        u32::from(w),
    )
}

fn weekday_zh(w: u8) -> Option<&'static str> {
    pick(
        &[
            "星期一",
            "星期二",
            "星期三",
            "星期四",
            "星期五",
            "星期六",
            "星期日",
        ],
        u32::from(w),
    )
}

fn to_12_hour(h: u32) -> (u32, &'static str) {
    match h {
        0 => (12, "AM"),
        1..=11 => (h, "AM"),
        12 => (12, "PM"),
        _ => (h - 12, "PM"),
    }
}

#[cfg(test)]
mod tests;
