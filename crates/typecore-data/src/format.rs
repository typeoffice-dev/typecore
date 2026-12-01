//! Number formats, the subset of Excel's a deck writes (`docs/design/deck-inputs.md`,
//! 「참조 API」): `0`, `#`, `,` (thousands, or a thousand's scale after the last digit), `.`,
//! `%`, quoted or bare literal text (`억`, `"건"`, `\x`), up to four `;` sections (positive,
//! negative, zero, text), `General`, and the date and time tokens `yyyy`, `yy`, `m`, `mm`,
//! `d`, `dd`, `h`, `hh`, `ss`.
//!
//! A number is first written in its shortest decimal form, which reads back as the same
//! `f64` on every platform, and rounded on those digits half away from zero, as Excel rounds:
//! the same number gives the same text everywhere. A percent and a thousand's scale move the
//! decimal point of those digits rather than multiplying.
//!
//! Dates are Excel serial numbers: days since 1899-12-30 in the 1900 date system, with the
//! day 60 that system counts as 1900-02-29 (a day that did not exist), or days since
//! 1904-01-01 in the 1904 system.

/// A format a deck wrote that this subset does not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError(pub String);

/// One piece of a format section.
#[derive(Debug, Clone, PartialEq)]
enum Token {
    Literal(String),
    /// `0`: a digit always written.
    Zero,
    /// `#`: a digit written when it is significant.
    Hash,
    Point,
    Comma,
    Percent,
    /// A date or time token: its letter, lowercase, and how many times it is written.
    Date(char, usize),
    General,
}

/// The `;` sections of a format, quotes and escapes kept.
fn sections(format: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut quoted = false;
    let mut escaped = false;
    for (i, c) in format.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' if !quoted => escaped = true,
            '"' => quoted = !quoted,
            ';' if !quoted => {
                out.push(&format[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&format[start..]);
    out
}

fn tokens(section: &str) -> Result<Vec<Token>, FormatError> {
    let mut out: Vec<Token> = Vec::new();
    let chars: Vec<char> = section.chars().collect();
    let mut i = 0;
    let literal = |out: &mut Vec<Token>, s: &str| match out.last_mut() {
        Some(Token::Literal(l)) => l.push_str(s),
        _ => out.push(Token::Literal(s.to_string())),
    };
    while i < chars.len() {
        let c = chars[i];
        let word: String = chars[i..chars.len().min(i + 7)].iter().collect();
        if word.eq_ignore_ascii_case("general") {
            out.push(Token::General);
            i += 7;
            continue;
        }
        match c {
            '"' => {
                let end = chars[i + 1..]
                    .iter()
                    .position(|c| *c == '"')
                    .ok_or_else(|| FormatError(format!("{section}: a quote is not closed")))?;
                let text: String = chars[i + 1..i + 1 + end].iter().collect();
                literal(&mut out, &text);
                i += end + 2;
                continue;
            }
            '\\' => {
                let next = chars
                    .get(i + 1)
                    .ok_or_else(|| FormatError(format!("{section}: `\\` ends the format")))?;
                literal(&mut out, &next.to_string());
                i += 2;
                continue;
            }
            '0' => out.push(Token::Zero),
            '#' => out.push(Token::Hash),
            '.' => out.push(Token::Point),
            ',' => out.push(Token::Comma),
            '%' => out.push(Token::Percent),
            'y' | 'Y' | 'm' | 'M' | 'd' | 'D' | 'h' | 'H' | 's' | 'S' => {
                let lower = c.to_ascii_lowercase();
                let run = chars[i..]
                    .iter()
                    .take_while(|x| x.to_ascii_lowercase() == lower)
                    .count();
                out.push(Token::Date(lower, run));
                i += run;
                continue;
            }
            'e' | 'E' if matches!(chars.get(i + 1), Some('+' | '-')) => {
                return Err(FormatError(format!(
                    "{section}: scientific notation is not in the formats a document writes"
                )));
            }
            '@' | '*' | '_' | '[' | '?' | '/' => {
                return Err(FormatError(format!(
                    "{section}: `{c}` is not in the formats a document writes (0 # , . % text and date tokens)"
                )));
            }
            other => literal(&mut out, &other.to_string()),
        }
        i += 1;
    }
    Ok(out)
}

/// Whether a format writes a date or a time.
pub fn is_date_format(format: &str) -> bool {
    tokens(sections(format)[0])
        .map(|t| t.iter().any(|t| matches!(t, Token::Date(..))))
        .unwrap_or(false)
}

/// A non-negative number's decimal digits and where its point stands among them.
struct Decimal {
    digits: Vec<u8>,
    /// How many of `digits` stand before the point.
    point: i64,
}

impl Decimal {
    /// The shortest decimal form of `n`, which reads back as the same `f64`.
    fn of(n: f64) -> Self {
        let text = format!("{}", n.abs());
        let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
        let mut digits: Vec<u8> = int.bytes().chain(frac.bytes()).map(|b| b - b'0').collect();
        let mut point = int.len() as i64;
        while digits.len() > 1 && digits[0] == 0 && point > 0 {
            digits.remove(0);
            point -= 1;
        }
        Decimal { digits, point }
    }

    /// Rounded half away from zero to `decimals` digits after the point.
    fn rounded(mut self, decimals: usize) -> Self {
        let keep = self.point + decimals as i64;
        if keep < 0 {
            return Decimal {
                digits: vec![0],
                point: 1,
            };
        }
        let keep = keep as usize;
        if keep < self.digits.len() {
            let up = self.digits[keep] >= 5;
            self.digits.truncate(keep);
            if up {
                let mut i = self.digits.len();
                loop {
                    if i == 0 {
                        self.digits.insert(0, 1);
                        self.point += 1;
                        break;
                    }
                    i -= 1;
                    if self.digits[i] == 9 {
                        self.digits[i] = 0;
                    } else {
                        self.digits[i] += 1;
                        break;
                    }
                }
            }
        }
        self
    }

    /// The integer digits and the first `decimals` digits after the point.
    fn parts(&self, decimals: usize) -> (String, String) {
        let digit = |i: i64| -> char {
            if i >= 0 && (i as usize) < self.digits.len() {
                char::from(b'0' + self.digits[i as usize])
            } else {
                '0'
            }
        };
        let int: String = (0..self.point.max(0)).map(digit).collect();
        let int = int.trim_start_matches('0').to_string();
        let frac: String = (0..decimals as i64)
            .map(|i| digit(self.point + i))
            .collect();
        (int, frac)
    }
}

/// Groups digits by three with commas.
fn grouped(int: &str) -> String {
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The section a value is written with, and whether its minus sign is written by it.
fn section_for(sections: &[&str], n: f64) -> (usize, bool) {
    match sections.len() {
        1 => (0, false),
        2 => {
            if n < 0.0 {
                (1, true)
            } else {
                (0, false)
            }
        }
        _ => {
            if n < 0.0 {
                (1, true)
            } else if n == 0.0 {
                (2, false)
            } else {
                (0, false)
            }
        }
    }
}

/// `n` written by a number section's tokens; `negative` puts a minus sign before it.
fn number_section(tokens: &[Token], n: f64, negative: bool) -> Result<String, FormatError> {
    if tokens.iter().any(|t| matches!(t, Token::General)) {
        let body = general(n.abs());
        let mut out = String::new();
        if negative {
            out.push('-');
        }
        for t in tokens {
            match t {
                Token::Literal(l) => out.push_str(l),
                Token::General => out.push_str(&body),
                _ => {}
            }
        }
        return Ok(out);
    }
    let is_digit = |t: &Token| matches!(t, Token::Zero | Token::Hash | Token::Point);
    let first = tokens.iter().position(is_digit);
    let last = tokens.iter().rposition(is_digit);
    let (prefix, body, suffix) = match (first, last) {
        (Some(f), Some(l)) => (&tokens[..f], &tokens[f..=l], &tokens[l + 1..]),
        _ => (tokens, &tokens[..0], &tokens[..0]),
    };
    let before_point = body
        .iter()
        .position(|t| *t == Token::Point)
        .unwrap_or(body.len());
    let mut int_zeros = 0;
    let mut decimals = 0;
    let mut min_decimals = 0;
    let mut point = false;
    let mut thousands = false;
    let mut trailing_commas = 0usize;
    for (i, t) in body.iter().enumerate() {
        match t {
            Token::Zero | Token::Hash if point => {
                decimals += 1;
                if *t == Token::Zero {
                    min_decimals = decimals;
                }
            }
            Token::Zero => int_zeros += 1,
            Token::Hash => {}
            Token::Point if point => {
                return Err(FormatError("a format has one decimal point".into()));
            }
            Token::Point => point = true,
            Token::Comma
                if i < before_point
                    && body[i + 1..before_point]
                        .iter()
                        .any(|t| matches!(t, Token::Zero | Token::Hash)) =>
            {
                thousands = true;
            }
            Token::Comma => {}
            Token::Percent => {}
            other => {
                return Err(FormatError(format!(
                    "{other:?} between digit placeholders is not in the formats a document writes"
                )));
            }
        }
    }
    // Commas after the last integer placeholder scale the number by a thousand each: before
    // the point, or after the last placeholder when there is no point.
    let after_integer: Vec<&Token> = if point {
        body[..before_point].iter().rev().collect()
    } else {
        suffix.iter().collect()
    };
    for t in after_integer {
        if *t == Token::Comma {
            trailing_commas += 1;
        } else {
            break;
        }
    }
    let percents = tokens.iter().filter(|t| **t == Token::Percent).count() as i64;
    let mut decimal = Decimal::of(n);
    decimal.point += 2 * percents - 3 * trailing_commas as i64;
    let decimal = decimal.rounded(decimals);
    let (mut int, mut frac) = decimal.parts(decimals);
    while frac.len() > min_decimals && frac.ends_with('0') {
        frac.pop();
    }
    if int.len() < int_zeros {
        int = format!("{}{int}", "0".repeat(int_zeros - int.len()));
    }
    if thousands {
        int = grouped(&int);
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    let literal = |out: &mut String, ts: &[Token]| {
        for t in ts {
            match t {
                Token::Literal(l) => out.push_str(l),
                Token::Percent => out.push('%'),
                _ => {}
            }
        }
    };
    literal(&mut out, prefix);
    if !body.is_empty() {
        out.push_str(&int);
        if point {
            out.push('.');
            out.push_str(&frac);
        }
    }
    literal(&mut out, suffix);
    Ok(out)
}

/// A number in Excel's `General` form for a cell: its shortest decimal.
fn general(n: f64) -> String {
    format!("{n}")
}

/// `n` written by `format`. A format with date tokens writes `n` as a date serial in the
/// date system `date1904` names.
pub fn format_number(n: f64, format: &str, date1904: bool) -> Result<String, FormatError> {
    if !n.is_finite() {
        return Err(FormatError(format!("{n} has no written form")));
    }
    let sections = sections(format);
    if sections.len() > 4 {
        return Err(FormatError(format!(
            "{format}: a format has at most four sections"
        )));
    }
    let (index, own_sign) = section_for(&sections, n);
    let section = sections.get(index).copied().unwrap_or(sections[0]);
    let tokens = tokens(section)?;
    if tokens.iter().any(|t| matches!(t, Token::Date(..))) {
        return format_date(n, &tokens, date1904);
    }
    let negative = n < 0.0 && !own_sign;
    number_section(&tokens, n.abs(), negative)
}

// Dates.

/// Days since 1970-01-01 of a civil date (proleptic Gregorian).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(m);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of a day counted from 1970-01-01.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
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

/// The largest serial number a date takes: 9999-12-31 in the 1900 date system, the last day
/// Excel writes.
pub const MAX_SERIAL: f64 = 2_958_465.0;

/// The date and time of a serial number: year, month, day, and seconds into the day,
/// rounded to the nearest second. A serial outside 0 to [`MAX_SERIAL`] (and before its next
/// day) is no date.
fn date_of(serial: f64, date1904: bool) -> Result<(i64, u32, u32, u32), FormatError> {
    if !(serial.is_finite() && (0.0..MAX_SERIAL + 1.0).contains(&serial)) {
        return Err(FormatError(format!(
            "{serial} is not a date: a date is a serial number from 0 to {MAX_SERIAL}"
        )));
    }
    let mut days = serial.floor() as i64;
    let mut seconds = ((serial - serial.floor()) * 86_400.0).round() as u32;
    if seconds >= 86_400 {
        seconds -= 86_400;
        days += 1;
    }
    let (y, m, d) = if date1904 {
        civil_from_days(days + days_from_civil(1904, 1, 1))
    } else if days == 60 {
        (1900, 2, 29)
    } else if days == 0 {
        (1900, 1, 0)
    } else if days < 60 {
        civil_from_days(days + days_from_civil(1899, 12, 31))
    } else {
        civil_from_days(days + days_from_civil(1899, 12, 30))
    };
    Ok((y, m, d, seconds))
}

/// A serial number as `YYYY-MM-DD`; a serial that is no date answers why.
pub fn iso_date(serial: f64, date1904: bool) -> Result<String, FormatError> {
    let (y, m, d, _) = date_of(serial, date1904)?;
    Ok(format!("{y:04}-{m:02}-{d:02}"))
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

fn format_date(serial: f64, tokens: &[Token], date1904: bool) -> Result<String, FormatError> {
    let (y, mo, d, seconds) = date_of(serial, date1904)?;
    let (h, mi, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    let dates: Vec<usize> = tokens
        .iter()
        .enumerate()
        .filter(|(_, t)| matches!(t, Token::Date(..)))
        .map(|(i, _)| i)
        .collect();
    let mut out = String::new();
    for (i, t) in tokens.iter().enumerate() {
        match t {
            Token::Literal(l) => out.push_str(l),
            Token::Zero | Token::Hash => {
                return Err(FormatError(
                    "a digit placeholder in a date format is not in the formats a document writes"
                        .into(),
                ));
            }
            Token::Point => out.push('.'),
            Token::Comma => out.push(','),
            Token::Percent => out.push('%'),
            Token::General => {}
            Token::Date(c, n) => {
                let at = dates.iter().position(|j| *j == i).unwrap_or(0);
                let before = at.checked_sub(1).map(|k| &tokens[dates[k]]);
                let after = dates.get(at + 1).map(|k| &tokens[*k]);
                let text = match (c, n) {
                    ('y', 1 | 2) => format!("{:02}", y.rem_euclid(100)),
                    ('y', _) => format!("{y:04}"),
                    ('m', 1 | 2) => {
                        // `m` after an hour or before a second is minutes.
                        let minutes = matches!(before, Some(Token::Date('h', _)))
                            || matches!(after, Some(Token::Date('s', _)));
                        let v = if minutes { mi } else { mo };
                        if *n == 2 {
                            format!("{v:02}")
                        } else {
                            v.to_string()
                        }
                    }
                    ('d', 1) => d.to_string(),
                    ('d', 2) => format!("{d:02}"),
                    ('h', 1) => h.to_string(),
                    ('h', 2) => format!("{h:02}"),
                    ('s', 1) => s.to_string(),
                    ('s', 2) => format!("{s:02}"),
                    (c, n) => {
                        return Err(FormatError(format!(
                            "`{}` is not in the formats a document writes (yyyy yy m mm d dd h hh ss)",
                            c.to_string().repeat(*n)
                        )));
                    }
                };
                out.push_str(&text);
            }
        }
    }
    Ok(out)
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
    fn a_format_outside_the_subset_is_refused() {
        assert!(format_number(1.0, "0.00E+00", false).is_err());
        assert!(format_number(1.0, "[Red]0", false).is_err());
        assert!(format_number(1.0, "@", false).is_err());
        assert!(format_number(1.0, "0\"x", false).is_err());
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
        assert!(format_number(serial, "mmmm", false).is_err());
    }
}
