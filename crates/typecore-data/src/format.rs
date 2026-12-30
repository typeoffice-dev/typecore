//! The number formats a deck writes (`docs/design/deck-inputs.md`, 「참조 API」), and dates as cells hold them.
//!
//! A format is a code of Excel's language ([`NumberFormat`]), read as it stands: a slash is a slash whatever the machine.
//! `General` writes the shortest decimal digits of a number, and letters the language keeps for years and eras are text
//! beside places for digits, so that `0kg` writes kilograms.
//!
//! Dates are Excel serial numbers: days since 1899-12-30 in the 1900 date system, with the day 60 that system counts as
//! 1900-02-29 (a day that did not exist), or days since 1904-01-01 in the 1904 system.

use crate::number_format::{
    DateSystem, General, NumberFormat, Region, Writing, date_of, days_from_civil,
};
pub use crate::number_format::{FormatError, MAX_SERIAL};

/// `format` as a deck states it.
pub fn read_format(format: &str) -> Result<NumberFormat, FormatError> {
    NumberFormat::read(format, Region::Other)
        .or_else(|refused| NumberFormat::read_with_text(format, Region::Other).map_err(|_| refused))
}

/// Whether the cells of a workbook in the number format `id` hold dates or times: by its `code` where the workbook states
/// one, else by the built-in formats (ISO/IEC 29500-1, 18.8.30, the East Asian ones 27 to 36 and 50 to 58 among them).
pub fn is_date_style(id: u32, code: Option<&str>) -> bool {
    match code {
        Some(code) => is_date_format(code),
        None => matches!(id, 14..=22 | 27..=36 | 45..=47 | 50..=58),
    }
}

/// Whether a format writes a date or a time.
pub fn is_date_format(format: &str) -> bool {
    read_format(format).is_ok_and(|format| format.is_date())
}

/// `n` written by `format`. A format of dates writes `n` as a serial number in the date system `date1904` names.
pub fn format_number(n: f64, format: &str, date1904: bool) -> Result<String, FormatError> {
    if !n.is_finite() {
        return Err(FormatError(format!("{n} has no written form")));
    }
    write_number(n, &read_format(format)?, date1904)
}

/// `n`, which is finite, written by a `format` that has been read.
pub fn write_number(n: f64, format: &NumberFormat, date1904: bool) -> Result<String, FormatError> {
    let by = Writing {
        dates: date_system(date1904),
        general: General::Shortest,
    };
    let written = format.write(n, &by).ok_or_else(|| no_date(n))?;
    Ok(written.text)
}

/// A serial number as `YYYY-MM-DD`; a serial that is no date answers why.
pub fn iso_date(serial: f64, date1904: bool) -> Result<String, FormatError> {
    let (y, m, d) = date_of(serial, date_system(date1904)).ok_or_else(|| no_date(serial))?;
    Ok(format!("{y:04}-{m:02}-{d:02}"))
}

fn date_system(date1904: bool) -> DateSystem {
    if date1904 {
        DateSystem::From1904
    } else {
        DateSystem::From1900
    }
}

fn no_date(serial: f64) -> FormatError {
    FormatError(format!(
        "{serial} is not a date: a date is a serial number from 0 to {MAX_SERIAL}"
    ))
}

/// The serial number of an ISO 8601 date and time (`2024-03-15`, `2024-03-15T10:30:00`), as
/// a workbook's `t="d"` cell writes it.
pub fn serial_of_iso(text: &str, date1904: bool) -> Option<f64> {
    let (date, time) = text.split_once('T').unwrap_or((text, ""));
    let mut parts = date.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some()
        || !(1..=9999).contains(&y)
        || !(1..=12).contains(&m)
        || !(1..=31).contains(&d)
    {
        return None;
    }
    let days = days_from_civil(y, m, d);
    let serial = if date1904 {
        days - days_from_civil(1904, 1, 1)
    } else if days < days_from_civil(1900, 3, 1) {
        days - days_from_civil(1899, 12, 31)
    } else {
        days - days_from_civil(1899, 12, 30)
    };
    let mut fraction = 0.0;
    if !time.is_empty() {
        let time = time.trim_end_matches('Z');
        let mut t = time.split(':');
        let h: f64 = t.next()?.parse().ok()?;
        let min: f64 = t.next().unwrap_or("0").parse().ok()?;
        let s: f64 = t.next().unwrap_or("0").parse().ok()?;
        if !((0.0..24.0).contains(&h) && (0.0..60.0).contains(&min) && (0.0..61.0).contains(&s)) {
            return None;
        }
        fraction = (h * 3600.0 + min * 60.0 + s) / 86_400.0;
    }
    let serial = serial as f64 + fraction;
    (0.0..MAX_SERIAL + 1.0).contains(&serial).then_some(serial)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(n: f64, format: &str) -> String {
        format_number(n, format, false).unwrap()
    }

    #[test]
    fn digits_thousands_and_literals() {
        assert_eq!(f(1234567.0, "#,##0"), "1,234,567");
        assert_eq!(f(1234.5, "#,##0.00"), "1,234.50");
        assert_eq!(f(12.0, "#,##0억"), "12억");
        assert_eq!(f(12.0, "#,##0\"건\""), "12건");
        assert_eq!(f(0.5, "#.##"), ".5");
        assert_eq!(f(12.0, "0.#"), "12.");
        assert_eq!(f(3.0, "000"), "003");
        assert_eq!(f(0.0, "#,##0"), "0");
        assert_eq!(f(1234567.0, "#,##0,"), "1,235");
        assert_eq!(f(1.5, "General"), "1.5");
    }

    #[test]
    fn rounding_is_half_away_from_zero_on_the_shortest_decimal() {
        // 2.675 is 2.67499999999999982236431605997495353221893310546875 as an f64; its
        // shortest decimal is 2.675, which rounds up as Excel shows it.
        assert_eq!(f(2.675, "0.00"), "2.68");
        assert_eq!(f(0.5, "0"), "1");
        assert_eq!(f(-0.5, "0"), "-1");
        assert_eq!(f(9.995, "0.00"), "10.00");
        assert_eq!(f(999.5, "#,##0"), "1,000");
    }

    #[test]
    fn a_percent_moves_the_point_and_a_negative_section_writes_its_own_sign() {
        assert_eq!(f(0.125, "0%"), "13%");
        assert_eq!(f(0.1234, "0.0%"), "12.3%");
        assert_eq!(f(1.005, "0.0%"), "100.5%");
        assert_eq!(f(-3.0, "0;(0)"), "(3)");
        assert_eq!(f(-3.0, "0"), "-3");
        assert_eq!(f(0.0, "0;-0;\"없음\""), "없음");
    }

    #[test]
    fn a_format_excel_does_not_read_is_refused() {
        assert_eq!(f(1234.5, "0.00E+00"), "1.23E+03");
        assert_eq!(f(1.5, "# ?/?"), "1 1/2");
        assert_eq!(f(1.0, "[Red]0"), "1");
        assert_eq!(f(1.5, "@"), "1.5");
        assert_eq!(f(-3.0, "#,##0_);(#,##0)"), "(3)");
        for refused in ["0\"x", "0;0;0;0;0", "0.0\\", "[Orange]0", "0%%", "0 yyyy"] {
            assert!(format_number(1.0, refused, false).is_err(), "{refused}");
        }
    }

    #[test]
    fn letters_beside_places_are_text_where_they_name_no_date() {
        assert_eq!(f(12.0, "0kg"), "12kg");
        assert_eq!(f(2.5, "0.0 GB"), "2.5 GB");
        assert_eq!(f(3.0, "0 people"), "3 people");
        assert_eq!(f(1234.0, "0.0E+0 bn"), "1.2E+3 bn");
        assert!(!is_date_format("0kg"));
    }

    #[test]
    fn dates_count_from_1900_with_its_day_60_or_from_1904() {
        let iso = |n, d1904| iso_date(n, d1904).unwrap();
        assert_eq!(iso(1.0, false), "1900-01-01");
        assert_eq!(iso(59.0, false), "1900-02-28");
        assert_eq!(iso(60.0, false), "1900-02-29");
        assert_eq!(iso(61.0, false), "1900-03-01");
        assert_eq!(iso(45366.0, false), "2024-03-15");
        assert_eq!(iso(0.0, true), "1904-01-01");
        assert_eq!(iso(43904.0, true), "2024-03-15");
        assert_eq!(iso(MAX_SERIAL, false), "9999-12-31");
        assert_eq!(serial_of_iso("2024-03-15", false), Some(45366.0));
        assert_eq!(serial_of_iso("1900-01-01", false), Some(1.0));
        assert_eq!(serial_of_iso("1900-03-01", false), Some(61.0));
        assert_eq!(serial_of_iso("2024-03-15T12:00:00", false), Some(45366.5));
    }

    #[test]
    fn a_serial_outside_the_dates_excel_writes_is_refused_without_overflow() {
        for serial in [
            f64::NAN,
            f64::INFINITY,
            -1.0,
            1e300,
            -1e300,
            MAX_SERIAL + 1.0,
        ] {
            assert!(iso_date(serial, false).is_err(), "{serial}");
            assert!(iso_date(serial, true).is_err(), "{serial}");
            assert!(
                format_number(serial, "yyyy-mm-dd", false).is_err(),
                "{serial}"
            );
        }
        assert_eq!(serial_of_iso("10000-01-01", false), None);
        assert_eq!(serial_of_iso("0000-01-01", false), None);
        assert_eq!(serial_of_iso("-9223372036854775808-01-01", false), None);
        assert_eq!(serial_of_iso("2024-01-01T1e300:00:00", false), None);
        assert_eq!(serial_of_iso("1899-12-30", false), None);
    }

    #[test]
    fn date_tokens_write_the_date_and_m_after_h_is_minutes() {
        let serial = 45366.0 + (9.0 * 3600.0 + 5.0 * 60.0 + 7.0) / 86_400.0;
        assert_eq!(f(serial, "yyyy-mm-dd"), "2024-03-15");
        assert_eq!(f(serial, "yy.m.d"), "24.3.15");
        assert_eq!(f(serial, "yyyy\"년\" m\"월\" d\"일\""), "2024년 3월 15일");
        assert_eq!(f(serial, "hh:mm:ss"), "09:05:07");
        assert_eq!(f(serial, "h:mm"), "9:05");
        assert!(is_date_format("yyyy-mm-dd"));
        assert!(!is_date_format("#,##0"));
        assert!(!is_date_format("\"d\"0"));
        assert_eq!(f(serial, "mmmm d, h:mm AM/PM"), "March 15, 9:05 AM");
        assert_eq!(f(1.5, "[h]:mm"), "36:00");
        assert!(is_date_format("[$-412]yyyy\"년\" m\"월\""));
        assert!(is_date_style(14, None) && is_date_style(200, Some("mmmm")));
        assert!(!is_date_style(3, None) && !is_date_style(200, Some("0.0")));
    }
}
