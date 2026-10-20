//! The bounds a data file is read within, and a workbook's ZIP read inside them: the
//! package's bounds as `slideglance_pptx`'s `ReadLimits` states them (input bytes judged before
//! the central directory is parsed, end records, entries, the bytes a part and every part
//! inflate to), with the cells every sheet holds together.

use std::fmt;
use std::io::{Cursor, Read};

use zip::ZipArchive;
use zip::read::ZipFile;

/// What reading one data file may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataLimits {
    /// Bytes of the file itself.
    pub input_bytes: u64,
    /// Bytes one part of a workbook inflates to.
    pub part_bytes: u64,
    /// Bytes every part of a workbook read inflates to together.
    pub total_bytes: u64,
    /// End-of-central-directory signatures in the window at the end of a workbook: each is a
    /// directory the archive reader may parse.
    pub end_records: u64,
    /// Entries a workbook's central directory holds.
    pub entries: u64,
    /// Cells every sheet of the file holds together, empty cells of a CSV row included.
    pub cells: u64,
    /// Bytes of the text every cell of the file holds together, each cell counted whole: a
    /// shared string as often as cells name it, inline strings and error values too. A read
    /// writes out at most this much text whatever cells it goes through.
    pub text_bytes: u64,
}

/// [`DataLimits::input_bytes`]'s default: 64 MiB.
pub const INPUT_BYTES: u64 = 64 << 20;
/// [`DataLimits::part_bytes`]'s default: 256 MiB, a sheet of a few million cells.
pub const PART_BYTES: u64 = 256 << 20;
/// [`DataLimits::total_bytes`]'s default: 512 MiB.
pub const TOTAL_BYTES: u64 = 512 << 20;
/// [`DataLimits::end_records`]'s default: 8, as for a package.
pub const END_RECORDS: u64 = 8;
/// [`DataLimits::entries`]'s default: the most entries a ZIP without ZIP64 records holds.
pub const ENTRIES: u64 = 65_535;
/// [`DataLimits::cells`]'s default: 4,000,000.
pub const CELLS: u64 = 4_000_000;
/// [`DataLimits::text_bytes`]'s default: 64 MiB.
pub const TEXT_BYTES: u64 = 64 << 20;

impl Default for DataLimits {
    fn default() -> Self {
        DataLimits {
            input_bytes: INPUT_BYTES,
            part_bytes: PART_BYTES,
            total_bytes: TOTAL_BYTES,
            end_records: END_RECORDS,
            entries: ENTRIES,
            cells: CELLS,
            text_bytes: TEXT_BYTES,
        }
    }
}

/// Which of [`DataLimits`]'s bounds a file passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    InputBytes,
    PartBytes,
    TotalBytes,
    EndRecords,
    Entries,
    Cells,
    TextBytes,
}

/// A file past one of its [`DataLimits`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitExceeded {
    pub limit: Limit,
    /// The workbook part reading stopped at, for the bounds on a part.
    pub part: Option<String>,
    pub bound: u64,
}

impl fmt::Display for LimitExceeded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let part = self.part.as_deref().unwrap_or("");
        let bound = self.bound;
        match self.limit {
            Limit::InputBytes => write!(f, "read limit: the file is larger than {bound} bytes"),
            Limit::PartBytes => write!(
                f,
                "read limit: the workbook part {part} inflates past {bound} bytes"
            ),
            Limit::TotalBytes => write!(
                f,
                "read limit: the workbook inflates past {bound} bytes at the part {part}"
            ),
            Limit::EndRecords => write!(
                f,
                "read limit: the workbook ends in more than {bound} end of central directory records"
            ),
            Limit::Entries => write!(
                f,
                "read limit: the workbook holds more than {bound} entries"
            ),
            Limit::Cells => write!(f, "read limit: the file holds more than {bound} cells"),
            Limit::TextBytes => write!(
                f,
                "read limit: the cells of the file hold more than {bound} bytes of text"
            ),
        }
    }
}

impl std::error::Error for LimitExceeded {}

pub(crate) fn exceeded(limit: Limit, part: Option<&str>, bound: u64) -> LimitExceeded {
    LimitExceeded {
        limit,
        part: part.map(str::to_owned),
        bound,
    }
}

/// Why a workbook's ZIP could not be read.
#[derive(Debug)]
pub(crate) enum UnzipError {
    Zip(String),
    Limit(LimitExceeded),
}

impl From<LimitExceeded> for UnzipError {
    fn from(e: LimitExceeded) -> Self {
        UnzipError::Limit(e)
    }
}

/// The end-of-central-directory signature (APPNOTE 4.3.16).
const EOCD: &[u8; 4] = b"PK\x05\x06";
/// Bytes at the end of a ZIP that hold every end record the archive reader tries.
const EOCD_WINDOW: usize = (1 << 16) + 64;

/// The entries of one workbook read by name, every read counted against one set of limits.
pub(crate) struct Entries<'a> {
    zip: ZipArchive<Cursor<&'a [u8]>>,
    limits: DataLimits,
    /// The bytes inflated so far.
    total: u64,
}

impl<'a> Entries<'a> {
    /// Opens `bytes` within `limits`: a file past the input bound is refused before anything
    /// of it is read, and the end records are counted before the directory is parsed.
    pub(crate) fn open(bytes: &'a [u8], limits: &DataLimits) -> Result<Self, UnzipError> {
        if bytes.len() as u64 > limits.input_bytes {
            return Err(exceeded(Limit::InputBytes, None, limits.input_bytes).into());
        }
        let window = &bytes[bytes.len().saturating_sub(EOCD_WINDOW)..];
        let records = window.windows(EOCD.len()).filter(|w| w == EOCD).count() as u64;
        if records > limits.end_records {
            return Err(exceeded(Limit::EndRecords, None, limits.end_records).into());
        }
        let zip =
            ZipArchive::new(Cursor::new(bytes)).map_err(|e| UnzipError::Zip(e.to_string()))?;
        if zip.len() as u64 > limits.entries {
            return Err(exceeded(Limit::Entries, None, limits.entries).into());
        }
        Ok(Entries {
            zip,
            limits: *limits,
            total: 0,
        })
    }

    /// The bytes of the entry `name`; `None` when the workbook holds no such entry.
    pub(crate) fn get(&mut self, name: &str) -> Result<Option<Vec<u8>>, UnzipError> {
        match self.zip.by_name(name) {
            Ok(mut f) => {
                let left = self.limits.total_bytes.saturating_sub(self.total);
                let (bound, limit, stated) = if left < self.limits.part_bytes {
                    (left, Limit::TotalBytes, self.limits.total_bytes)
                } else {
                    (
                        self.limits.part_bytes,
                        Limit::PartBytes,
                        self.limits.part_bytes,
                    )
                };
                let data = inflate(&mut f, bound)?
                    .ok_or_else(|| UnzipError::Limit(exceeded(limit, Some(name), stated)))?;
                self.total += data.len() as u64;
                Ok(Some(data))
            }
            Err(zip::result::ZipError::FileNotFound) => Ok(None),
            Err(e) => Err(UnzipError::Zip(e.to_string())),
        }
    }
}

/// The inflated bytes of `f`; `None` when they pass `bound`. The header's size is checked
/// first, and the bytes are read through a bound of one past `bound`, so a header that
/// understates the size stops inflating there.
fn inflate<R: Read>(f: &mut ZipFile<'_, R>, bound: u64) -> Result<Option<Vec<u8>>, UnzipError> {
    if f.size() > bound {
        return Ok(None);
    }
    let mut data = Vec::new();
    f.take(bound.saturating_add(1))
        .read_to_end(&mut data)
        .map_err(|e| UnzipError::Zip(e.to_string()))?;
    Ok((data.len() as u64 <= bound).then_some(data))
}

/// The text bytes the cells of one file hold so far, against [`DataLimits::text_bytes`].
pub(crate) struct TextBudget {
    left: u64,
    bound: u64,
}

impl TextBudget {
    pub(crate) fn new(limits: &DataLimits) -> Self {
        TextBudget {
            left: limits.text_bytes,
            bound: limits.text_bytes,
        }
    }

    /// Counts a cell of `len` bytes of text.
    pub(crate) fn take(&mut self, len: usize) -> Result<(), LimitExceeded> {
        self.left = self
            .left
            .checked_sub(len as u64)
            .ok_or_else(|| exceeded(Limit::TextBytes, None, self.bound))?;
        Ok(())
    }
}
