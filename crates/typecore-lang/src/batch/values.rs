//! A row's cell as the value of a document variable, and a row's values as a file name.

use typecore_author::edit::{VariableChange, VariableKind, VariableMeta};
use typecore_data::format::{read_format, write_number};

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

/// `value` written in a number format, as the data a deck reads is ([`read_format`]). A format that writes no number is
/// refused: it would give every row the same text.
pub fn format_number(value: f64, format: &str) -> Result<String, String> {
    if !value.is_finite() {
        return Err(format!("`{value}` is not a finite number"));
    }
    let read = read_format(format).map_err(|refused| refused.0)?;
    if !read.writes_value() {
        return Err(format!(
            "the format `{format}` has no 0 or # to write the number in"
        ));
    }
    write_number(value, &read, false).map_err(|refused| refused.0)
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
    fn numbers_are_written_by_a_format() {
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
            (3.0, "0.#", "3."),
            (12.0, "0kg", "12kg"),
            (-1234.0, "_(* #,##0_);_(* (#,##0);_(* \"-\"_)", " (1,234)"),
            (45366.0, "yyyy\"년\" m\"월\"", "2024년 3월"),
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
        for refused in ["\"원\"", "원", "0\"원", "0 yyyy"] {
            assert!(format_number(1.0, refused).is_err(), "{refused}");
        }
        assert!(format_number(f64::NAN, "0").is_err());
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
