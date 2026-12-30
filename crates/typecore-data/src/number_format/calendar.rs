//! Days in the calendars a code names.

use super::umm_al_qura::{FIRST_SERIAL, FIRST_YEAR, MONTHS};

/// Days since 1970-01-01 of a civil date (proleptic Gregorian).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of a day counted from 1970-01-01.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// What the serial numbers of dates count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DateSystem {
    /// Days from 1899-12-31, the first of which it names 1900-01-00, a 29 February in 1900 among them.
    #[default]
    From1900,
    /// Days from 1904-01-01.
    From1904,
    /// Days of the calendar from 1899-12-30, as the numbers of an extended chart do.
    From1899,
}

/// The civil date of the day a serial number falls in, its time rounded to the second; none before the first day of the
/// date system and behind 9999-12-31. The 1900 date system names 1900-01-00 before its first day, and 1900-02-29.
pub fn date_of(serial: f64, system: DateSystem) -> Option<(i64, u32, u32)> {
    let date = Day::of(serial + HALF_SECOND, system)?.civil();
    Some((date.year, date.month as u32, date.day))
}

/// Half a second in days.
const HALF_SECOND: f64 = 0.5 / 86_400.0;

/// The largest serial number a date takes in the 1900 date system, 9999-12-31.
pub const MAX_SERIAL: f64 = 2_958_465.0;

/// The days between the serial numbers of the 1900 and of the 1904 date system.
const BETWEEN_SYSTEMS: i64 = 1462;

/// The day the 1900 date system counts and no calendar has: 1900-02-29.
const LEAP_DAY: i64 = 60;

/// The day a serial number names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Day {
    /// Its serial number in the 1900 date system, minus one for the day before the first.
    serial: i64,
    /// Whether it is a day of the calendar alone, which has no 1900-01-00.
    real: bool,
}

/// A date of a calendar: its year, its month from one and its day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Date {
    pub(super) year: i64,
    pub(super) month: usize,
    pub(super) day: u32,
}

impl Day {
    /// The day `serial` counts in `system`; none before its first day and behind 9999-12-31.
    pub(super) fn of(serial: f64, system: DateSystem) -> Option<Self> {
        let first = match system {
            DateSystem::From1904 => BETWEEN_SYSTEMS as f64,
            DateSystem::From1900 | DateSystem::From1899 => 0.0,
        };
        let serial = serial.floor() + first;
        let serial = (first..=MAX_SERIAL)
            .contains(&serial)
            .then_some(serial as i64)?;
        let real = system == DateSystem::From1899;
        Some(Self {
            serial: serial - i64::from(real && serial <= LEAP_DAY),
            real,
        })
    }

    /// Its civil date. The 1900 date system names 1900-01-00 before its first day, and 1900-02-29.
    pub(super) fn civil(self) -> Date {
        let (year, month, day) = match self.serial {
            0 if !self.real => (1900, 1, 0),
            LEAP_DAY => (1900, 2, 29),
            _ => civil_from_days(self.since_1970()),
        };
        Date {
            year,
            month: month as usize,
            day,
        }
    }

    /// Its day of the week from Monday. The 1900 date system counts the days before 1900-03-01 on from a 29 February.
    pub(super) fn weekday(self) -> usize {
        let since = if self.real {
            self.since_1970() + 3
        } else {
            self.serial + 5
        };
        since.rem_euclid(7) as usize
    }

    fn since_1970(self) -> i64 {
        let before = i64::from(self.serial < LEAP_DAY);
        days_from_civil(1899, 12, 30) + self.serial + before
    }

    /// Days from the first day of the year 1 of the Gregorian calendar, which is the first.
    fn fixed(self) -> i64 {
        self.since_1970() + 719_163
    }
}

/// A calendar by the byte a locale names it with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Calendar {
    #[default]
    Gregorian,
    /// The Gregorian calendar without the day 1900-02-29.
    Civil,
    /// The Gregorian calendar with the years of the Japanese eras.
    Japanese,
    /// The Gregorian calendar of Taiwan, which shortens no year.
    Taiwan,
    /// The Gregorian calendar with its years counted from so many years before.
    Shifted(i64),
    Hijri,
    Hebrew,
    Saka,
    Persian,
    UmmAlQura,
}

impl Calendar {
    pub(super) fn of(byte: u8) -> Self {
        match byte {
            0x03 => Self::Japanese,
            0x04 => Self::Taiwan,
            0x05 => Self::Shifted(2333),
            0x06 => Self::Hijri,
            0x07 => Self::Shifted(543),
            0x08 => Self::Hebrew,
            0x09..=0x0C => Self::Civil,
            0x10 => Self::Saka,
            0x16 => Self::Persian,
            0x17 => Self::UmmAlQura,
            _ => Self::Gregorian,
        }
    }

    /// The date of `day`; none for 1900-02-29 in a calendar that does not count it.
    pub(super) fn date(self, day: Day) -> Option<Date> {
        let civil = day.civil();
        let shifted = |by| Date {
            year: civil.year + by,
            ..civil
        };
        let date = match self {
            Self::Gregorian | Self::Taiwan => return Some(civil),
            Self::Shifted(by) => return Some(shifted(by)),
            Self::Japanese => {
                let year = Era::of(day).map_or(civil.year, |(_, year)| year);
                return Some(Date { year, ..civil });
            }
            Self::Civil => civil,
            Self::Hijri => hijri(day.fixed()),
            Self::Hebrew => hebrew(day.fixed()),
            Self::Saka => saka(day.fixed()),
            Self::Persian => persian(day.fixed()),
            Self::UmmAlQura => umm_al_qura(day),
        };
        (day.serial != LEAP_DAY).then_some(date)
    }
}

/// An era of Japan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Era {
    /// Its first day in the 1900 date system.
    first: i64,
    year: i64,
    pub(super) name: &'static str,
    pub(super) letter: &'static str,
}

/// The eras from the last to the first; the days before them count in the first.
const ERAS: [Era; 5] = [
    era(43_586, 2019, "令和", "R"),
    era(32_516, 1989, "平成", "H"),
    era(9_856, 1926, "昭和", "S"),
    era(4_595, 1912, "大正", "T"),
    era(i64::MIN, 1868, "明治", "M"),
];

const fn era(first: i64, year: i64, name: &'static str, letter: &'static str) -> Era {
    Era {
        first,
        year,
        name,
        letter,
    }
}

impl Era {
    /// The era of `day` and its year in it.
    pub(super) fn of(day: Day) -> Option<(Self, i64)> {
        let era = ERAS.iter().find(|era| day.serial >= era.first)?;
        Some((*era, day.civil().year - era.year + 1))
    }
}

/// The date `rest` days from the first of a year whose months have these `lengths`.
fn in_year(year: i64, mut rest: i64, lengths: impl IntoIterator<Item = i64>) -> Date {
    let mut month = 1;
    for length in lengths {
        if rest < length {
            break;
        }
        rest -= length;
        month += 1;
    }
    Date {
        year,
        month,
        day: rest as u32 + 1,
    }
}

/// The Islamic calendar by its rule: eleven of thirty years have a day more, the fifteenth among them.
fn hijri(fixed: i64) -> Date {
    let since = fixed - 227_014;
    let start = |year: i64| (year - 1) * 354 + (4 + 11 * year).div_euclid(30);
    let mut year = (30 * since).div_euclid(10_631) + 1;
    while start(year) > since {
        year -= 1;
    }
    while start(year + 1) <= since {
        year += 1;
    }
    let months = (0..11).map(|month| 30 - month % 2);
    in_year(year, since - start(year), months)
}

/// The Umm al-Qura calendar by its table, the rule before and behind it.
fn umm_al_qura(day: Day) -> Date {
    let mut rest = day.serial - FIRST_SERIAL;
    for (year, months) in (FIRST_YEAR..).zip(MONTHS) {
        let length = |month: u32| 29 + i64::from(months >> month & 1);
        let days: i64 = (0..12).map(length).sum();
        if rest >= 0 && rest < days {
            return in_year(year, rest, (0..12).map(length));
        }
        rest -= days;
    }
    hijri(day.fixed())
}

fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

/// The national calendar of India: its year begins on 22 March, 21 March in a leap year.
fn saka(fixed: i64) -> Date {
    let start = |year: i64| {
        let day = if is_leap(year) { 21 } else { 22 };
        days_from_civil(year, 3, day) + 719_163
    };
    let (mut year, _, _) = civil_from_days(fixed - 719_163);
    if start(year) > fixed {
        year -= 1;
    }
    let first = 30 + i64::from(is_leap(year));
    let months = [first, 31, 31, 31, 31, 31, 30, 30, 30, 30, 30];
    in_year(year - 78, fixed - start(year), months)
}

/// The Persian calendar by its rule of 33 years, eight of them leap years. It names the days of the years 1178 to
/// 1633 (1799 to 2255) as the sun does.
fn persian(fixed: i64) -> Date {
    let length = |year: i64| 365 + i64::from((25 * year + 11).rem_euclid(33) < 8);
    let since = fixed - 226_895;
    let cycles = since.div_euclid(12_053);
    let mut rest = since - cycles * 12_053;
    let mut year = 33 * cycles + 1;
    while rest >= length(year) {
        rest -= length(year);
        year += 1;
    }
    let months = [31, 31, 31, 31, 31, 31, 30, 30, 30, 30, 30];
    in_year(year, rest, months)
}

/// Days from the beginning of the Hebrew calendar to the new moon its year begins with.
fn hebrew_new_moon(year: i64) -> i64 {
    let months = (235 * year - 234).div_euclid(19);
    let parts = 12_084 + 13_753 * months;
    let day = months * 29 + parts.div_euclid(25_920);
    day + i64::from((3 * (day + 1)).rem_euclid(7) < 3)
}

/// The first day of a Hebrew year.
fn hebrew_year(year: i64) -> i64 {
    let (before, new, next) = (
        hebrew_new_moon(year - 1),
        hebrew_new_moon(year),
        hebrew_new_moon(year + 1),
    );
    let put_off = if next - new == 356 {
        2
    } else {
        i64::from(new - before == 382)
    };
    new + put_off - 1_373_427
}

/// The Hebrew calendar, its months counted from Tishri, of which a leap year has thirteen.
fn hebrew(fixed: i64) -> Date {
    let mut year = (fixed + 1_373_427).div_euclid(366) + 1;
    while hebrew_year(year + 1) <= fixed {
        year += 1;
    }
    let days = hebrew_year(year + 1) - hebrew_year(year);
    let heshvan = 29 + i64::from(days % 10 == 5);
    let kislev = 30 - i64::from(days % 10 == 3);
    let mut months = vec![30, heshvan, kislev, 29, 30];
    if days > 380 {
        months.push(30);
    }
    months.extend([29, 30, 29, 30, 29, 30]);
    in_year(year, fixed - hebrew_year(year), months)
}

/// Whether a Hebrew year has thirteen months.
pub(super) fn is_hebrew_leap(year: i64) -> bool {
    (7 * year + 1).rem_euclid(19) < 7
}
