//! The rows `sg batch` reads: a range of a CSV or TSV file or of a sheet of an Excel workbook
//! (`.xlsx`, `.xlsm`), as cells. A workbook cell is its stored value; formulas are not
//! calculated.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use zip::ZipArchive;

/// Excel's limits: rows and columns of a sheet.
const MAX_ROWS: usize = 1_048_576;
const MAX_COLUMNS: usize = 16_384;
/// The most cells one read holds.
const MAX_CELLS: usize = 4_000_000;
/// The most bytes one part of a workbook inflates to.
const MAX_PART_BYTES: u64 = 256 << 20;

/// One cell of a data file.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Empty,
    Text(String),
    Number(f64),
    Bool(bool),
    /// A date (`yyyy-mm-dd`) a workbook cell with a date format holds.
    Date(String),
    /// An Excel error value (`#DIV/0!`).
    Error(String),
}

impl Cell {
    /// The cell as the text a file name or a text variable takes: a number in its shortest
    /// decimal form, a date as `yyyy-mm-dd`.
    pub fn text(&self) -> String {
        match self {
            Cell::Empty => String::new(),
            Cell::Text(s) | Cell::Date(s) | Cell::Error(s) => s.clone(),
            Cell::Number(n) => format!("{n}"),
            Cell::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
        }
    }

    fn is_empty(&self) -> bool {
        match self {
            Cell::Empty => true,
            Cell::Text(s) => s.is_empty(),
            _ => false,
        }
    }
}

/// One data row: its number in the file (from 1) and its cells, one per column of the range.
#[derive(Debug, Clone, PartialEq)]
pub struct DataRow {
    pub number: usize,
    pub cells: Vec<Cell>,
}

/// The rows of a range: the column names of its first row and the rows under them.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub header: Vec<String>,
    pub rows: Vec<DataRow>,
    /// The number of the row directly under a cell range when it holds a value; none for a
    /// range that is a whole sheet, a table or a name, or has nothing under it.
    pub below: Option<usize>,
}

/// Why a range could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetError(pub String);

fn fail<T>(message: impl Into<String>) -> Result<T, SheetError> {
    Err(SheetError(message.into()))
}

/// A cell range: rows and columns from 0, the end included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Area {
    top: usize,
    left: usize,
    bottom: usize,
    right: usize,
}

fn column_index(letters: &str) -> Option<usize> {
    if letters.is_empty() || letters.len() > 3 {
        return None;
    }
    letters.bytes().try_fold(0usize, |acc, b| {
        b.is_ascii_alphabetic()
            .then(|| acc * 26 + usize::from(b.to_ascii_uppercase() - b'A') + 1)
    })
}

/// A cell reference (`B3`, `$B$3`) as row and column from 0.
fn cell_ref(text: &str) -> Option<(usize, usize)> {
    let text = text.replace('$', "");
    let split = text.find(|c: char| c.is_ascii_digit())?;
    let column = column_index(&text[..split])?;
    let row: usize = text[split..].parse().ok()?;
    (1..=MAX_ROWS).contains(&row).then_some(())?;
    (column <= MAX_COLUMNS).then_some((row - 1, column - 1))
}

fn area_of(text: &str) -> Option<Area> {
    let (a, b) = text.split_once(':').unwrap_or((text, text));
    let (top, left) = cell_ref(a)?;
    let (bottom, right) = cell_ref(b)?;
    (top <= bottom && left <= right).then_some(Area {
        top,
        left,
        bottom,
        right,
    })
}

/// A range's reference split into its sheet name (quotes removed) and the rest.
fn split_sheet(reference: &str) -> (Option<String>, &str) {
    match reference.rfind('!') {
        Some(at) => {
            let name = reference[..at].trim();
            let name = name
                .strip_prefix('\'')
                .and_then(|n| n.strip_suffix('\''))
                .map_or(name.to_string(), |n| n.replace("''", "'"));
            (Some(name), &reference[at + 1..])
        }
        None => (None, reference),
    }
}

/// The table the range `reference` names in the file `path` (`bytes`).
pub fn read_table(path: &str, bytes: &[u8], reference: Option<&str>) -> Result<Table, SheetError> {
    let lower = path.to_lowercase();
    if lower.ends_with(".csv") || lower.ends_with(".tsv") {
        let delimiter = if lower.ends_with(".tsv") { '\t' } else { ',' };
        let text = decode_text(bytes)?;
        return table_of(csv_cells(&text, delimiter)?, reference, false);
    }
    if lower.ends_with(".xlsx") || lower.ends_with(".xlsm") {
        return Workbook::open(bytes)?.table(reference);
    }
    fail(format!(
        "`{path}` is not a CSV, TSV or Excel workbook (.xlsx, .xlsm); save it as one of them"
    ))
}

/// A text file's characters: UTF-8 or UTF-16 by its byte order mark, UTF-8 without one.
/// The encoding is never guessed.
fn decode_text(bytes: &[u8]) -> Result<String, SheetError> {
    let utf16 = |rest: &[u8], big: bool| -> Result<String, SheetError> {
        let (pairs, odd) = rest.as_chunks::<2>();
        if !odd.is_empty() {
            return fail("the file is not valid UTF-16");
        }
        let units: Vec<u16> = pairs
            .iter()
            .map(|pair| {
                if big {
                    u16::from_be_bytes(*pair)
                } else {
                    u16::from_le_bytes(*pair)
                }
            })
            .collect();
        String::from_utf16(&units).map_err(|_| SheetError("the file is not valid UTF-16".into()))
    };
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8(rest.to_vec()),
        [0xFF, 0xFE, rest @ ..] => return utf16(rest, false),
        [0xFE, 0xFF, rest @ ..] => return utf16(rest, true),
        all => String::from_utf8(all.to_vec()),
    }
    .or_else(|_| fail("the file is not UTF-8 and has no byte order mark; save it as UTF-8"))
}

/// The cells of CSV text (RFC 4180: quoted fields, doubled quotes, line breaks inside quotes).
fn csv_cells(text: &str, delimiter: char) -> Result<BTreeMap<(usize, usize), Cell>, SheetError> {
    let mut cells = BTreeMap::new();
    let (mut row, mut col) = (0usize, 0usize);
    let mut field = String::new();
    let mut quoted = false;
    let mut was_quoted = false;
    let mut chars = text.chars().peekable();
    let flush = |cells: &mut BTreeMap<(usize, usize), Cell>,
                 row: usize,
                 col: usize,
                 field: &mut String,
                 was_quoted: &mut bool|
     -> Result<(), SheetError> {
        if !field.is_empty() || *was_quoted {
            if cells.len() >= MAX_CELLS {
                return fail(format!("the file holds more than {MAX_CELLS} cells"));
            }
            cells.insert((row, col), Cell::Text(std::mem::take(field)));
        }
        *was_quoted = false;
        Ok(())
    };
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' && field.is_empty() {
            quoted = true;
            was_quoted = true;
        } else if c == delimiter {
            flush(&mut cells, row, col, &mut field, &mut was_quoted)?;
            col += 1;
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            flush(&mut cells, row, col, &mut field, &mut was_quoted)?;
            row += 1;
            col = 0;
        } else {
            field.push(c);
        }
    }
    if quoted {
        return fail("a quoted field is not closed");
    }
    flush(&mut cells, row, col, &mut field, &mut was_quoted)?;
    Ok(cells)
}

/// The table `reference` selects among `cells`; `named` is whether the reference was
/// resolved from a name (which fixes the range, so nothing is checked under it).
fn table_of(
    cells: BTreeMap<(usize, usize), Cell>,
    reference: Option<&str>,
    named: bool,
) -> Result<Table, SheetError> {
    let used = cells.keys().fold(None, |acc: Option<Area>, &(r, c)| {
        Some(acc.map_or(
            Area {
                top: r,
                left: c,
                bottom: r,
                right: c,
            },
            |a| Area {
                top: a.top.min(r),
                left: a.left.min(c),
                bottom: a.bottom.max(r),
                right: a.right.max(c),
            },
        ))
    });
    let (area, explicit) = match reference.map(str::trim).filter(|r| !r.is_empty()) {
        None => (used, false),
        Some(text) => match area_of(&text.replace('$', "")) {
            Some(area) => (Some(area), !named),
            None => return fail(format!("`{text}` is not a cell range")),
        },
    };
    let Some(area) = area else {
        return fail("the range holds no cells");
    };
    let cell_at = |r: usize, c: usize| cells.get(&(r, c)).cloned().unwrap_or(Cell::Empty);
    let header: Vec<String> = (area.left..=area.right)
        .map(|c| cell_at(area.top, c).text().trim().to_string())
        .collect();
    if header.iter().all(String::is_empty) {
        return fail("the first row of the range holds no column names");
    }
    // Only the rows that hold a cell are walked: a range may span a million empty rows.
    let width = area.right - area.left + 1;
    let populated: Vec<usize> = {
        let mut rows: Vec<usize> = if area.bottom > area.top {
            cells
                .range((area.top + 1, 0)..=(area.bottom, usize::MAX))
                .map(|(&(r, _), _)| r)
                .collect()
        } else {
            Vec::new()
        };
        rows.dedup();
        rows
    };
    if populated.len().saturating_mul(width) > MAX_CELLS {
        return fail(format!("the range holds more than {MAX_CELLS} cells"));
    }
    let rows = populated
        .into_iter()
        .map(|r| DataRow {
            number: r + 1,
            cells: (area.left..=area.right).map(|c| cell_at(r, c)).collect(),
        })
        .filter(|row| !row.cells.iter().all(Cell::is_empty))
        .collect();
    let below = (explicit
        && cells
            .range((area.bottom + 1, area.left)..=(area.bottom + 1, area.right))
            .any(|(_, cell)| !cell.is_empty()))
    .then_some(area.bottom + 2);
    Ok(Table {
        header,
        rows,
        below,
    })
}

/// An opened workbook: the parts a range needs.
struct Workbook {
    zip: ZipArchive<Cursor<Vec<u8>>>,
    /// Sheet names and part paths, in workbook order.
    sheets: Vec<(String, String)>,
    /// Defined names to their references.
    names: BTreeMap<String, String>,
    date1904: bool,
    shared: Vec<String>,
    /// Per cell format index, whether the format shows a date.
    date_styles: Vec<bool>,
}

fn part(zip: &mut ZipArchive<Cursor<Vec<u8>>>, name: &str) -> Result<Option<String>, SheetError> {
    let Ok(file) = zip.by_name(name) else {
        return Ok(None);
    };
    if file.size() > MAX_PART_BYTES {
        return fail(format!(
            "{name} inflates to more than {MAX_PART_BYTES} bytes"
        ));
    }
    let mut text = String::new();
    file.take(MAX_PART_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| SheetError(format!("{name}: {e}")))?;
    if text.len() as u64 > MAX_PART_BYTES {
        return fail(format!(
            "{name} inflates to more than {MAX_PART_BYTES} bytes"
        ));
    }
    Ok(Some(text))
}

fn xml<'a>(name: &str, text: &'a str) -> Result<roxmltree::Document<'a>, SheetError> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: false,
        ..roxmltree::ParsingOptions::default()
    };
    roxmltree::Document::parse_with_options(text, options)
        .map_err(|e| SheetError(format!("{name}: {e}")))
}

fn attr<'a>(node: roxmltree::Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes()
        .find(|a| a.name() == name)
        .map(|a| a.value())
}

fn descendants<'a, 'b>(
    node: roxmltree::Node<'a, 'b>,
    name: &'static str,
) -> impl Iterator<Item = roxmltree::Node<'a, 'b>> {
    node.descendants()
        .filter(move |n| n.is_element() && n.tag_name().name() == name)
}

/// The text of an `<si>` or `<is>`: its `<t>` runs, phonetic guides left out.
fn rich_text(node: roxmltree::Node<'_, '_>) -> String {
    descendants(node, "t")
        .filter(|t| {
            !t.ancestors()
                .any(|a| a.is_element() && a.tag_name().name() == "rPh")
        })
        .map(|t| t.text().unwrap_or_default())
        .collect()
}

/// Whether a number format shows a date or a time.
fn shows_date(id: u32, code: Option<&str>) -> bool {
    if let Some(code) = code {
        let mut in_quote = false;
        let mut in_bracket = false;
        let mut escaped = false;
        for c in code.chars() {
            match c {
                _ if escaped => escaped = false,
                '\\' | '_' => escaped = true,
                '"' => in_quote = !in_quote,
                '[' if !in_quote => in_bracket = true,
                ']' if !in_quote => in_bracket = false,
                'y' | 'Y' | 'd' | 'D' | 'h' | 'H' | 's' | 'S' if !in_quote && !in_bracket => {
                    return true;
                }
                _ => {}
            }
        }
        return false;
    }
    matches!(id, 14..=22 | 27..=36 | 45..=47 | 50..=58)
}

impl Workbook {
    fn open(bytes: &[u8]) -> Result<Workbook, SheetError> {
        let mut zip = ZipArchive::new(Cursor::new(bytes.to_vec()))
            .map_err(|e| SheetError(format!("not an Excel workbook: {e}")))?;
        let Some(book_text) = part(&mut zip, "xl/workbook.xml")? else {
            return fail("not an Excel workbook: xl/workbook.xml is missing");
        };
        let rels_text = part(&mut zip, "xl/_rels/workbook.xml.rels")?.unwrap_or_default();
        let book = xml("xl/workbook.xml", &book_text)?;
        let targets: BTreeMap<String, String> = if rels_text.is_empty() {
            BTreeMap::new()
        } else {
            let rels = xml("xl/_rels/workbook.xml.rels", &rels_text)?;
            descendants(rels.root_element(), "Relationship")
                .filter_map(|r| Some((attr(r, "Id")?.to_string(), attr(r, "Target")?.to_string())))
                .collect()
        };
        let mut sheets = Vec::new();
        for s in descendants(book.root_element(), "sheet") {
            let (Some(name), Some(id)) = (attr(s, "name"), attr(s, "id")) else {
                continue;
            };
            let Some(target) = targets.get(id) else {
                return fail(format!("sheet `{name}` has no part"));
            };
            let path = match target.strip_prefix('/') {
                Some(absolute) => absolute.to_string(),
                None => format!("xl/{target}"),
            };
            sheets.push((name.to_string(), path));
        }
        let names = descendants(book.root_element(), "definedName")
            .filter_map(|n| Some((attr(n, "name")?.to_string(), n.text()?.trim().to_string())))
            .collect();
        let date1904 = descendants(book.root_element(), "workbookPr")
            .any(|p| matches!(attr(p, "date1904"), Some("1" | "true")));
        let shared = match part(&mut zip, "xl/sharedStrings.xml")? {
            Some(text) => {
                let doc = xml("xl/sharedStrings.xml", &text)?;
                descendants(doc.root_element(), "si")
                    .map(rich_text)
                    .collect()
            }
            None => Vec::new(),
        };
        let date_styles = match part(&mut zip, "xl/styles.xml")? {
            Some(text) => {
                let doc = xml("xl/styles.xml", &text)?;
                let codes: BTreeMap<u32, String> = descendants(doc.root_element(), "numFmt")
                    .filter_map(|n| {
                        Some((
                            attr(n, "numFmtId")?.parse().ok()?,
                            attr(n, "formatCode")?.to_string(),
                        ))
                    })
                    .collect();
                descendants(doc.root_element(), "cellXfs")
                    .flat_map(|x| descendants(x, "xf").collect::<Vec<_>>())
                    .map(|xf| {
                        let id: u32 = attr(xf, "numFmtId")
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(0);
                        shows_date(id, codes.get(&id).map(String::as_str))
                    })
                    .collect()
            }
            None => Vec::new(),
        };
        Ok(Workbook {
            zip,
            sheets,
            names,
            date1904,
            shared,
            date_styles,
        })
    }

    /// The table the reference selects: a cell range, a defined name or a table name, on the
    /// sheet it names or the first one.
    fn table(mut self, reference: Option<&str>) -> Result<Table, SheetError> {
        let reference = reference.map(str::trim).filter(|r| !r.is_empty());
        let mut named = false;
        let mut resolved = reference.map(str::to_string);
        if let Some(text) = reference {
            let (sheet, rest) = split_sheet(text);
            if sheet.is_none() && area_of(&rest.replace('$', "")).is_none() {
                if let Some(target) = self.names.get(rest) {
                    resolved = Some(target.clone());
                    named = true;
                } else if let Some(target) = self.table_reference(rest)? {
                    resolved = Some(target);
                    named = true;
                } else {
                    return fail(format!(
                        "`{rest}` is not a cell range, a defined name or a table of the workbook"
                    ));
                }
            }
        }
        let (sheet, rest) = match &resolved {
            Some(text) => {
                let (sheet, rest) = split_sheet(text);
                (sheet, Some(rest.to_string()))
            }
            None => (None, None),
        };
        let path = match &sheet {
            Some(name) => self
                .sheets
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, p)| p.clone())
                .ok_or_else(|| {
                    let names: Vec<&str> = self.sheets.iter().map(|(n, _)| n.as_str()).collect();
                    SheetError(format!(
                        "the workbook has no sheet `{name}`; its sheets are {}",
                        names.join(", ")
                    ))
                })?,
            None => match self.sheets.first() {
                Some((_, p)) => p.clone(),
                None => return fail("the workbook has no sheet"),
            },
        };
        let cells = self.cells(&path)?;
        table_of(cells, rest.as_deref(), named)
    }

    /// The sheet and range of the table `name`, when the workbook has one.
    fn table_reference(&mut self, name: &str) -> Result<Option<String>, SheetError> {
        for (sheet, path) in self.sheets.clone() {
            let rels_path = match path.rsplit_once('/') {
                Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
                None => continue,
            };
            let Some(rels_text) = part(&mut self.zip, &rels_path)? else {
                continue;
            };
            let rels = xml(&rels_path, &rels_text)?;
            for target in descendants(rels.root_element(), "Relationship")
                .filter(|r| attr(*r, "Type").is_some_and(|t| t.ends_with("/table")))
                .filter_map(|r| attr(r, "Target"))
            {
                let table_path = match target.strip_prefix('/') {
                    Some(absolute) => absolute.to_string(),
                    None => format!("xl/{}", target.trim_start_matches("../")),
                };
                let Some(text) = part(&mut self.zip, &table_path)? else {
                    continue;
                };
                let table = xml(&table_path, &text)?;
                let root = table.root_element();
                if (attr(root, "name") == Some(name) || attr(root, "displayName") == Some(name))
                    && let Some(range) = attr(root, "ref")
                {
                    return Ok(Some(format!("'{}'!{range}", sheet.replace('\'', "''"))));
                }
            }
        }
        Ok(None)
    }

    fn cells(&mut self, path: &str) -> Result<BTreeMap<(usize, usize), Cell>, SheetError> {
        let Some(text) = part(&mut self.zip, path)? else {
            return fail(format!("{path} is missing"));
        };
        let doc = xml(path, &text)?;
        let mut cells = BTreeMap::new();
        let mut row_index = 0usize;
        for row in descendants(doc.root_element(), "row") {
            row_index = match attr(row, "r").and_then(|r| r.parse::<usize>().ok()) {
                Some(r) if r >= 1 => r - 1,
                _ => row_index,
            };
            let mut next_col = 0usize;
            for c in row
                .children()
                .filter(|n| n.is_element() && n.tag_name().name() == "c")
            {
                let (r, col) = match attr(c, "r").and_then(cell_ref) {
                    Some(at) => at,
                    None => (row_index, next_col),
                };
                next_col = col + 1;
                let cell = self.cell(c)?;
                if cell != Cell::Empty {
                    if cells.len() >= MAX_CELLS {
                        return fail(format!("the sheet holds more than {MAX_CELLS} cells"));
                    }
                    cells.insert((r, col), cell);
                }
            }
            row_index += 1;
        }
        Ok(cells)
    }

    fn cell(&self, c: roxmltree::Node<'_, '_>) -> Result<Cell, SheetError> {
        let value = c
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == "v")
            .and_then(|v| v.text());
        let styled_date = attr(c, "s")
            .and_then(|s| s.parse::<usize>().ok())
            .is_some_and(|s| self.date_styles.get(s).copied().unwrap_or(false));
        Ok(match (attr(c, "t").unwrap_or("n"), value) {
            ("inlineStr", _) => {
                let text = c
                    .children()
                    .find(|n| n.is_element() && n.tag_name().name() == "is")
                    .map(rich_text)
                    .unwrap_or_default();
                Cell::Text(text)
            }
            (_, None) => Cell::Empty,
            ("s", Some(v)) => {
                let index: usize = v
                    .trim()
                    .parse()
                    .map_err(|_| SheetError(format!("`{v}` is not a shared string index")))?;
                Cell::Text(
                    self.shared
                        .get(index)
                        .cloned()
                        .ok_or_else(|| SheetError(format!("shared string {index} is missing")))?,
                )
            }
            ("str", Some(v)) => Cell::Text(v.to_string()),
            ("b", Some(v)) => Cell::Bool(v.trim() == "1"),
            ("e", Some(v)) => Cell::Error(v.to_string()),
            ("d", Some(v)) => Cell::Date(v.trim().chars().take(10).collect()),
            (_, Some(v)) => {
                let number: f64 = v
                    .trim()
                    .parse()
                    .map_err(|_| SheetError(format!("`{v}` is not a number")))?;
                if styled_date {
                    match serial_date(number, self.date1904) {
                        Some(date) => Cell::Date(date),
                        None => Cell::Number(number),
                    }
                } else {
                    Cell::Number(number)
                }
            }
        })
    }
}

/// An Excel date serial as `yyyy-mm-dd`.
fn serial_date(serial: f64, date1904: bool) -> Option<String> {
    if !serial.is_finite() || serial < 0.0 {
        return None;
    }
    let days = serial.floor() as i64;
    // Days from 1970-01-01. The 1900 system counts the nonexistent 1900-02-29 as day 60.
    let since_epoch = if date1904 {
        days - 24107
    } else if days < 61 {
        days - 25568
    } else {
        days - 25569
    };
    let (y, m, d) = civil_from_days(since_epoch);
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

/// The proleptic Gregorian date of a day count from 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}
