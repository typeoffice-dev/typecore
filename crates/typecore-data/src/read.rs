//! The reads a deck makes of a data file (`docs/design/deck-inputs.md`, 「참조 API」), each
//! answering its value and what it found.
//!
//! A reference that names nothing reads as the text `#REF!`, and a chart value that is not a
//! number as an empty point, so the deck still evaluates; the [`Problem`] the read reports
//! says why.

use serde_json::Value as Json;

use crate::cell::{Area, At, Target, cell_name, column_name, parse_reference};
use crate::format::{format_number, iso_date};
use crate::json;
use crate::{Cell, Data, Sheet, Workbook};

/// A value as a deck receives it.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
}

impl Value {
    pub fn to_json(&self) -> Json {
        match self {
            Value::Null => Json::Null,
            Value::Bool(b) => Json::Bool(*b),
            Value::Number(n) => serde_json::Number::from_f64(*n).map_or(Json::Null, Json::Number),
            Value::Text(t) => Json::String(t.clone()),
        }
    }

    fn text(t: impl Into<String>) -> Self {
        Value::Text(t.into())
    }
}

/// The text a reference that names nothing reads as.
pub const REF: &str = "#REF!";

/// What a read found.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// The sheet, cell, range, defined name or JSON path names nothing, or is not written
    /// as one. `candidates` are the names it could have meant: the sheets, the defined
    /// names, or the keys of the object the path stopped at.
    Reference {
        message: String,
        candidates: Vec<String>,
    },
    /// A column name the range's header row does not hold.
    Column { column: String, header: Vec<String> },
    /// The cell is empty, or its formula stored no value.
    Missing { cell: String },
    /// The cell holds an Excel error value.
    Error { cell: String, error: String },
    /// The value's kind is not what the read gives it to: text among a chart's values.
    Type { cell: String, message: String },
    /// The format is not in the subset a deck writes.
    Format { format: String, message: String },
}

impl Problem {
    pub fn message(&self) -> String {
        match self {
            Problem::Reference { message, .. } => message.clone(),
            Problem::Column { column, header } => format!(
                "the header row has no column {column:?}; it has {}",
                header
                    .iter()
                    .map(|h| format!("{h:?}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Problem::Missing { cell } => {
                format!("{cell} is empty or its formula stored no value")
            }
            Problem::Error { cell, error } => format!("{cell} holds the error value {error}"),
            Problem::Type { cell, message } => format!("{cell}: {message}"),
            Problem::Format { format, message } => format!("format {format:?}: {message}"),
        }
    }
}

/// Where a read went: the sheet and the cells, or the JSON path.
#[derive(Debug, Clone, PartialEq)]
pub enum Located {
    Cells { sheet: String, area: Area },
    Json(String),
}

impl Located {
    /// `실적!B3`, `'분기 실적'!A1:D5`, or the JSON path.
    pub fn text(&self) -> String {
        match self {
            Located::Cells { sheet, area } => {
                format!("{}!{area}", crate::cell::written_sheet(sheet))
            }
            Located::Json(path) => path.clone(),
        }
    }
}

/// A read's value, what it found, and where it went when the reference named something.
#[derive(Debug, Clone, PartialEq)]
pub struct Read<T> {
    pub value: T,
    pub problems: Vec<Problem>,
    pub at: Option<Located>,
}

/// What `cell()` and a row's `text()` take.
#[derive(Debug, Clone, Copy, Default)]
pub struct CellOptions<'a> {
    pub format: Option<&'a str>,
    /// What a number is divided by before it is formatted.
    pub divide: Option<f64>,
}

/// Which edge of a table's range names its series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Header {
    /// The first row names the series, the first column the categories.
    #[default]
    Row,
    /// The first column names the series, the first row the categories.
    Column,
    /// Neither: each column is a series named by its letter, each row a category numbered
    /// as the sheet numbers it.
    None,
}

impl Header {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "row" => Some(Header::Row),
            "column" => Some(Header::Column),
            "none" => Some(Header::None),
            _ => None,
        }
    }
}

/// A chart's data: its category labels and its series, each a name and values.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    pub categories: Vec<Value>,
    pub series: Vec<(Value, Vec<Value>)>,
}

impl Table {
    /// The chart components' `categories` and `series` props.
    pub fn to_json(&self) -> Json {
        serde_json::json!({
            "categories": self.categories.iter().map(Value::to_json).collect::<Vec<_>>(),
            "series": self.series.iter().map(|(name, values)| serde_json::json!({
                "name": name.to_json(),
                "values": values.iter().map(Value::to_json).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })
    }
}

/// One row of `rows()`: its key and the sheet row it stands on.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub key: Value,
    pub row: u32,
}

/// A sheet's cells as a table of values, for a tool that picks the cells to read.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    pub sheet: String,
    pub area: Option<Area>,
    pub rows: Vec<Vec<Value>>,
}

/// The cells one reference may name: `table()`, `rows()` and a row's read go through every
/// cell of their range.
pub const AREA_CELLS: u64 = 100_000;

/// The cells [`Data::grid`] reads at most.
pub const GRID_CELLS: u64 = 10_000;

/// What a row read gives.
#[derive(Debug, Clone, Copy)]
pub enum RowRead<'a> {
    /// `text(column, { format })`: text.
    Text(Option<&'a str>),
    /// `value(column)`: the value as `cell()` gives it.
    Value,
}

fn general(n: f64) -> String {
    format!("{n}")
}

/// A date cell as `YYYY-MM-DD`, or its number where it is no date.
fn date_text(serial: f64, date1904: bool) -> String {
    iso_date(serial, date1904).unwrap_or_else(|_| general(serial))
}

/// A sheet by name, matched as Excel matches it: ignoring ASCII case.
fn sheet_index(book: &Workbook, name: &str) -> Option<usize> {
    book.sheets.iter().position(|s| s.name == name).or_else(|| {
        book.sheets
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(name))
    })
}

fn reference(message: impl Into<String>, candidates: Vec<String>) -> Problem {
    Problem::Reference {
        message: message.into(),
        candidates,
    }
}

impl Workbook {
    /// The sheet and cells `text` names.
    pub fn resolve(&self, text: &str) -> Result<(usize, Area), Problem> {
        let (sheet, area) = self.resolve_in(text, true)?;
        if area.count() > AREA_CELLS {
            return Err(reference(
                format!(
                    "{text:?} is {area}, {} cells; a read takes at most {AREA_CELLS}",
                    area.count()
                ),
                Vec::new(),
            ));
        }
        Ok((sheet, area))
    }

    fn resolve_in(&self, text: &str, names: bool) -> Result<(usize, Area), Problem> {
        let r = parse_reference(text).map_err(|m| reference(m, Vec::new()))?;
        let sheet_names = || self.sheets.iter().map(|s| s.name.clone()).collect();
        let sheet = match &r.sheet {
            Some(name) => Some(sheet_index(self, name).ok_or_else(|| {
                reference(
                    format!("{text:?}: the file has no sheet {name:?}"),
                    sheet_names(),
                )
            })?),
            None => None,
        };
        match r.target {
            Target::Cells(area) => {
                if self.sheets.is_empty() {
                    return Err(reference("the file has no sheet", Vec::new()));
                }
                Ok((sheet.unwrap_or(0), area))
            }
            Target::Name(name) if names => {
                let found = self
                    .names
                    .iter()
                    .filter(|n| n.name.eq_ignore_ascii_case(&name))
                    .find(|n| sheet.is_none() || n.sheet == sheet || n.sheet.is_none())
                    .or_else(|| {
                        let local: Vec<_> = self
                            .names
                            .iter()
                            .filter(|n| n.name.eq_ignore_ascii_case(&name))
                            .collect();
                        (local.len() == 1).then(|| local[0])
                    });
                let Some(defined) = found else {
                    return Err(reference(
                        format!("{text:?}: the file defines no name {name:?}"),
                        self.names.iter().map(|n| n.name.clone()).collect(),
                    ));
                };
                let formula = defined.formula.trim().trim_start_matches('=');
                let (at_sheet, area) = self.resolve_in(formula, false).map_err(|_| {
                    reference(
                        format!(
                            "{text:?}: the name {name:?} stands for {formula:?}, which is not a range of the file"
                        ),
                        Vec::new(),
                    )
                })?;
                let at_sheet = match (
                    parse_reference(formula).ok().and_then(|r| r.sheet),
                    defined.sheet,
                ) {
                    (None, Some(local)) => local,
                    _ => at_sheet,
                };
                Ok((at_sheet, area))
            }
            Target::Name(name) => Err(reference(format!("{name:?} is not a range"), Vec::new())),
        }
    }

    fn located(&self, sheet: usize, area: Area) -> Located {
        Located::Cells {
            sheet: self.sheets[sheet].name.clone(),
            area,
        }
    }
}

/// The value of one cell as `cell()` or a row's `value()` gives it, adding what it finds to
/// `problems`.
fn cell_value(
    book: &Workbook,
    sheet: &Sheet,
    at: At,
    options: CellOptions<'_>,
    problems: &mut Vec<Problem>,
) -> Value {
    let name = cell_name(at);
    let formatted = |n: f64, problems: &mut Vec<Problem>| match options.format {
        Some(f) => match format_number(n, f, book.date1904) {
            Ok(text) => Some(Value::Text(text)),
            Err(e) => {
                problems.push(Problem::Format {
                    format: f.to_string(),
                    message: e.0,
                });
                None
            }
        },
        None => None,
    };
    match sheet.get(at) {
        None | Some(Cell::NoValue) => {
            problems.push(Problem::Missing { cell: name });
            Value::text("")
        }
        Some(Cell::Error(e)) => {
            problems.push(Problem::Error {
                cell: name,
                error: e.clone(),
            });
            Value::Text(e.clone())
        }
        Some(Cell::Number(n)) => {
            let n = options.divide.map_or(*n, |d| n / d);
            formatted(n, problems).unwrap_or(match options.format {
                Some(_) => Value::Text(general(n)),
                None => Value::Number(n),
            })
        }
        Some(Cell::Date(serial)) => formatted(*serial, problems)
            .unwrap_or_else(|| Value::Text(date_text(*serial, book.date1904))),
        Some(Cell::Text(t)) => {
            if options.divide.is_some() {
                problems.push(Problem::Type {
                    cell: name,
                    message: format!("{t:?} is text, which `divide` cannot divide"),
                });
            }
            Value::Text(t.to_string())
        }
        Some(Cell::Bool(b)) => match options.format {
            Some(_) => Value::text(if *b { "TRUE" } else { "FALSE" }),
            None => Value::Bool(*b),
        },
    }
}

/// A value as text.
fn as_text(value: Value) -> Value {
    match value {
        Value::Number(n) => Value::Text(general(n)),
        Value::Bool(b) => Value::text(if b { "TRUE" } else { "FALSE" }),
        Value::Null => Value::text(""),
        text => text,
    }
}

/// A header cell's text: what names a column.
fn header_text(cell: Option<&Cell>, date1904: bool) -> Option<String> {
    match cell? {
        Cell::Text(t) => Some(t.to_string()),
        Cell::Number(n) => Some(general(*n)),
        Cell::Date(s) => Some(date_text(*s, date1904)),
        Cell::Bool(b) => Some(if *b { "TRUE" } else { "FALSE" }.to_string()),
        Cell::Error(e) => Some(e.clone()),
        Cell::NoValue => None,
    }
}

impl Data {
    fn book(&self, what: &str) -> Result<&Workbook, Problem> {
        match self {
            Data::Workbook(b) => Ok(b),
            Data::Json(_) => Err(reference(
                format!(
                    "{what} reads a range of a CSV or a workbook; a JSON file is read by cell(path)"
                ),
                Vec::new(),
            )),
        }
    }

    /// The names of the sheets; none for JSON.
    pub fn sheet_names(&self) -> Vec<String> {
        match self {
            Data::Workbook(b) => b.sheets.iter().map(|s| s.name.clone()).collect(),
            Data::Json(_) => Vec::new(),
        }
    }

    /// The names the workbook defines.
    pub fn defined_names(&self) -> Vec<String> {
        match self {
            Data::Workbook(b) => b.names.iter().map(|n| n.name.clone()).collect(),
            Data::Json(_) => Vec::new(),
        }
    }

    /// `cell(reference, { format, divide })`.
    pub fn cell(&self, reference_text: &str, options: CellOptions<'_>) -> Read<Value> {
        let mut problems = Vec::new();
        let book = match self {
            Data::Json(j) => return json_cell(j, reference_text, options),
            Data::Workbook(b) => b,
        };
        match book.resolve(reference_text) {
            Ok((sheet, area)) if area.is_cell() => {
                let value = cell_value(
                    book,
                    &book.sheets[sheet],
                    area.first,
                    options,
                    &mut problems,
                );
                Read {
                    value,
                    problems,
                    at: Some(book.located(sheet, area)),
                }
            }
            Ok((sheet, area)) => Read {
                value: Value::text(REF),
                problems: vec![reference(
                    format!("{reference_text:?} is the range {area}; cell() reads one cell"),
                    Vec::new(),
                )],
                at: Some(book.located(sheet, area)),
            },
            Err(p) => Read {
                value: Value::text(REF),
                problems: vec![p],
                at: None,
            },
        }
    }

    /// `table(range, { header })`.
    pub fn table(&self, range: &str, header: Header) -> Read<Table> {
        let failed = |p: Problem| Read {
            value: Table::default(),
            problems: vec![p],
            at: None,
        };
        let book = match self.book("table()") {
            Ok(b) => b,
            Err(p) => return failed(p),
        };
        let (index, area) = match book.resolve(range) {
            Ok(r) => r,
            Err(p) => return failed(p),
        };
        let sheet = &book.sheets[index];
        let mut problems = Vec::new();
        let label = |at: At, problems: &mut Vec<Problem>| match sheet.get(at) {
            None | Some(Cell::NoValue) => Value::text(""),
            Some(Cell::Error(e)) => {
                problems.push(Problem::Error {
                    cell: cell_name(at),
                    error: e.clone(),
                });
                Value::Text(e.clone())
            }
            Some(Cell::Number(n)) => Value::Number(*n),
            Some(Cell::Date(s)) => Value::Text(date_text(*s, book.date1904)),
            Some(Cell::Text(t)) => Value::Text(t.to_string()),
            Some(Cell::Bool(b)) => Value::text(if *b { "TRUE" } else { "FALSE" }),
        };
        let point = |at: At, problems: &mut Vec<Problem>| match sheet.get(at) {
            Some(Cell::Number(n)) | Some(Cell::Date(n)) => Value::Number(*n),
            None | Some(Cell::NoValue) => {
                problems.push(Problem::Missing {
                    cell: cell_name(at),
                });
                Value::Null
            }
            Some(Cell::Error(e)) => {
                problems.push(Problem::Error {
                    cell: cell_name(at),
                    error: e.clone(),
                });
                Value::Null
            }
            Some(Cell::Text(t)) => {
                problems.push(Problem::Type {
                    cell: cell_name(at),
                    message: format!("{t:?} is text, and a chart value is a number"),
                });
                Value::Null
            }
            Some(Cell::Bool(_)) => {
                problems.push(Problem::Type {
                    cell: cell_name(at),
                    message: "a truth value is not a chart value, which is a number".into(),
                });
                Value::Null
            }
        };
        let (r0, c0) = area.first;
        let (r1, c1) = area.last;
        let mut table = Table::default();
        match header {
            Header::Row => {
                for r in r0 + 1..=r1 {
                    table.categories.push(label((r, c0), &mut problems));
                }
                for c in c0 + 1..=c1 {
                    let name = label((r0, c), &mut problems);
                    let values = (r0 + 1..=r1)
                        .map(|r| point((r, c), &mut problems))
                        .collect();
                    table.series.push((name, values));
                }
            }
            Header::Column => {
                for c in c0 + 1..=c1 {
                    table.categories.push(label((r0, c), &mut problems));
                }
                for r in r0 + 1..=r1 {
                    let name = label((r, c0), &mut problems);
                    let values = (c0 + 1..=c1)
                        .map(|c| point((r, c), &mut problems))
                        .collect();
                    table.series.push((name, values));
                }
            }
            Header::None => {
                for r in r0..=r1 {
                    table.categories.push(Value::Number(f64::from(r + 1)));
                }
                for c in c0..=c1 {
                    let values = (r0..=r1).map(|r| point((r, c), &mut problems)).collect();
                    table.series.push((Value::Text(column_name(c)), values));
                }
            }
        }
        Read {
            value: table,
            problems,
            at: Some(book.located(index, area)),
        }
    }

    /// The column names of a range's header row, its first row, by column.
    pub fn header(&self, range: &str) -> Result<Vec<(u32, String)>, Problem> {
        let book = self.book("rows()")?;
        let (index, area) = book.resolve(range)?;
        let sheet = &book.sheets[index];
        Ok((area.first.1..=area.last.1)
            .filter_map(|c| {
                header_text(sheet.get((area.first.0, c)), book.date1904).map(|t| (c, t))
            })
            .collect())
    }

    /// `rows(range, { key })`: one row per row of the range after its header row.
    pub fn rows(&self, range: &str, key: Option<&str>) -> Read<Vec<Row>> {
        let failed = |p: Problem| Read {
            value: Vec::new(),
            problems: vec![p],
            at: None,
        };
        let book = match self.book("rows()") {
            Ok(b) => b,
            Err(p) => return failed(p),
        };
        let (index, area) = match book.resolve(range) {
            Ok(r) => r,
            Err(p) => return failed(p),
        };
        let header = match self.header(range) {
            Ok(h) => h,
            Err(p) => return failed(p),
        };
        let sheet = &book.sheets[index];
        let mut problems = Vec::new();
        let key_column = match key {
            Some(k) => match header.iter().find(|(_, h)| h == k) {
                Some((c, _)) => Some(*c),
                None => {
                    problems.push(Problem::Column {
                        column: k.to_string(),
                        header: header.iter().map(|(_, h)| h.clone()).collect(),
                    });
                    None
                }
            },
            None => None,
        };
        let rows = (area.first.0 + 1..=area.last.0)
            .map(|r| Row {
                key: match key_column {
                    Some(c) => match sheet.get((r, c)) {
                        None | Some(Cell::NoValue) => Value::Number(f64::from(r + 1)),
                        Some(_) => {
                            cell_value(book, sheet, (r, c), CellOptions::default(), &mut Vec::new())
                        }
                    },
                    None => Value::Number(f64::from(r + 1)),
                },
                row: r,
            })
            .collect();
        Read {
            value: rows,
            problems,
            at: Some(book.located(index, area)),
        }
    }

    /// A row's `text(column, { format })` or `value(column)`: the cell of `column` in the
    /// `index`th row of `range` after its header row.
    pub fn row_cell(
        &self,
        range: &str,
        index: usize,
        column: &str,
        read: RowRead<'_>,
    ) -> Read<Value> {
        let failed = |p: Problem| Read {
            value: Value::text(REF),
            problems: vec![p],
            at: None,
        };
        let book = match self.book("rows()") {
            Ok(b) => b,
            Err(p) => return failed(p),
        };
        let (sheet_index, area) = match book.resolve(range) {
            Ok(r) => r,
            Err(p) => return failed(p),
        };
        let header = match self.header(range) {
            Ok(h) => h,
            Err(p) => return failed(p),
        };
        let Some((col, _)) = header.iter().find(|(_, h)| h == column) else {
            return failed(Problem::Column {
                column: column.to_string(),
                header: header.into_iter().map(|(_, h)| h).collect(),
            });
        };
        if index >= (area.rows() as usize).saturating_sub(1) {
            return failed(reference(
                format!("{range:?} has no row {index} after its header row"),
                Vec::new(),
            ));
        }
        // Below the range's row count, so within the sheet.
        let row = area.first.0 + 1 + index as u32;
        let at = (row, *col);
        let sheet = &book.sheets[sheet_index];
        let mut problems = Vec::new();
        let value = match read {
            RowRead::Text(format) => as_text(cell_value(
                book,
                sheet,
                at,
                CellOptions {
                    format,
                    divide: None,
                },
                &mut problems,
            )),
            RowRead::Value => cell_value(book, sheet, at, CellOptions::default(), &mut problems),
        };
        Read {
            value,
            problems,
            at: Some(book.located(sheet_index, Area::cell(at))),
        }
    }

    /// A sheet's cells, the first sheet's without a name, within `range` or every cell the
    /// sheet holds, as values (dates as `YYYY-MM-DD`, error values as their text, empty
    /// cells as null). At most [`GRID_CELLS`] cells are read.
    pub fn grid(&self, sheet: Option<&str>, range: Option<&str>) -> Result<Grid, Problem> {
        let book = self.book("a sheet read")?;
        let index = match sheet {
            Some(name) => sheet_index(book, name).ok_or_else(|| {
                reference(
                    format!("the file has no sheet {name:?}"),
                    book.sheets.iter().map(|s| s.name.clone()).collect(),
                )
            })?,
            None if book.sheets.is_empty() => {
                return Err(reference("the file has no sheet", Vec::new()));
            }
            None => 0,
        };
        let s = &book.sheets[index];
        let area = match range {
            Some(r) => match parse_reference(r)
                .map_err(|m| reference(m, Vec::new()))?
                .target
            {
                Target::Cells(a) => Some(a),
                Target::Name(_) => Some(book.resolve(r)?.1),
            },
            None => s.used(),
        };
        let Some(area) = area else {
            return Ok(Grid {
                sheet: s.name.clone(),
                area: None,
                rows: Vec::new(),
            });
        };
        if area.count() > GRID_CELLS {
            return Err(reference(
                format!(
                    "{area} holds {} cells; a sheet read takes at most {GRID_CELLS}",
                    area.count()
                ),
                Vec::new(),
            ));
        }
        let rows = (area.first.0..=area.last.0)
            .map(|r| {
                (area.first.1..=area.last.1)
                    .map(|c| match s.get((r, c)) {
                        None | Some(Cell::NoValue) => Value::Null,
                        Some(_) => {
                            cell_value(book, s, (r, c), CellOptions::default(), &mut Vec::new())
                        }
                    })
                    .collect()
            })
            .collect();
        Ok(Grid {
            sheet: s.name.clone(),
            area: Some(area),
            rows,
        })
    }
}

/// `cell(path, { format, divide })` of a JSON file.
fn json_cell(j: &Json, path: &str, options: CellOptions<'_>) -> Read<Value> {
    match json::at(j, path) {
        Ok(v) => {
            let mut problems = Vec::new();
            let value = match v {
                Json::Null => {
                    problems.push(Problem::Missing {
                        cell: path.to_string(),
                    });
                    Value::text("")
                }
                Json::Bool(b) => Value::Bool(*b),
                Json::Number(n) => {
                    let n = n.as_f64().unwrap_or(f64::NAN);
                    let n = options.divide.map_or(n, |d| n / d);
                    match options.format {
                        Some(f) => match format_number(n, f, false) {
                            Ok(t) => Value::Text(t),
                            Err(e) => {
                                problems.push(Problem::Format {
                                    format: f.to_string(),
                                    message: e.0,
                                });
                                Value::Text(general(n))
                            }
                        },
                        None => Value::Number(n),
                    }
                }
                Json::String(s) => Value::Text(s.clone()),
                Json::Array(_) | Json::Object(_) => {
                    problems.push(Problem::Type {
                        cell: path.to_string(),
                        message: "an object or an array is not one value".into(),
                    });
                    Value::text(REF)
                }
            };
            Read {
                value,
                problems,
                at: Some(Located::Json(path.to_string())),
            }
        }
        Err((message, candidates)) => Read {
            value: Value::text(REF),
            problems: vec![reference(message, candidates)],
            at: None,
        },
    }
}
