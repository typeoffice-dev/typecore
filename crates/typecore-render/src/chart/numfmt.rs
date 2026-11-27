//! The spreadsheet number-format subset chart labels are drawn through.
//!
//! `<c:numFmt @formatCode>` on an axis or on a data label carries a
//! spreadsheet format string. Charts use a narrow slice of that language,
//! and this module implements exactly that slice:
//!
//! - literal text, quoted (`"kg"`) or escaped (`\-`), and any punctuation
//!   or symbol that is not a placeholder (`$`, `₩`, `€`, a space);
//! - the `[$SYMBOL-LOCALE]` currency literal, whose symbol is taken and
//!   whose locale is dropped;
//! - `0` and `#` digit places, in the integer part and after the decimal
//!   point;
//! - `.` as the decimal point;
//! - `,` between digit places as the thousands separator, and after the
//!   last digit place as a divide-by-a-thousand;
//! - `%`, which scales by a hundred and prints itself;
//! - up to three `;`-separated sections, read as positive, negative and
//!   zero.
//!
//! Everything else is **outside the subset** and [`format_number`]
//! returns `None` for it, so the caller draws the plain number instead:
//! scientific notation (`E+`), fractions (`?/?`), the text placeholder
//! (`@`), fill (`*`) and skip-width (`_`), bracketed conditions, colours
//! and locales other than `[$…]`, and every date or time code (`yyyy`,
//! `mm`, `hh`), which is why an unquoted ASCII letter is rejected.

use std::fmt::Write as _;

use slideglance_units::float::det_powi;

/// Format `value` through the spreadsheet format code `code`.
///
/// Returns `None` when `code` is outside the subset described in the
/// module documentation, or when it is `General`, which states no format
/// at all.
pub(crate) fn format_number(code: &str, value: f64) -> Option<String> {
    if code.is_empty() || code.eq_ignore_ascii_case("general") {
        return None;
    }
    if !value.is_finite() {
        return None;
    }
    let sections = split_sections(code)?;
    let (section, magnitude, explicit_sign) = select_section(&sections, value);
    let pattern = parse_section(section)?;
    Some(pattern.render(magnitude, explicit_sign))
}

/// Split a format code into its `;`-separated sections, ignoring the
/// separators inside a quoted literal, an escape or a bracket group.
fn split_sections(code: &str) -> Option<Vec<&str>> {
    let mut sections = Vec::new();
    let mut start = 0usize;
    let mut quoted = false;
    let mut bracketed = false;
    let mut escape = false;
    for (idx, ch) in code.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        match ch {
            '\\' => escape = true,
            '"' => quoted = !quoted,
            '[' if !quoted => bracketed = true,
            ']' if !quoted => bracketed = false,
            ';' if !quoted && !bracketed => {
                sections.push(&code[start..idx]);
                start = idx + ch.len_utf8();
            }
            _ => {}
        }
    }
    sections.push(&code[start..]);
    if sections.len() > 4 {
        return None;
    }
    Some(sections)
}

/// Pick the section that applies to `value`, and say what magnitude the
/// section formats and whether the caller has to write the minus sign.
///
/// A code with one section formats negatives through it and prefixes the
/// sign; a code with two or more gives negatives their own section, which
/// carries whatever sign or parentheses the author wrote.
fn select_section<'a>(sections: &[&'a str], value: f64) -> (&'a str, f64, bool) {
    let positive_or_single = sections.first().copied().unwrap_or("");
    if value < 0.0 {
        if sections.len() >= 2 {
            return (sections[1], -value, false);
        }
        return (positive_or_single, -value, true);
    }
    if value == 0.0 && sections.len() >= 3 {
        return (sections[2], 0.0, false);
    }
    (positive_or_single, value, false)
}

/// One parsed format section.
#[derive(Debug, Clone, Default)]
struct Pattern {
    /// Literal text before the first digit place.
    prefix: String,
    /// Literal text after the last digit place.
    suffix: String,
    /// `0` places in the integer part, which are padded with zeros.
    int_zero_places: usize,
    /// `0` places after the decimal point.
    dec_zero_places: usize,
    /// `0` and `#` places after the decimal point together.
    dec_places: usize,
    /// A `,` stands between two integer digit places.
    grouped: bool,
    /// The section holds at least one digit place.
    has_digits: bool,
    /// How many times the value is multiplied by a hundred.
    percent: u32,
    /// How many times the value is divided by a thousand.
    thousands_scale: u32,
}

impl Pattern {
    /// Draw `magnitude` (always non-negative) through this pattern.
    fn render(&self, magnitude: f64, explicit_sign: bool) -> String {
        if !self.has_digits {
            let mut out = String::new();
            if explicit_sign {
                out.push('-');
            }
            out.push_str(&self.prefix);
            out.push_str(&self.suffix);
            return out;
        }
        let mut scaled = magnitude;
        for _ in 0..self.percent {
            scaled *= 100.0;
        }
        for _ in 0..self.thousands_scale {
            scaled /= 1000.0;
        }
        let factor = det_powi(10.0, i32::try_from(self.dec_places).unwrap_or(i32::MAX));
        // `f64::round` rounds half away from zero, which is what a
        // spreadsheet does and what `{:.N}` (half to even) would not.
        let rounded = (scaled * factor).round() / factor;
        let printed = format!("{:.*}", self.dec_places, rounded);
        let (int_text, dec_text) = match printed.split_once('.') {
            Some((i, d)) => (i.to_string(), d.to_string()),
            None => (printed, String::new()),
        };
        let dec_text = trim_optional_places(&dec_text, self.dec_zero_places);
        let int_text = pad_int(&int_text, self.int_zero_places, dec_text.is_empty());
        let int_text = if self.grouped {
            group_thousands(&int_text)
        } else {
            int_text
        };

        let mut out = String::new();
        if explicit_sign {
            out.push('-');
        }
        out.push_str(&self.prefix);
        out.push_str(&int_text);
        if !dec_text.is_empty() {
            out.push('.');
            out.push_str(&dec_text);
        }
        out.push_str(&self.suffix);
        out
    }
}

/// Drop the trailing decimal digits that sit on a `#` place rather than
/// on a `0` place.
fn trim_optional_places(dec: &str, keep: usize) -> String {
    let mut end = dec.len();
    while end > keep && dec.as_bytes().get(end - 1) == Some(&b'0') {
        end -= 1;
    }
    dec[..end].to_string()
}

/// Pad the integer text to the pattern's `0` places, and drop a lone
/// zero that sits on a `#` place with decimals to its right (`#.##`
/// draws `0.5` as `.5`).
fn pad_int(int_text: &str, zero_places: usize, no_decimals: bool) -> String {
    if int_text == "0" && zero_places == 0 && !no_decimals {
        return String::new();
    }
    if int_text.len() >= zero_places {
        return int_text.to_string();
    }
    let mut out = String::with_capacity(zero_places);
    for _ in int_text.len()..zero_places {
        out.push('0');
    }
    out.push_str(int_text);
    out
}

/// Insert a `,` every three digits from the right.
fn group_thousands(int_text: &str) -> String {
    let digits: Vec<char> = int_text.chars().collect();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.iter().enumerate() {
        let remaining = digits.len() - i;
        if i > 0 && remaining.is_multiple_of(3) {
            out.push(',');
        }
        out.push(*ch);
    }
    out
}

/// Parse one section, or return `None` when it holds a token outside the
/// subset.
#[allow(clippy::too_many_lines)]
fn parse_section(section: &str) -> Option<Pattern> {
    let mut pattern = Pattern::default();
    let mut int_pattern = String::new();
    let mut dec_pattern = String::new();
    let mut in_decimals = false;
    let chars: Vec<char> = section.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        match ch {
            '"' => {
                let mut literal = String::new();
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    literal.push(chars[i]);
                    i += 1;
                }
                if i >= chars.len() {
                    // Unterminated quote: not a code we can trust.
                    return None;
                }
                push_literal(&mut pattern, &literal);
                i += 1;
            }
            '\\' => {
                i += 1;
                if i >= chars.len() {
                    return None;
                }
                push_literal(&mut pattern, &chars[i].to_string());
                i += 1;
            }
            '[' => {
                let close = chars[i..].iter().position(|c| *c == ']')? + i;
                let body: String = chars[(i + 1)..close].iter().collect();
                // `[$₩-412]` is a currency literal; every other bracket
                // group is a condition, a colour or a locale switch, and
                // those are outside the subset.
                let currency = body.strip_prefix('$')?;
                let symbol = currency.split('-').next().unwrap_or("");
                push_literal(&mut pattern, symbol);
                i = close + 1;
            }
            '0' | '#' => {
                pattern.has_digits = true;
                if in_decimals {
                    dec_pattern.push(ch);
                } else {
                    int_pattern.push(ch);
                }
                i += 1;
            }
            '.' => {
                if in_decimals {
                    return None;
                }
                in_decimals = true;
                i += 1;
            }
            ',' => {
                let next_is_place = chars.get(i + 1).is_some_and(|c| *c == '0' || *c == '#');
                if pattern.has_digits && next_is_place && !in_decimals {
                    pattern.grouped = true;
                } else if pattern.has_digits {
                    pattern.thousands_scale += 1;
                } else {
                    push_literal(&mut pattern, ",");
                }
                i += 1;
            }
            '%' => {
                pattern.percent += 1;
                push_literal(&mut pattern, "%");
                i += 1;
            }
            'E' | 'e' | '?' | '/' | '@' | '*' | '_' => return None,
            _ if ch.is_ascii_alphabetic() => return None,
            _ => {
                push_literal(&mut pattern, &ch.to_string());
                i += 1;
            }
        }
    }
    pattern.int_zero_places = int_pattern.chars().filter(|c| *c == '0').count();
    pattern.dec_places = dec_pattern.len();
    pattern.dec_zero_places = dec_pattern.chars().filter(|c| *c == '0').count();
    Some(pattern)
}

/// Append literal text to whichever side of the digit places it falls on.
fn push_literal(pattern: &mut Pattern, text: &str) {
    if pattern.has_digits {
        let _ = write!(pattern.suffix, "{text}");
    } else {
        let _ = write!(pattern.prefix, "{text}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_and_empty_fall_back_to_the_plain_number() {
        assert_eq!(format_number("General", 12.5), None);
        assert_eq!(format_number("", 12.5), None);
    }

    #[test]
    fn integer_places_pad_with_zeros() {
        assert_eq!(format_number("000", 7.0).as_deref(), Some("007"));
        assert_eq!(format_number("0", 7.4).as_deref(), Some("7"));
        assert_eq!(format_number("0", 7.6).as_deref(), Some("8"));
    }

    #[test]
    fn decimal_places_are_kept_on_zero_and_trimmed_on_hash() {
        assert_eq!(format_number("0.00", 1.5).as_deref(), Some("1.50"));
        assert_eq!(format_number("0.##", 1.5).as_deref(), Some("1.5"));
        assert_eq!(format_number("0.##", 1.0).as_deref(), Some("1"));
        assert_eq!(format_number("#.##", 0.5).as_deref(), Some(".5"));
    }

    #[test]
    fn thousands_separator_groups_digits() {
        assert_eq!(
            format_number("#,##0", 1_234_567.0).as_deref(),
            Some("1,234,567")
        );
        assert_eq!(
            format_number("#,##0.0", 1234.56).as_deref(),
            Some("1,234.6")
        );
    }

    #[test]
    fn trailing_comma_divides_by_a_thousand() {
        assert_eq!(format_number("0,", 12_500.0).as_deref(), Some("13"));
        assert_eq!(format_number("0.0,,", 2_500_000.0).as_deref(), Some("2.5"));
    }

    #[test]
    fn percentage_scales_and_prints_its_sign() {
        assert_eq!(format_number("0%", 0.25).as_deref(), Some("25%"));
        assert_eq!(format_number("0.0%", 0.1234).as_deref(), Some("12.3%"));
    }

    #[test]
    fn currency_prefix_and_suffix_are_literal() {
        assert_eq!(format_number("$#,##0", 1500.0).as_deref(), Some("$1,500"));
        assert_eq!(format_number("0\"kg\"", 12.0).as_deref(), Some("12kg"));
        assert_eq!(
            format_number("[$₩-412]#,##0", 1500.0).as_deref(),
            Some("₩1,500")
        );
    }

    /// A locale tag in a format code names the currency symbol and
    /// nothing else: the decimal point is `.` and the thousands
    /// separator `,` under `[$-412]` (ko-KR) and `[$-407]` (de-DE) alike,
    /// and `#,##0.00` prints the same digits and separators whatever
    /// language the chart or its labels name. PowerPoint draws the
    /// separators of the application's own locale, not the document's; this
    /// renderer draws the code's own characters, so a German PowerPoint's
    /// `1.234,50` is not what a German-tagged code prints here.
    #[test]
    fn a_locale_tag_changes_the_symbol_and_not_the_separators() {
        assert_eq!(
            format_number("[$₩-412]#,##0", 1234.5).as_deref(),
            Some("₩1,235")
        );
        assert_eq!(
            format_number("[$€-407]#,##0.00", 1234.5).as_deref(),
            Some("€1,234.50")
        );
        assert_eq!(
            format_number("#,##0.00 [$€-407]", 2345.75).as_deref(),
            Some("2,345.75 €")
        );
        assert_eq!(
            format_number("#,##0.00", 3456.125).as_deref(),
            Some("3,456.13")
        );
    }

    #[test]
    fn negative_takes_its_own_section_or_a_minus_sign() {
        assert_eq!(format_number("0.0", -1.25).as_deref(), Some("-1.3"));
        assert_eq!(format_number("$#,##0", -1500.0).as_deref(), Some("-$1,500"));
        assert_eq!(
            format_number("#,##0;(#,##0)", -1500.0).as_deref(),
            Some("(1,500)")
        );
    }

    #[test]
    fn zero_takes_the_third_section() {
        assert_eq!(
            format_number("0.0;-0.0;\"none\"", 0.0).as_deref(),
            Some("none")
        );
    }

    #[test]
    fn codes_outside_the_subset_return_none() {
        assert_eq!(format_number("0.00E+00", 1234.0), None);
        assert_eq!(format_number("# ?/?", 1.5), None);
        assert_eq!(format_number("yyyy-mm-dd", 45000.0), None);
        assert_eq!(format_number("[Red]0.0", 1.0), None);
        assert_eq!(format_number("@", 1.0), None);
        assert_eq!(format_number("0.0_);(0.0)", 1.0), None);
    }

    #[test]
    fn non_finite_values_fall_back() {
        assert_eq!(format_number("0.0", f64::NAN), None);
        assert_eq!(format_number("0.0", f64::INFINITY), None);
    }

    #[test]
    fn escaped_literal_survives() {
        assert_eq!(format_number("\\-0.0", 12.0).as_deref(), Some("-12.0"));
    }
}
