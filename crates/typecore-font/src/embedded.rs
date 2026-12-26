//! A deck's embedded font parts (`p:embeddedFontLst`, `ppt/fonts/*.fntdata`) as the sfnt
//! bytes a face parses from.
//!
//! PowerPoint wraps each face in an Embedded OpenType container: the magic `0x504C` at
//! offset 34, the sfnt after the variable-length header, XOR'd with `0x50` when the
//! header's `XORENCRYPTDATA` flag is set and MicroType Express compressed when its
//! `TTCOMPRESSED` flag is set and the payload does not open with an sfnt tag. A part with
//! no EOT magic is a bare sfnt. A part named for a `{guid}` has its first 32 bytes XOR'd
//! with that GUID read back to front (ECMA-376 Part 2 font obfuscation, the
//! WordprocessingML convention some writers borrow), undone before anything else is
//! read.
//!
//! A MicroType Express payload is decoded by [`crate::mtx`]; one that does not decode is
//! refused with [`EmbeddedFaceError::Compressed`] and the caller reports it. A font that asks
//! for far more than its bytes are worth ([`crate::bounds`]) is refused like one that is
//! damaged.

use std::fmt;

use crate::bounds::within_bounds_counted;
use crate::mtx::{self, MtxError};

const EOT_MAGIC: u16 = 0x504C;
const EOT_OFFSET_FONT_DATA_SIZE: usize = 4;
const EOT_OFFSET_FLAGS: usize = 12;
const EOT_OFFSET_MAGIC: usize = 34;
const EOT_FLAG_TT_COMPRESSED: u32 = 0x0000_0004;
const EOT_FLAG_XOR_ENCRYPT_DATA: u32 = 0x1000_0000;
const EOT_XOR_KEY: u8 = 0x50;

/// Why an embedded font part gave no face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddedFaceError {
    /// The payload is MicroType Express compressed and does not decode.
    Compressed(MtxError),
    /// The part is neither an sfnt nor an EOT container holding one, or its EOT sizes
    /// disagree with its length, or the font is not
    /// [`within_bounds`](crate::bounds::within_bounds).
    Malformed,
}

impl fmt::Display for EmbeddedFaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Compressed(e) => write!(f, "the compressed face does not decode: {e}"),
            Self::Malformed => f.write_str("the part holds no font file"),
        }
    }
}

impl std::error::Error for EmbeddedFaceError {}

/// The sfnt bytes of the embedded font part `bytes`, stored at `part_name`.
///
/// # Errors
///
/// [`EmbeddedFaceError::Compressed`] for a MicroType Express payload that does not
/// decode and
/// [`EmbeddedFaceError::Malformed`] for a part that holds no font file, or one that is not
/// [`within_bounds`](crate::bounds::within_bounds).
pub fn embedded_face_bytes(bytes: &[u8], part_name: &str) -> Result<Vec<u8>, EmbeddedFaceError> {
    embedded_face_bytes_counted(bytes, part_name, &mut 0)
}

/// As [`embedded_face_bytes`], `work` growing by what the part took to read, whether it gave a
/// font or not: the bytes decoded and written on the way to it and the steps its glyphs were
/// gone through in. A caller that reads any number of parts bounds them together by it.
///
/// # Errors
///
/// As [`embedded_face_bytes`].
pub fn embedded_face_bytes_counted(
    bytes: &[u8],
    part_name: &str,
    work: &mut u64,
) -> Result<Vec<u8>, EmbeddedFaceError> {
    let sfnt = sfnt_of(bytes, part_name, work)?;
    if within_bounds_counted(&sfnt, work) {
        Ok(sfnt)
    } else {
        Err(EmbeddedFaceError::Malformed)
    }
}

/// The font file the part `bytes` holds, as it stands, `work` growing by the part's bytes and
/// those decoded from them.
fn sfnt_of(bytes: &[u8], part_name: &str, work: &mut u64) -> Result<Vec<u8>, EmbeddedFaceError> {
    *work += bytes.len() as u64;
    let mut bytes = bytes.to_vec();
    if let Some(guid) = guid_of(part_name) {
        deobfuscate(&mut bytes, &guid);
    }
    if !is_embedded_open_type(&bytes) {
        return if has_sfnt_tag(&bytes) {
            Ok(bytes)
        } else {
            Err(EmbeddedFaceError::Malformed)
        };
    }
    let eot_size = read_u32(&bytes, 0).ok_or(EmbeddedFaceError::Malformed)? as usize;
    let data_size =
        read_u32(&bytes, EOT_OFFSET_FONT_DATA_SIZE).ok_or(EmbeddedFaceError::Malformed)? as usize;
    let flags = read_u32(&bytes, EOT_OFFSET_FLAGS).ok_or(EmbeddedFaceError::Malformed)?;
    if data_size == 0 || data_size > eot_size || eot_size > bytes.len() {
        return Err(EmbeddedFaceError::Malformed);
    }
    let mut payload = bytes
        .get(eot_size - data_size..eot_size)
        .ok_or(EmbeddedFaceError::Malformed)?
        .to_vec();
    if flags & EOT_FLAG_XOR_ENCRYPT_DATA != 0 {
        for byte in &mut payload {
            *byte ^= EOT_XOR_KEY;
        }
    }
    // The compressed flag alone does not decide: writers set it over plain payloads, so
    // a payload opening with an sfnt tag is read as one.
    if has_sfnt_tag(&payload) {
        Ok(payload)
    } else if flags & EOT_FLAG_TT_COMPRESSED != 0 {
        mtx::decode_counted(&payload, work).map_err(EmbeddedFaceError::Compressed)
    } else {
        Err(EmbeddedFaceError::Malformed)
    }
}

/// Whether the embedded font part `bytes` is an Embedded OpenType container rather than a
/// bare sfnt. The magic lies past the 32 bytes a GUID obfuscates, so the part's name does
/// not matter.
#[must_use]
pub fn is_embedded_open_type(bytes: &[u8]) -> bool {
    read_u16(bytes, EOT_OFFSET_MAGIC) == Some(EOT_MAGIC)
}

/// The 16 bytes of the last `{…}` GUID in `part_name`, in the order its hex digits are
/// written; `None` when it names none.
fn guid_of(part_name: &str) -> Option<[u8; 16]> {
    let open = part_name.rfind('{')?;
    let close = open + part_name.get(open..)?.find('}')?;
    let digits: Vec<u8> = part_name
        .get(open + 1..close)?
        .chars()
        .filter(char::is_ascii_hexdigit)
        .map(|c| c.to_digit(16).map_or(0, |d| d as u8))
        .collect();
    if digits.len() != 32 {
        return None;
    }
    let mut guid = [0_u8; 16];
    for (byte, pair) in guid.iter_mut().zip(digits.as_chunks::<2>().0) {
        *byte = (pair[0] << 4) | pair[1];
    }
    Some(guid)
}

/// Undoes the obfuscation of the first 32 bytes: each 16-byte half is XOR'd with the
/// GUID read back to front. A part under 32 bytes has as much undone as it holds.
fn deobfuscate(bytes: &mut [u8], guid: &[u8; 16]) {
    for (i, byte) in bytes.iter_mut().take(32).enumerate() {
        *byte ^= guid[15 - i % 16];
    }
}

fn has_sfnt_tag(bytes: &[u8]) -> bool {
    matches!(
        bytes.get(..4),
        Some([0x00, 0x01, 0x00, 0x00] | b"OTTO" | b"true" | b"typ1" | b"ttcf")
    )
}

fn read_u16(bytes: &[u8], at: usize) -> Option<u16> {
    let b = bytes.get(at..at + 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32(bytes: &[u8], at: usize) -> Option<u32> {
    let b = bytes.get(at..at + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}
