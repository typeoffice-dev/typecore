//! The data files a deck reads (`docs/design/deck-inputs.md`, 「데이터 원본」): CSV and TSV
//! files, Excel workbooks (`.xlsx`, `.xlsm`) and JSON, the references a deck writes into them,
//! and the number formats it writes their values with.
//!
//! A file is read once into [`Data`]: a [`Workbook`] of sheets of cells (a CSV is a workbook
//! of one sheet) or a JSON value. The reads a deck makes of it ([`Data::cell`],
//! [`Data::table`], [`Data::rows`] and a row's [`Data::row_cell`]) answer the value and what
//! the read found ([`Problem`]): a reference that names nothing, an empty or error cell, a
//! value of the wrong kind. Every read is a function of the file's bytes and the read's
//! arguments, so the evaluation that gives a deck its values and the check that reports what
//! they found read the same file the same way.
//!
//! Bound: one file within [`DataLimits`]; a workbook's ZIP is read the way a package is
//! (`typecore_package::ReadLimits`), and the cells every sheet holds are counted as read.

pub mod cell;
mod delimited;
pub mod format;
mod json;
mod limits;
pub mod number_format;
mod read;
mod workbook;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

pub use cell::{
    Area, At, Reference, Target, cell_name, column_name, parse_area, parse_cell, parse_reference,
    written_sheet,
};
pub use format::{FormatError, format_number, iso_date, serial_of_iso};
pub use limits::{DataLimits, Limit, LimitExceeded};
pub use read::{
    AREA_CELLS, CellOptions, GRID_CELLS, Grid, Header, Located, Problem, REF, Read, Row, RowRead,
    Table, Value,
};

/// One cell's content as a file holds it.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Number(f64),
    /// A number whose cell format is a date: a serial number in the workbook's date system.
    Date(f64),
    /// Text; the cells naming one shared string hold it once.
    Text(Arc<str>),
    Bool(bool),
    /// An Excel error value: `#DIV/0!`, `#N/A`, `#REF!`.
    Error(String),
    /// A formula with no value stored.
    NoValue,
}

/// One sheet: its name and the cells it holds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sheet {
    pub name: String,
    pub cells: BTreeMap<At, Cell>,
}

impl Sheet {
    pub fn get(&self, at: At) -> Option<&Cell> {
        self.cells.get(&at)
    }

    /// The smallest area holding every cell; `None` for a sheet with none.
    pub fn used(&self) -> Option<Area> {
        let mut cells = self.cells.keys();
        let first = *cells.next()?;
        Some(cells.fold(Area::cell(first), |a, at| {
            Area::new(
                (a.first.0.min(at.0), a.first.1.min(at.1)),
                (a.last.0.max(at.0), a.last.1.max(at.1)),
            )
        }))
    }
}

/// A name a workbook defines for a reference.
#[derive(Debug, Clone, PartialEq)]
pub struct DefinedName {
    pub name: String,
    /// The index of the sheet the name belongs to; `None` for the workbook's own names.
    pub sheet: Option<usize>,
    /// What the name stands for, as written: `실적!$B$3`.
    pub formula: String,
}

/// A workbook's sheets, names and date system. A CSV is a workbook of one sheet named after
/// its file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Workbook {
    pub sheets: Vec<Sheet>,
    pub names: Vec<DefinedName>,
    /// Whether dates count from 1904-01-01 (`workbookPr/@date1904`).
    pub date1904: bool,
}

/// A data file as read.
#[derive(Debug, Clone, PartialEq)]
pub enum Data {
    Workbook(Workbook),
    Json(serde_json::Value),
}

/// What kind of data file a path names, by its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// CSV or TSV, with its field delimiter.
    Delimited(u8),
    Workbook,
    Json,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Delimited(b'\t') => "tsv",
            Kind::Delimited(_) => "csv",
            Kind::Workbook => "xlsx",
            Kind::Json => "json",
        }
    }
}

/// Why a data file could not be read.
#[derive(Debug, Clone, PartialEq)]
pub enum DataError {
    /// A format this crate does not read, or a file that is not what its extension says.
    /// `expected` names what to do instead, where there is something.
    Format {
        message: String,
        expected: Vec<String>,
    },
    /// A CSV that does not decode in the encoding its BOM, its `encoding` option or UTF-8
    /// gives.
    Encoding { message: String },
    /// The file passed a bound of [`DataLimits`].
    Limit(LimitExceeded),
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DataError::Format { message, .. } | DataError::Encoding { message } => {
                write!(f, "{message}")
            }
            DataError::Limit(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for DataError {}

impl DataError {
    pub(crate) fn format(message: impl Into<String>) -> Self {
        DataError::Format {
            message: message.into(),
            expected: Vec::new(),
        }
    }
}

/// The extensions of the files [`read`] reads.
pub const EXTENSIONS: &[&str] = &["csv", "tsv", "xlsx", "xlsm", "json"];

/// The extensions of spreadsheets [`read`] refuses, to be saved as `.xlsx`.
pub const REFUSED: &[&str] = &["xls", "xlsb", "ods"];

fn extension(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Whether `path` names a data file by its extension, read or refused.
pub fn is_data_path(path: &str) -> bool {
    let e = extension(path);
    EXTENSIONS.contains(&e.as_str()) || REFUSED.contains(&e.as_str())
}

/// The kind of data file `path` names.
pub fn kind(path: &str) -> Result<Kind, DataError> {
    match extension(path).as_str() {
        "csv" => Ok(Kind::Delimited(b',')),
        "tsv" => Ok(Kind::Delimited(b'\t')),
        "xlsx" | "xlsm" => Ok(Kind::Workbook),
        "json" => Ok(Kind::Json),
        e if REFUSED.contains(&e) => Err(DataError::Format {
            message: format!("{path}: a .{e} file is not read: a document reads .xlsx workbooks"),
            expected: vec!["save as .xlsx".to_string()],
        }),
        _ => Err(DataError::Format {
            message: format!(
                "{path}: not a data file: a document reads .csv, .tsv, .xlsx, .xlsm and .json"
            ),
            expected: EXTENSIONS.iter().map(|e| format!(".{e}")).collect(),
        }),
    }
}

/// Reads the data file `path` from its bytes within `limits`. `encoding` is a CSV's
/// `encoding` option, which its BOM overrides.
pub fn read(
    path: &str,
    bytes: &[u8],
    encoding: Option<&str>,
    limits: &DataLimits,
) -> Result<Data, DataError> {
    if bytes.len() as u64 > limits.input_bytes {
        return Err(DataError::Limit(limits::exceeded(
            Limit::InputBytes,
            None,
            limits.input_bytes,
        )));
    }
    match kind(path)? {
        Kind::Delimited(delimiter) => {
            delimited::read(path, bytes, delimiter, encoding, limits).map(Data::Workbook)
        }
        Kind::Workbook => workbook::read(bytes, limits).map(Data::Workbook),
        Kind::Json => json::read(bytes).map(Data::Json),
    }
}

/// The name a CSV's one sheet takes: its file name without the extension.
pub fn sheet_of_file(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_string()
}
