//! Why a file's glyphs could not be read.

use std::error::Error;
use std::fmt;

/// Why [`crate::read_glyphs`] could not read a file's glyphs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlyphError {
    /// The syntax at `offset` (in the file, or in the decoded stream
    /// being read) is not PDF.
    Syntax {
        /// Byte offset of the failure.
        offset: usize,
        /// What was found or missing there.
        what: String,
    },
    /// A reference names an object the file does not define.
    MissingObject(u32),
    /// The file has no catalog, or its catalog no page tree.
    NoPageTree,
    /// An object that has to be of one kind is of another.
    Malformed {
        /// The object, or the key, that is malformed.
        what: String,
    },
    /// A stream is compressed with a filter this reader does not decode.
    UnsupportedFilter {
        /// The filter's name.
        filter: String,
    },
    /// A Flate stream does not inflate.
    Inflate {
        /// The object number of the stream.
        object: u32,
    },
    /// A composite font is encoded through a CMap other than
    /// `Identity-H` or `Identity-V`, which this reader does not map to
    /// CIDs.
    UnsupportedEncoding {
        /// The font's `BaseFont`.
        font: String,
        /// The encoding it names.
        encoding: String,
    },
    /// Form XObjects nest deeper than the reader follows, which is how a
    /// form that draws itself shows up.
    NestingTooDeep,
}

impl fmt::Display for GlyphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GlyphError::Syntax { offset, what } => {
                write!(f, "PDF syntax at byte {offset}: {what}")
            }
            GlyphError::MissingObject(number) => {
                write!(f, "object {number} is referenced but not defined")
            }
            GlyphError::NoPageTree => write!(f, "the file has no catalog with a page tree"),
            GlyphError::Malformed { what } => write!(f, "malformed {what}"),
            GlyphError::UnsupportedFilter { filter } => {
                write!(f, "stream filter /{filter} is not decoded by this reader")
            }
            GlyphError::Inflate { object } => {
                write!(f, "the Flate stream of object {object} does not inflate")
            }
            GlyphError::UnsupportedEncoding { font, encoding } => write!(
                f,
                "font {font} is encoded through /{encoding}; only Identity-H and Identity-V \
                 composite fonts are read"
            ),
            GlyphError::NestingTooDeep => {
                write!(f, "form XObjects nest deeper than the reader follows")
            }
        }
    }
}

impl Error for GlyphError {}
