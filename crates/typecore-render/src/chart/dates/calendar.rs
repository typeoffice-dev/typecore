//! The civil calendar, the units a date axis counts in and the days a chart's numbers are.

use typecore_model::chart::{ChartData, TimeUnit};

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

/// The running number of the unit `day` falls in: the day itself, its
/// month counted from year 0, or its year.
pub(super) fn unit_index(unit: TimeUnit, day: i64) -> i64 {
    let (y, m, _) = civil_from_days(day);
    match unit {
        TimeUnit::Days => day,
        TimeUnit::Months => y * 12 + i64::from(m) - 1,
        TimeUnit::Years => y,
    }
}

/// The first day of unit number `index` (see [`unit_index`]).
pub(super) fn unit_start(unit: TimeUnit, index: i64) -> i64 {
    match unit {
        TimeUnit::Days => index,
        TimeUnit::Months => {
            let month = u32::try_from(index.rem_euclid(12) + 1).unwrap_or(1);
            days_from_civil(index.div_euclid(12), month, 1)
        }
        TimeUnit::Years => days_from_civil(index, 1, 1),
    }
}

/// `day` moved on by `n` units, a month or a year keeping its day of the
/// month where the target month has it.
pub(super) fn advance(day: i64, unit: TimeUnit, n: i64) -> i64 {
    let (y, m, d) = civil_from_days(day);
    match unit {
        TimeUnit::Days => day + n,
        TimeUnit::Months => {
            let index = y * 12 + i64::from(m) - 1 + n;
            let month = u32::try_from(index.rem_euclid(12) + 1).unwrap_or(1);
            days_from_civil(index.div_euclid(12), month, d)
        }
        TimeUnit::Years => days_from_civil(y + n, m, d),
    }
}

/// Which day a chart's date serial 0 is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DateSystem {
    pub(super) from_1904: bool,
}

/// The first serial after the 29 February 1900 the 1900 system counts, which never was: the ones before it
/// start a day later.
const AFTER_LEAP_DAY: i64 = 61;

impl DateSystem {
    /// That of `chart`: one stating none counts from 1904.
    pub(super) fn of(chart: &ChartData<'_>) -> Self {
        Self {
            from_1904: chart.date_1904.unwrap_or(true),
        }
    }

    /// The day number (days since 1970-01-01) of `serial`'s date, the
    /// fraction of a day dropped.
    pub(super) fn day_number(self, serial: f64) -> Option<i64> {
        let whole = serial.floor();
        if !(-1.0e7..1.0e7).contains(&whole) {
            return None;
        }
        let whole = whole as i64;
        Some(if self.from_1904 {
            days_from_civil(1904, 1, 1) + whole
        } else if whole < AFTER_LEAP_DAY {
            days_from_civil(1899, 12, 31) + whole
        } else {
            days_from_civil(1899, 12, 30) + whole
        })
    }

    /// The serial of the day number `day`, the inverse of [`Self::day_number`].
    pub(super) fn serial(self, day: i64) -> f64 {
        let serial = if self.from_1904 {
            day - days_from_civil(1904, 1, 1)
        } else {
            let late = day - days_from_civil(1899, 12, 30);
            if late < AFTER_LEAP_DAY {
                late - 1
            } else {
                late
            }
        };
        serial as f64
    }
}
