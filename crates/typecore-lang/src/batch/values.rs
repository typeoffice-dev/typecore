//! A row's cell as the value of a document variable, and a row's values as a file name.

use typecore_author::edit::{VariableChange, VariableKind, VariableMeta};

use super::sheet::Cell;

/// What a cell becomes in the variable described by `meta`, or why it cannot: the
/// `format` of the column mapping is the display format of a date variable, and the number
/// format a number cell is written in for a text variable.
pub fn convert(
    meta: &VariableMeta,
    cell: &Cell,
    format: Option<&str>,
) -> Result<VariableChange, String> {
    match cell {
        Cell::Empty => return Err("the cell is empty".into()),
        Cell::Text(s) if s.trim().is_empty() => return Err("the cell is empty".into()),
        Cell::Error(e) => return Err(format!("the cell holds the error value {e}")),
        _ => {}
    }
    match meta.kind {
        VariableKind::Text => {
            let text = match (cell, format) {
                (Cell::Number(n), Some(format)) => format_number(*n, format)?,
                (Cell::Date(_), Some(_)) => {
                    return Err(
                        "a date cell goes to a date variable, which takes the format".into(),
                    );
                }
                _ => cell.text(),
            };
            Ok(VariableChange {
                value: Some(serde_json::to_string(&text).map_err(|e| e.to_string())?),
                ..VariableChange::default()
            })
        }
        VariableKind::Number => {
            if format.is_some() {
                return Err(
                    "a number variable holds the number itself: its mapping takes no format".into(),
                );
            }
            let number = match cell {
                Cell::Number(n) => *n,
                Cell::Text(s) => s
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| format!("`{}` is not a number", s.trim()))?,
                other => return Err(format!("`{}` is not a number", other.text())),
            };
            if !number.is_finite() {
                return Err(format!("`{number}` is not a finite number"));
            }
            Ok(VariableChange {
                value: Some(format!("{number}")),
                ..VariableChange::default()
            })
        }
        VariableKind::Date => {
            let date = match cell {
                Cell::Date(d) => parse_date(d)?,
                Cell::Text(s) => parse_date(s)?,
                other => return Err(format!("`{}` is not a date", other.text())),
            };
            let display = match format {
                Some(f) => Some(date_format(f)),
                None if meta.format.is_some() => None,
                None => {
                    return Err(
                        "the variable has no display format and its mapping gives none".into(),
                    );
                }
            };
            Ok(VariableChange {
                date: Some(date),
                format: display,
                ..VariableChange::default()
            })
        }
    }
}

/// An Excel date format as the variables module writes one: `m` and `mm` are the month.
fn date_format(format: &str) -> String {
    format
        .chars()
        .map(|c| if c == 'm' { 'M' } else { c })
        .collect()
}

/// The date `text` writes as `yyyy-mm-dd`: a year of four digits, a month and a day, joined
/// by `-`, `/`, `.` or spaces, with a time after them that is left out.
fn parse_date(text: &str) -> Result<String, String> {
    let bad = || format!("`{}` is not a date (yyyy-mm-dd)", text.trim());
    // A time after the date (`2026-10-18 09:30`) is left out.
    let dated = text.trim().split([':', 'T']).next().unwrap_or_default();
    let dated = if text.contains(':') {
        dated.rsplit_once(' ').map_or(dated, |(date, _)| date)
    } else {
        dated
    };
    let numbers: Vec<&str> = dated
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .collect();
    let [y, m, d] = numbers.as_slice() else {
        return Err(bad());
    };
    let (Ok(year), Ok(month), Ok(day)) = (y.parse::<u32>(), m.parse::<u32>(), d.parse::<u32>())
    else {
        return Err(bad());
    };
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err(bad()),
    };
    if y.len() != 4 || day < 1 || day > days {
        return Err(bad());
    }
    Ok(format!("{year:04}-{month:02}-{day:02}"))
}

/// One piece of an Excel number format.
enum Piece {
    Literal(String),
    Digit(char),
    Comma,
    Point,
    Percent,
}

fn pieces(section: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut chars = section.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                let text: String = chars.by_ref().take_while(|c| *c != '"').collect();
                out.push(Piece::Literal(text));
            }
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push(Piece::Literal(next.to_string()));
                }
            }
            '0' | '#' => out.push(Piece::Digit(c)),
            ',' => out.push(Piece::Comma),
            '.' => out.push(Piece::Point),
            '%' => out.push(Piece::Percent),
            other => out.push(Piece::Literal(other.to_string())),
        }
    }
    out
}

/// The sections of a format, split at the `;` outside quotes.
fn sections(format: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    for c in format.chars() {
        match c {
            ';' if !quoted => out.push(String::new()),
            _ => {
                if c == '"' {
                    quoted = !quoted;
                }
                if let Some(section) = out.last_mut() {
                    section.push(c);
                }
            }
        }
    }
    out
}

/// `digits` (an unsigned decimal) with its point moved `places` to the right.
fn shift_decimal(digits: &str, places: usize) -> String {
    let (int, frac) = digits.split_once('.').unwrap_or((digits, ""));
    let mut frac = frac.to_string();
    while frac.len() < places {
        frac.push('0');
    }
    let (moved, rest) = frac.split_at(places);
    let int = format!("{int}{moved}");
    let int = int.trim_start_matches('0');
    let int = if int.is_empty() { "0" } else { int };
    if rest.is_empty() {
        int.to_string()
    } else {
        format!("{int}.{rest}")
    }
}

/// `digits` (an unsigned decimal) rounded to `places` decimals, half away from zero.
fn round_decimal(digits: &str, places: usize) -> (String, String) {
    let (int, frac) = digits.split_once('.').unwrap_or((digits, ""));
    let mut all: Vec<u8> = int.bytes().chain(frac.bytes()).map(|b| b - b'0').collect();
    let keep = int.len() + places;
    if all.len() > keep {
        let up = all[keep] >= 5;
        all.truncate(keep);
        if up {
            let mut i = keep;
            loop {
                if i == 0 {
                    all.insert(0, 1);
                    break;
                }
                i -= 1;
                if all[i] == 9 {
                    all[i] = 0;
                } else {
                    all[i] += 1;
                    break;
                }
            }
        }
    }
    while all.len() < keep {
        all.push(0);
    }
    let int_len = all.len().saturating_sub(places);
    let text = |d: &[u8]| d.iter().map(|d| char::from(b'0' + d)).collect::<String>();
    let mut frac = text(&all[int_len..]);
    while frac.len() < places {
        frac.push('0');
    }
    (text(&all[..int_len]), frac)
}

/// `value` written in an Excel number format: `0`, `#`, `,` (thousands), `.`, `%`, quoted and
/// escaped text, other characters as they are, and `;` for a negative section. The number is
/// written as its shortest decimal form and rounded there, half away from zero, so the text
/// is the same on every platform.
pub fn format_number(value: f64, format: &str) -> Result<String, String> {
    if !value.is_finite() {
        return Err(format!("`{value}` is not a finite number"));
    }
    let all = sections(format);
    let (section, negative) = if value < 0.0 && all.len() > 1 {
        (all[1].as_str(), false)
    } else {
        (all[0].as_str(), value < 0.0)
    };
    let pieces = pieces(section);
    let is_number = |p: &Piece| matches!(p, Piece::Digit(_) | Piece::Comma | Piece::Point);
    let Some(first) = pieces.iter().position(is_number) else {
        return Err(format!(
            "the format `{format}` has no 0 or # to write the number in"
        ));
    };
    let last = pieces.iter().rposition(is_number).unwrap_or(first);
    let point = pieces[first..=last]
        .iter()
        .position(|p| matches!(p, Piece::Point));
    let region = &pieces[first..=last];
    let (int_part, frac_part) = match point {
        Some(at) => (&region[..at], &region[at + 1..]),
        None => (region, &region[..0]),
    };
    let thousands = int_part.iter().any(|p| matches!(p, Piece::Comma));
    let min_int = int_part
        .iter()
        .filter(|p| matches!(p, Piece::Digit('0')))
        .count();
    let frac_digits: Vec<char> = frac_part
        .iter()
        .filter_map(|p| match p {
            Piece::Digit(c) => Some(*c),
            _ => None,
        })
        .collect();
    let percent = pieces
        .iter()
        .filter(|p| matches!(p, Piece::Percent))
        .count();
    let mut digits = format!("{}", value.abs());
    for _ in 0..percent {
        digits = shift_decimal(&digits, 2);
    }
    let (mut int, mut frac) = round_decimal(&digits, frac_digits.len());
    let keep = frac_digits
        .iter()
        .rposition(|c| *c == '0')
        .map_or(0, |at| at + 1);
    while frac.len() > keep && frac.ends_with('0') {
        frac.pop();
    }
    int = int.trim_start_matches('0').to_string();
    while int.len() < min_int {
        int.insert(0, '0');
    }
    if thousands {
        let mut grouped = String::new();
        for (i, c) in int.chars().enumerate() {
            if i > 0 && (int.len() - i) % 3 == 0 {
                grouped.push(',');
            }
            grouped.push(c);
        }
        int = grouped;
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    for (i, piece) in pieces.iter().enumerate() {
        if i == first {
            out.push_str(&int);
            if !frac.is_empty() {
                out.push('.');
                out.push_str(&frac);
            }
        }
        match piece {
            Piece::Literal(text) if i < first || i > last => out.push_str(text),
            Piece::Percent => out.push('%'),
            _ => {}
        }
    }
    Ok(out)
}

/// Characters a file name cannot hold on a common file system.
fn unsafe_in_name(c: char) -> bool {
    c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
}

/// The `{name}` placeholders of a file name template, in order.
pub fn placeholders(template: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            return Err("a `{` is not closed".into());
        };
        let name = &rest[open + 1..open + close];
        if name.is_empty() || name.contains('{') {
            return Err("a `{}` names no column".into());
        }
        out.push(name.to_string());
        rest = &rest[open + close + 1..];
    }
    if rest.contains('}') {
        return Err("a `}` has no `{`".into());
    }
    Ok(out)
}

/// `template` with each `{name}` replaced by what `value` gives for it, and each character a
/// file name cannot hold replaced by `_`.
pub fn file_name(template: &str, value: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let close = rest[open..].find('}').map_or(rest.len(), |c| open + c);
        out.push_str(&value(&rest[open + 1..close]));
        rest = rest.get(close + 1..).unwrap_or_default();
    }
    out.push_str(rest);
    out.chars()
        .map(|c| if unsafe_in_name(c) { '_' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_in_the_excel_subset() {
        let cases = [
            (1234567.891, "#,##0", "1,234,568"),
            (1234567.891, "#,##0.00", "1,234,567.89"),
            (0.075, "0%", "8%"),
            (0.075, "0.0%", "7.5%"),
            (41.25, "0.0\"억\"", "41.3억"),
            (-3.5, "0.0", "-3.5"),
            (-3.5, "0.0;(0.0)", "(3.5)"),
            (5.0, "000", "005"),
            (2.5, "0.0#", "2.5"),
            (0.5, "#.##", ".5"),
            (999.96, "0.0", "1000.0"),
        ];
        for (value, format, want) in cases {
            assert_eq!(
                format_number(value, format).as_deref(),
                Ok(want),
                "{format}"
            );
        }
        assert!(format_number(1.0, "abc").is_err());
    }

    #[test]
    fn dates_are_read_in_the_common_writings() {
        for text in [
            "2026-10-18",
            "2026/10/18",
            "2026. 10. 18.",
            "2026-10-18 09:30",
        ] {
            assert_eq!(parse_date(text).as_deref(), Ok("2026-10-18"), "{text}");
        }
        assert!(parse_date("2026-02-30").is_err());
        assert!(parse_date("10-18-2026").is_err());
        assert!(parse_date("soon").is_err());
    }

    #[test]
    fn file_names_replace_placeholders_and_unsafe_characters() {
        let name = file_name("{회사명} 제안서 ({변형})", |n| match n {
            "회사명" => "A/B: Co".to_string(),
            _ => "ko".to_string(),
        });
        assert_eq!(name, "A_B_ Co 제안서 (ko)");
        assert_eq!(placeholders("{a}-{b}"), Ok(vec!["a".into(), "b".into()]));
        assert!(placeholders("{a").is_err());
        assert!(placeholders("a}").is_err());
    }
}
