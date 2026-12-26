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

/// The longest font that is decoded, and the longest its three blocks are together before
/// the font is rebuilt from them. A block that repeats itself takes a bit for each repetition
/// and the package it stands in compresses those bits again, so a few kilobytes of a document
/// can state gigabytes of font. The largest fonts with TrueType outlines, which are the ones
/// an application embeds, are some 35 MiB.
const FONT_BYTES: usize = 64 << 20;
/// A font, or a block of one, past [`FONT_BYTES`].
const TOO_LONG: MtxError = MtxError::Malformed("font size");

/// Takes `by` bytes from `room`, what the font being rebuilt may still be written, before they
/// are written. A bit of a block can state a width of `hdmx`, and three a height of `VDMX`, so
/// the blocks' own length does not bound the font's.
fn take(room: &mut usize, by: usize) -> Result<(), MtxError> {
    *room = room.checked_sub(by).ok_or(TOO_LONG)?;
    Ok(())
}

/// The version byte of a MicroType Express 1.0 container.
const VERSION: u8 = 3;

/// The sfnt the MicroType Express container `data` holds.
///
/// # Errors
///
/// [`MtxError`] for data that is not a MicroType Express container or does not decode.
pub fn decode(data: &[u8]) -> Result<Vec<u8>, MtxError> {
    decode_counted(data, &mut 0)
}

/// As [`decode`], `made` growing by every byte decoded and written on the way, also where the
/// container turns out not to decode.
pub(crate) fn decode_counted(data: &[u8], made: &mut u64) -> Result<Vec<u8>, MtxError> {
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
    let mut room = FONT_BYTES;
    let mut block = |data: &[u8]| -> Result<Vec<u8>, MtxError> {
        let block = lzcomp::decode(data, room, made)?;
        room -= block.len();
        Ok(block)
    };
    let rest = block(&data[10..offset2])?;
    let push = block(&data[offset2..offset3])?;
    let code = block(&data[offset3..])?;
    let mut room = FONT_BYTES;
    let font = ctf::rebuild(&rest, &push, &code, &mut room);
    *made += (FONT_BYTES - room) as u64;
    font
}
