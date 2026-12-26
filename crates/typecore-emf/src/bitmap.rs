//! Whether the bitmap a metafile's record carries holds what its header states.
//!
//! The interpreter reserves the colours and the pixels a bitmap's header states before it reads
//! them, and turns a bitmap with a colour table into one of 24 bits a pixel by its stated rows.
//! A header that states more than the record holds would have it reserve gigabytes, or index
//! past the pixels.

use emf_core::wmf_core::parser::{BitmapInfoHeader, Compression};

use crate::VectorError;

/// The colour table holds colours.
const RGB_COLOURS: u32 = 0;
/// The colour table holds indexes into a palette.
const PALETTE_COLOURS: u32 = 1;
/// There is no colour table.
const NO_COLOURS: u32 = 2;

/// The bytes the interpreter writes for the bitmap `dib`, a header and its colour table of the
/// kind `usage`, whose pixels follow them or are the `apart` bytes elsewhere in the record.
///
/// # Errors
///
/// [`VectorError::Unreadable`] for one whose header states what is not there.
pub(crate) fn drawn_bytes(
    dib: &[u8],
    usage: u32,
    apart: Option<usize>,
) -> Result<u64, VectorError> {
    let refuse = |why: &str| Err(VectorError::Unreadable(why.to_owned()));
    let mut rest = dib;
    let Ok((header, read)) = BitmapInfoHeader::parse(&mut rest) else {
        return refuse("a bitmap without a header");
    };
    let table_at = if apart.is_some() {
        header.header_size() as usize
    } else {
        read
    };
    let Some(room) = dib.len().checked_sub(table_at) else {
        return refuse("a bitmap shorter than its header");
    };
    let core = matches!(header, BitmapInfoHeader::Core(_));
    let depth = header.bit_count() as u64;
    let masked = match &header {
        BitmapInfoHeader::Core(_) => false,
        BitmapInfoHeader::Info(h) => matches!(h.compression, Compression::BI_BITFIELDS),
        BitmapInfoHeader::V4(h) => matches!(h.compression, Compression::BI_BITFIELDS),
        BitmapInfoHeader::V5(h) => matches!(h.compression, Compression::BI_BITFIELDS),
    };
    let colour = match usage {
        _ if depth == 0 || (core && depth == 24) => 0,
        // As many colours as the depth has values are read for the short header.
        _ if core && depth > 24 && usage != NO_COLOURS => {
            return refuse("a bitmap whose colour table has no end");
        }
        RGB_COLOURS if core => 3,
        RGB_COLOURS => 4,
        PALETTE_COLOURS => 2,
        _ => 0,
    };
    let table = if colour == 0 {
        0
    } else {
        u64::from(header.color_used()) * colour
    };
    let Some(left) = (room as u64).checked_sub(table) else {
        return refuse("a bitmap with fewer colours than it states");
    };
    let stated = header.size() as u64;
    let pixels = match apart {
        Some(bytes) => bytes as u64,
        None if stated > left => return refuse("a bitmap with fewer pixels than it states"),
        None => stated,
    };
    let expanded = usage == RGB_COLOURS && colour != 0 && (depth <= 8 || masked || core);
    if !expanded {
        return Ok(pixels.saturating_mul(2));
    }
    let (width, height) = (header.width() as u64, header.height() as u64);
    let row = (width * depth).div_ceil(32) * 4;
    if row.saturating_mul(height) > pixels {
        return refuse("a bitmap with fewer pixels than its rows take");
    }
    Ok(width.saturating_mul(height).saturating_mul(4))
}
