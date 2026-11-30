//! MicroType Express: the font compression an Embedded OpenType part uses when its
//! `TTCOMPRESSED` flag is set, decoded back to an sfnt a face parses from.
//!
//! The format is the W3C member submission "MicroType Express (MTX) Font Format"
//! (2008). A container of three blocks, each compressed by LZCOMP (an LZ77 variant over
//! three adaptive Huffman trees, [`lzcomp`]), holds a font in Compact Table Format: the
//! first block is the font's tables with `glyf`, `cvt `, `hdmx` and `VDMX` re-encoded
//! and `loca` left empty, the second the values each glyph's instructions push first,
//! and the third the rest of each glyph's instructions. [`ctf`] rebuilds the sfnt.
//!
//! The decoded font carries the original's outlines, metrics and tables; its glyph
//! instructions push the same values, written with the push instructions [`glyf`]
//! chooses, and its `loca` is always the long format.

mod ahuff;
mod bits;
mod ctf;
mod glyf;
mod lzcomp;
mod reader;
mod tables;

use std::fmt;

/// Why a MicroType Express font could not be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MtxError {
    /// The data ends before what it describes.
    Truncated,
    /// A value the format does not allow, named by where it was read.
    Malformed(&'static str),
}

impl fmt::Display for MtxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => f.write_str("the MicroType Express data ends early"),
            Self::Malformed(what) => write!(f, "malformed MicroType Express data: {what}"),
        }
    }
}

impl std::error::Error for MtxError {}

/// The version byte of a MicroType Express 1.0 container.
const VERSION: u8 = 3;

/// The sfnt the MicroType Express container `data` holds.
///
/// # Errors
///
/// [`MtxError`] for data that is not a MicroType Express container or does not decode.
pub fn decode(data: &[u8]) -> Result<Vec<u8>, MtxError> {
    let header = data.get(..10).ok_or(MtxError::Truncated)?;
    if header[0] != VERSION {
        return Err(MtxError::Malformed("container version"));
    }
    let be24 = |b: &[u8]| (usize::from(b[0]) << 16) | (usize::from(b[1]) << 8) | usize::from(b[2]);
    let offset2 = be24(&header[4..7]);
    let offset3 = be24(&header[7..10]);
    if !(10 <= offset2 && offset2 <= offset3 && offset3 <= data.len()) {
        return Err(MtxError::Malformed("block offsets"));
    }
    let rest = lzcomp::decode(&data[10..offset2])?;
    let push = lzcomp::decode(&data[offset2..offset3])?;
    let code = lzcomp::decode(&data[offset3..])?;
    ctf::rebuild(&rest, &push, &code)
}
