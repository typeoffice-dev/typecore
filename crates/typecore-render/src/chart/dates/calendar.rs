//! The units a date axis counts in and the days a chart's numbers are.

use typecore_data::number_format::{DateSystem, civil_from_days, days_from_civil};
use typecore_model::chart::{ChartData, TimeUnit};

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

/// What the numbers of the cells of `chart` count as dates: one stating no system counts from 1904.
pub(crate) fn date_system(chart: &ChartData<'_>) -> DateSystem {
    if chart.date_1904.unwrap_or(true) {
        DateSystem::From1904
    } else {
        DateSystem::From1900
    }
}

/// The first serial after the 29 February 1900 the 1900 system counts, which never was: the ones before it
/// start a day later.
const AFTER_LEAP_DAY: i64 = 61;

/// The day number (days since 1970-01-01) of the date of `serial` in `system`, the fraction of a day dropped.
pub(super) fn day_number(system: DateSystem, serial: f64) -> Option<i64> {
    let whole = serial.floor();
    if !(-1.0e7..1.0e7).contains(&whole) {
        return None;
    }
    let whole = whole as i64;
    let first = match system {
        DateSystem::From1904 => days_from_civil(1904, 1, 1),
        DateSystem::From1900 if whole < AFTER_LEAP_DAY => days_from_civil(1899, 12, 31),
        DateSystem::From1900 | DateSystem::From1899 => days_from_civil(1899, 12, 30),
    };
    Some(first + whole)
}

/// The serial in `system` of the day number `day`, the inverse of [`day_number`].
pub(super) fn serial_of(system: DateSystem, day: i64) -> f64 {
    let late = day - days_from_civil(1899, 12, 30);
    let serial = match system {
        DateSystem::From1904 => day - days_from_civil(1904, 1, 1),
        DateSystem::From1900 if late < AFTER_LEAP_DAY => late - 1,
        DateSystem::From1900 | DateSystem::From1899 => late,
    };
    serial as f64
}
