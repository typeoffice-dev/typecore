//! The time a stroke was drawn at: an InkML context's `<inkml:timestamp timeString="...">` plus a
//! trace's `timeOffset`, as milliseconds since the Unix epoch.
//!
//! PowerPoint 16.114 writes `timeString` as `YYYY-MM-DDThh:mm:ss.mmm` with no zone designator
//! and means UTC (a deck saved at 10:17 in UTC+9 states `01:17`,
//! `testing/powerpoint-probes/ink-keep`). A `timeString` that does state a zone (`Z` or
//! `+hh:mm`) is read at that zone.

/// The most a time may be, in milliseconds: the end of year 9999, which keeps every sum of a
/// time and an offset a whole number a float holds exactly.
pub(super) const MAX_TIME_MS: f64 = 253_402_300_799_999.0;

/// The days from 1970-01-01 to the civil date `year`-`month`-`day` (proleptic Gregorian).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of the day `days` from 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The digits of `text` as a number when it holds exactly `len` of them.
fn digits(text: &str, len: usize) -> Option<i64> {
    (text.len() == len && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

/// `time_string` (an XML Schema `dateTime`) as milliseconds since the Unix epoch, or `None` for a
/// text that is not one: `YYYY-MM-DDThh:mm:ss`, an optional fraction of a second, an optional
/// `Z` or `+hh:mm` / `-hh:mm` zone (none is UTC). Years 1970 to 9999 are read.
pub fn parse_time_string(time_string: &str) -> Option<f64> {
    let text = time_string.trim();
    let (date, rest) = text.split_once('T')?;
    let mut date = date.split('-');
    let (year, month, day) = (
        digits(date.next()?, 4)?,
        digits(date.next()?, 2)?,
        digits(date.next()?, 2)?,
    );
    if date.next().is_some() || !(1970..=9999).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_days = match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !(1..=month_days).contains(&day) {
        return None;
    }
    // The clock is up to the zone, which starts at `Z`, `+` or `-`.
    let zone_at = rest.find(['Z', '+', '-']).unwrap_or(rest.len());
    let (clock, zone) = rest.split_at(zone_at);
    let (whole, fraction) = clock.split_once('.').unwrap_or((clock, ""));
    let mut parts = whole.split(':');
    let (hour, minute, second) = (
        digits(parts.next()?, 2)?,
        digits(parts.next()?, 2)?,
        digits(parts.next()?, 2)?,
    );
    if parts.next().is_some() || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    if fraction.len() > 9 || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    // Milliseconds: the fraction's first three digits, padded.
    let millis: i64 = format!("{fraction:0<3}")[..3].parse().ok()?;
    let offset_minutes = match zone {
        "" | "Z" => 0,
        _ => {
            let sign = if zone.starts_with('-') { -1 } else { 1 };
            let (h, m) = zone[1..].split_once(':')?;
            sign * (digits(h, 2)? * 60 + digits(m, 2)?)
        }
    };
    let seconds = days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second
        - offset_minutes * 60;
    let ms = (seconds * 1_000 + millis) as f64;
    (0.0..=MAX_TIME_MS).contains(&ms).then_some(ms)
}

/// `ms` (milliseconds since the Unix epoch, UTC) as `YYYY-MM-DDThh:mm:ss.mmm`, the form
/// PowerPoint writes; `None` for a time outside 1970 to 9999.
pub fn format_time_string(ms: f64) -> Option<String> {
    if !(0.0..=MAX_TIME_MS).contains(&ms) {
        return None;
    }
    let ms = ms.floor() as i64;
    let (days, in_day) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
    let (year, month, day) = civil_from_days(days);
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}",
        in_day / 3_600_000,
        in_day / 60_000 % 60,
        in_day / 1_000 % 60,
        in_day % 1_000
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn powerpoint_s_time_string_is_utc_milliseconds() {
        // 2026-10-31T01:17:11.413 UTC.
        let ms = parse_time_string("2026-10-31T01:17:11.413").unwrap();
        assert_eq!(ms, 1_793_409_431_413.0);
        assert_eq!(
            format_time_string(ms).as_deref(),
            Some("2026-10-31T01:17:11.413")
        );
    }

    #[test]
    fn a_zone_moves_the_time_and_none_means_utc() {
        let utc = parse_time_string("2026-10-31T01:17:11.413").unwrap();
        assert_eq!(parse_time_string("2026-10-31T01:17:11.413Z"), Some(utc));
        assert_eq!(
            parse_time_string("2026-10-31T10:17:11.413+09:00"),
            Some(utc)
        );
        assert_eq!(
            parse_time_string("2026-10-30T20:17:11.413-05:00"),
            Some(utc)
        );
        // A fraction of any length counts its first three digits; none is a whole second.
        assert_eq!(parse_time_string("2026-10-31T01:17:11"), Some(utc - 413.0));
        assert_eq!(parse_time_string("2026-10-31T01:17:11.4139999"), Some(utc));
    }

    #[test]
    fn what_is_no_date_time_is_refused() {
        for text in [
            "",
            "2026-10-31",
            "2026-13-01T00:00:00",
            "2026-02-29T00:00:00",
            "2026-10-31T24:00:00",
            "2026-10-31T01:17",
            "2026-10-31T01:17:11.x",
            "1969-12-31T23:59:59",
            "10000-01-01T00:00:00",
            "2026-10-31T01:17:11+9",
            "2026-1-31T01:17:11",
            "2026-10-31T01:17:11.0000000000",
        ] {
            assert_eq!(parse_time_string(text), None, "{text:?}");
        }
        assert_eq!(
            parse_time_string("2028-02-29T00:00:00"),
            Some(1_835_395_200_000.0)
        );
    }

    #[test]
    fn a_time_formats_and_reads_back_across_the_range() {
        for ms in [
            0.0,
            951_782_400_000.0,
            4_102_444_799_999.0,
            253_402_300_799_999.0,
        ] {
            let text = format_time_string(ms).unwrap();
            assert_eq!(parse_time_string(&text), Some(ms), "{text}");
        }
        assert_eq!(format_time_string(-1.0), None);
        assert_eq!(format_time_string(f64::NAN), None);
        assert_eq!(format_time_string(1e18), None);
    }
}
