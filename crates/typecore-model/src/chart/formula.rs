//! Cell references in a chart's formulas (`Sheet1!$B$2:$B$5`), read into the sheet they
//! name and the corners of their range.

/// `A` → 0, `AA` → 26.
fn column_index(letters: &str) -> Option<u32> {
    let mut n: u32 = 0;
    for c in letters.chars() {
        if !c.is_ascii_uppercase() {
            return None;
        }
        n = n
            .checked_mul(26)?
            .checked_add(u32::from(c as u8 - b'A') + 1)?;
    }
    n.checked_sub(1)
}

/// `$B$2` → (row 1, column 1).
pub fn cell(reference: &str) -> Option<(u32, u32)> {
    let r = reference.replace('$', "");
    let split = r.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = r.split_at(split);
    let row: u32 = digits.parse().ok()?;
    Some((row.checked_sub(1)?, column_index(letters)?))
}

/// A sheet's name and the first and last cell of a range, as zero-based (row, column).
pub type Range = (String, (u32, u32), (u32, u32));

/// `Sheet1!$B$2:$B$5` or `'My sheet'!$A$1` → the sheet's name and the range's corners.
pub fn formula_range(formula: &str) -> Option<Range> {
    let (sheet, range) = formula.trim().rsplit_once('!')?;
    let sheet = match sheet.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        Some(quoted) => quoted.replace("''", "'"),
        None => sheet.to_string(),
    };
    let (start, end) = match range.split_once(':') {
        Some((a, b)) => (cell(a)?, cell(b)?),
        None => {
            let c = cell(range)?;
            (c, c)
        }
    };
    Some((sheet, start, end))
}

/// The areas of a formula naming one range or a parenthesised list of them
/// (`(Sheet1!$A$1,Sheet1!$A$3:$A$4)`); `None` when any area is not a cell range (a defined
/// name, a constant).
pub fn formula_areas(formula: &str) -> Option<Vec<Range>> {
    let f = formula.trim();
    let f = f
        .strip_prefix('(')
        .and_then(|f| f.strip_suffix(')'))
        .unwrap_or(f);
    let mut areas = Vec::new();
    let mut quoted = false;
    let mut start = 0;
    for (i, c) in f.char_indices() {
        match c {
            '\'' => quoted = !quoted,
            ',' if !quoted => {
                areas.push(formula_range(&f[start..i])?);
                start = i + 1;
            }
            _ => {}
        }
    }
    areas.push(formula_range(&f[start..])?);
    Some(areas)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_name_sheets_and_ranges() {
        assert_eq!(
            formula_range("Sheet1!$B$2:$B$5"),
            Some(("Sheet1".into(), (1, 1), (4, 1)))
        );
        assert_eq!(
            formula_range("'My ''data'''!$A$1"),
            Some(("My 'data'".into(), (0, 0), (0, 0)))
        );
        assert_eq!(
            formula_range("Sheet1!$AA$10"),
            Some(("Sheet1".into(), (9, 26), (9, 26)))
        );
    }

    #[test]
    fn a_list_of_areas_is_read_area_by_area() {
        assert_eq!(
            formula_areas("('a, b'!$A$1,Sheet1!$A$3:$A$4)"),
            Some(vec![
                ("a, b".into(), (0, 0), (0, 0)),
                ("Sheet1".into(), (2, 0), (3, 0)),
            ])
        );
        assert_eq!(
            formula_areas("Sheet1!$B$2"),
            Some(vec![("Sheet1".into(), (1, 1), (1, 1))])
        );
        assert_eq!(formula_areas("SalesTotal"), None);
    }
}
