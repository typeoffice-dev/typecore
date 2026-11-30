//! Cell coordinates and references as a deck writes them: `B3`, `$B$3`, `A1:D5`, `실적!B3`,
//! `'분기 실적'!A1:D5`, and a defined name (`매출_3분기`).

use std::fmt;

/// A cell's place: its row and column, from zero.
pub type At = (u32, u32);

/// The rows a sheet holds at most (Excel's 1,048,576).
pub const MAX_ROWS: u32 = 1 << 20;
/// The columns a sheet holds at most (Excel's 16,384, `XFD`).
pub const MAX_COLUMNS: u32 = 1 << 14;

/// The letters of a column: `A` for 0, `AA` for 26.
pub fn column_name(mut col: u32) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (col % 26) as u8);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// A cell's name: `B3` for (2, 1).
pub fn cell_name((row, col): At) -> String {
    format!("{}{}", column_name(col), row + 1)
}

/// A cell written as `B3` or `$B$3`; `None` for anything else or a cell outside a sheet.
pub fn parse_cell(text: &str) -> Option<At> {
    let text = text.strip_prefix('$').unwrap_or(text);
    let letters = text.bytes().take_while(u8::is_ascii_alphabetic).count();
    if letters == 0 || letters > 3 {
        return None;
    }
    let (letters, rest) = text.split_at(letters);
    let digits = rest.strip_prefix('$').unwrap_or(rest);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) || digits.starts_with('0') {
        return None;
    }
    let mut col: u32 = 0;
    for b in letters.bytes() {
        col = col * 26 + u32::from(b.to_ascii_uppercase() - b'A') + 1;
    }
    let row: u32 = digits.parse().ok()?;
    (col <= MAX_COLUMNS && row <= MAX_ROWS).then(|| (row - 1, col - 1))
}

/// A rectangle of cells, its corners included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub first: At,
    pub last: At,
}

impl Area {
    /// The area between two corners written in either order.
    pub fn new(a: At, b: At) -> Self {
        Area {
            first: (a.0.min(b.0), a.1.min(b.1)),
            last: (a.0.max(b.0), a.1.max(b.1)),
        }
    }

    pub fn cell(at: At) -> Self {
        Area {
            first: at,
            last: at,
        }
    }

    pub fn rows(&self) -> u32 {
        self.last.0 - self.first.0 + 1
    }

    pub fn columns(&self) -> u32 {
        self.last.1 - self.first.1 + 1
    }

    pub fn is_cell(&self) -> bool {
        self.first == self.last
    }

    /// How many cells the area holds.
    pub fn count(&self) -> u64 {
        u64::from(self.rows()) * u64::from(self.columns())
    }
}

impl fmt::Display for Area {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_cell() {
            write!(f, "{}", cell_name(self.first))
        } else {
            write!(f, "{}:{}", cell_name(self.first), cell_name(self.last))
        }
    }
}

/// An area written as `A1`, `A1:D5` or with `$` marks.
pub fn parse_area(text: &str) -> Option<Area> {
    match text.split_once(':') {
        Some((a, b)) => Some(Area::new(parse_cell(a)?, parse_cell(b)?)),
        None => parse_cell(text).map(Area::cell),
    }
}

/// What a reference names inside its sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Cells(Area),
    /// A defined name of the workbook.
    Name(String),
}

/// A reference as written: the sheet it names, if any, and the cells or name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub sheet: Option<String>,
    pub target: Target,
}

/// The `!` that ends a reference's sheet name, outside a quoted name.
fn sheet_end(text: &str) -> Option<usize> {
    let mut quoted = false;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' if quoted && bytes.get(i + 1) == Some(&b'\'') => i += 1,
            b'\'' => quoted = !quoted,
            b'!' if !quoted => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

/// A sheet name as a reference writes it: quoted with its quotes doubled, or bare.
fn sheet_name(written: &str) -> Result<String, String> {
    if let Some(inner) = written
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
    {
        if inner.is_empty() {
            return Err("a quoted sheet name is empty".into());
        }
        return Ok(inner.replace("''", "'"));
    }
    if written.is_empty() {
        return Err("the sheet name before `!` is empty".into());
    }
    if written.contains(['\'', ' ']) {
        return Err(format!(
            "{written}: a sheet name with a space or a quote is written in quotes"
        ));
    }
    Ok(written.to_string())
}

/// Whether `text` can be a defined name: a letter, `_` or `\` first, then letters, digits,
/// `_`, `.` and `\`, and not a cell.
fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_alphabetic() || first == '_' || first == '\\')
        && chars.all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '\\'))
        && parse_cell(text).is_none()
}

/// Reads a reference: an optional sheet and `!`, then an area or a defined name.
pub fn parse_reference(text: &str) -> Result<Reference, String> {
    let text = text.trim();
    let (sheet, rest) = match sheet_end(text) {
        Some(i) => (Some(sheet_name(&text[..i])?), &text[i + 1..]),
        None => (None, text),
    };
    if let Some(area) = parse_area(rest) {
        return Ok(Reference {
            sheet,
            target: Target::Cells(area),
        });
    }
    if is_name(rest) {
        return Ok(Reference {
            sheet,
            target: Target::Name(rest.to_string()),
        });
    }
    Err(format!(
        "{text:?} is not a cell (B3), a range (A1:D5) or a defined name"
    ))
}

/// A sheet name as a reference must write it.
pub fn written_sheet(name: &str) -> String {
    let bare = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && parse_cell(name).is_none();
    if bare {
        name.to_string()
    } else {
        format!("'{}'", name.replace('\'', "''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_and_cells_are_named_like_a_spreadsheet() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(16383), "XFD");
        assert_eq!(parse_cell("B3"), Some((2, 1)));
        assert_eq!(parse_cell("$AA$10"), Some((9, 26)));
        assert_eq!(parse_cell("XFD1048576"), Some((1048575, 16383)));
        assert_eq!(parse_cell("XFE1"), None);
        assert_eq!(parse_cell("A0"), None);
        assert_eq!(parse_cell("A01"), None);
        assert_eq!(cell_name((2, 1)), "B3");
    }

    #[test]
    fn a_reference_names_a_sheet_quoted_or_bare_and_cells_or_a_name() {
        assert_eq!(
            parse_reference("실적!B3").unwrap(),
            Reference {
                sheet: Some("실적".into()),
                target: Target::Cells(Area::cell((2, 1))),
            }
        );
        assert_eq!(
            parse_reference("'분기 실적'!D5:A1").unwrap(),
            Reference {
                sheet: Some("분기 실적".into()),
                target: Target::Cells(Area::new((0, 0), (4, 3))),
            }
        );
        assert_eq!(
            parse_reference("'it''s'!A1").unwrap().sheet.as_deref(),
            Some("it's")
        );
        assert_eq!(
            parse_reference("매출_3분기").unwrap().target,
            Target::Name("매출_3분기".into())
        );
        assert!(parse_reference("A1:").is_err());
        assert!(parse_reference("분기 실적!A1").is_err());
        assert!(parse_reference("!A1").is_err());
        assert_eq!(written_sheet("분기 실적"), "'분기 실적'");
        assert_eq!(written_sheet("실적"), "실적");
    }
}
