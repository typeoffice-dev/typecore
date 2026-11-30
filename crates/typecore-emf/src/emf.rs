//! EMF (Enhanced Metafile) raster-record extraction.
//!
//! Iterates the EMF record stream and pulls the DIB out of the first
//! bitmap-bearing record recognised. Each record begins with a
//! `(Type, Size)` pair, so the stream is walked with no dependency
//! on Windows GDI semantics.
//!
//! See [MS-EMF] §2.3 for record types; §2.2.9 for `BitmapBuffer`.

use crate::emfplus::try_extract_emfplus_bitmap;
use crate::{build_bmp_file, read_u32_le};

/// Reasons extraction can fail. The renderer treats all of these as
/// "fall back to placeholder"; they are not user-visible diagnostics
/// but they make the test surface easier to assert on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmfRasterError {
    /// Input is shorter than the 44 bytes that reach the ` EMF` signature.
    TooShort,
    /// Leading record is not `EMR_HEADER` (Type=1) with the ` EMF`
    /// signature at byte 40.
    NotAnEmf,
    /// Walked the entire stream without finding a recognised raster
    /// record.
    NoBitmapRecord,
    /// A raster record's DIB header / bits offsets pointed outside
    /// the record bounds.
    MalformedDib,
    /// Record table claimed a record larger than the remaining buffer.
    TruncatedRecord,
}

/// Walks `bytes` (a complete EMF file body) and returns the bitmap of the
/// first bitmap-bearing record encountered: a self-contained BMP, or the
/// PNG, JPEG or GIF stream an EMF+ image object carries.
///
/// Two extraction strategies, in priority order:
/// 1. Legacy GDI raster records (`EMR_STRETCHDIBITS` and friends): the
///    DIB is built from the record payload directly.
/// 2. EMF+ wrapper (`EMR_COMMENT` records with the `EMF+` identifier
///    of [MS-EMFPLUS]): accumulate the EMF+ stream across all comment
///    records, then walk EMF+ records to find an `EmfPlusObject` of type
///    `Image` with bitmap data. Modern `PowerPoint` exports almost always
///    wrap their bitmaps this way.
///
/// # Errors
///
/// [`EmfRasterError`] says which check the bytes failed.
pub fn extract_raster_from_emf(bytes: &[u8]) -> Result<Vec<u8>, EmfRasterError> {
    if bytes.len() < 44 {
        return Err(EmfRasterError::TooShort);
    }
    if read_u32_le(bytes, 0) != Some(0x0000_0001) || &bytes[40..44] != b" EMF" {
        return Err(EmfRasterError::NotAnEmf);
    }

    // First record is `EMR_HEADER`; its Size field says where record #2 starts.
    let header_size = read_u32_le(bytes, 4).ok_or(EmfRasterError::TooShort)? as usize;
    if header_size < 8 || header_size > bytes.len() {
        return Err(EmfRasterError::TruncatedRecord);
    }

    let mut cursor = header_size;
    let mut emfplus_stream: Vec<u8> = Vec::new();
    while cursor + 8 <= bytes.len() {
        let record_type = read_u32_le(bytes, cursor).ok_or(EmfRasterError::TruncatedRecord)?;
        let record_size =
            read_u32_le(bytes, cursor + 4).ok_or(EmfRasterError::TruncatedRecord)? as usize;
        // A size read from the file can reach past `usize` on a 32-bit target.
        let record_end = cursor
            .checked_add(record_size)
            .filter(|end| record_size >= 8 && *end <= bytes.len())
            .ok_or(EmfRasterError::TruncatedRecord)?;
        let record = &bytes[cursor..record_end];

        if record_type == EMR_EOF {
            break;
        }

        if let Some(dib_offset) = raster_record_dib_offset(record_type)
            && let Some(bmp) = try_extract_dib(record, dib_offset)
        {
            return Ok(bmp);
        }

        // EMR_COMMENT: collect EMF+ payload for after-the-fact scanning.
        // Each EMR_COMMENT carries an arbitrarily-sized chunk of the
        // EMF+ stream and `PowerPoint` exports often split a single
        // `EmfPlusObject` (the bitmap) across several comment records,
        // so they are concatenated before parsing.
        //
        // EMR_COMMENT layout: Type(4) Size(4) DataSize(4) CommentIdentifier(4)
        // followed by CommentRecordParm. For EMF+, the identifier is
        // `EMF+` (LE bytes 0x2B 0x46 0x4D 0x45) and the rest of the
        // comment data (DataSize - 4 bytes) is EMF+ stream content.
        if record_type == EMR_COMMENT && record.len() >= 16 && &record[12..16] == b"EMF+" {
            let data_size = read_u32_le(record, 8).unwrap_or(0) as usize;
            if data_size >= 4
                && let Some(payload) = data_size.checked_add(8).and_then(|end| record.get(16..end))
            {
                emfplus_stream.extend_from_slice(payload);
            }
        }

        cursor = record_end;
    }

    if !emfplus_stream.is_empty()
        && let Some(image) = try_extract_emfplus_bitmap(&emfplus_stream)
    {
        return Ok(image);
    }

    Err(EmfRasterError::NoBitmapRecord)
}

/// `EMR_EOF` record terminator: the loop exit signal, not a candidate.
const EMR_EOF: u32 = 0x0000_000E;
/// `EMR_COMMENT` carries application-private data, including the EMF+
/// stream emitted by .NET / modern `PowerPoint` exports. Its identifier
/// at offset 12 distinguishes EMF+ (`EMF+`) from public/private others.
const EMR_COMMENT: u32 = 0x0000_0046;

// EMF raster record types. Each packs four consecutive DWORDs at the
// offset `raster_record_dib_offset` names:
// `offBmiSrc / cbBmiSrc / offBitsSrc / cbBitsSrc`.
// Offsets verified against [MS-EMF] §2.3.1 (Bitmap records).
const EMR_BITBLT: u32 = 0x0000_004C;
const EMR_STRETCHBLT: u32 = 0x0000_004D;
const EMR_MASKBLT: u32 = 0x0000_004E;
const EMR_PLGBLT: u32 = 0x0000_004F;
const EMR_SETDIBITSTODEVICE: u32 = 0x0000_0050;
const EMR_STRETCHDIBITS: u32 = 0x0000_0051;
const EMR_ALPHABLEND: u32 = 0x0000_0072;
const EMR_TRANSPARENTBLT: u32 = 0x0000_0074;

/// The `offBmiSrc` offset within a raster record. The DIB header starts at
/// `record[offBmiSrc..offBmiSrc + cbBmiSrc]`; bits at
/// `record[offBitsSrc..offBitsSrc + cbBitsSrc]`.
#[allow(clippy::match_same_arms)]
fn raster_record_dib_offset(record_type: u32) -> Option<usize> {
    match record_type {
        // EMR_STRETCHDIBITS layout (80 bytes header):
        // Type, Size, Bounds (16), xDest, yDest, xSrc, ySrc,
        // cxSrc, cySrc, offBmiSrc, cbBmiSrc, offBitsSrc, cbBitsSrc,
        // UsageSrc, BitBltRasterOperation, cxDest, cyDest.
        EMR_STRETCHDIBITS => Some(48),
        // EMR_SETDIBITSTODEVICE layout (76 bytes header):
        // Type, Size, Bounds (16), xDest, yDest, xSrc, ySrc,
        // cxSrc, cySrc, offBmiSrc, cbBmiSrc, offBitsSrc, cbBitsSrc,
        // UsageSrc, iStartScan, cScans.
        EMR_SETDIBITSTODEVICE => Some(48),
        // EMR_BITBLT layout (100 bytes header):
        // Type, Size, Bounds (16), xDest, yDest, cxDest, cyDest,
        // BitBltRasterOperation, xSrc, ySrc, XformSrc (24),
        // BkColorSrc, UsageSrc, offBmiSrc, cbBmiSrc, offBitsSrc,
        // cbBitsSrc.
        EMR_BITBLT => Some(84),
        // EMR_STRETCHBLT layout (108 bytes header): same as BITBLT
        // plus cxSrc/cySrc trailing.
        EMR_STRETCHBLT => Some(84),
        // EMR_TRANSPARENTBLT layout same prefix as STRETCHBLT.
        EMR_TRANSPARENTBLT => Some(84),
        // EMR_ALPHABLEND layout: BlendFunction (4) then same as STRETCHBLT
        // tail. offBmiSrc lands at 88.
        EMR_ALPHABLEND => Some(88),
        // EMR_MASKBLT carries two DIBs (source + mask). Source DIB
        // offsets land at 84, the same as BITBLT's source side. The
        // source bitmap is taken and the mask ignored.
        EMR_MASKBLT => Some(84),
        // EMR_PLGBLT carries an XFORM-mapped source DIB. offBmiSrc
        // at 116 after the 3-point parallelogram + XFORM block.
        EMR_PLGBLT => Some(116),
        _ => None,
    }
}

fn try_extract_dib(record: &[u8], dib_offset: usize) -> Option<Vec<u8>> {
    if record.len() < dib_offset + 16 {
        return None;
    }
    let off_bmi = read_u32_le(record, dib_offset)? as usize;
    let cb_bmi = read_u32_le(record, dib_offset + 4)? as usize;
    let off_bits = read_u32_le(record, dib_offset + 8)? as usize;
    let cb_bits = read_u32_le(record, dib_offset + 12)? as usize;

    if cb_bmi == 0 || cb_bits == 0 {
        return None;
    }
    let dib_header = record.get(off_bmi..off_bmi.checked_add(cb_bmi)?)?;
    let dib_bits = record.get(off_bits..off_bits.checked_add(cb_bits)?)?;
    build_bmp_file(dib_header, dib_bits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RasterFormat, extract_raster};

    /// Minimum-sized EMF carrying a single `EMR_STRETCHDIBITS` with a
    /// 1x1 24-bit bitmap. Used to exercise the parser end-to-end.
    fn synthetic_stretchdibits_emf() -> Vec<u8> {
        // -- EMR_HEADER (88 bytes) -------------------------------------
        let mut emf = Vec::new();
        // Type = 0x00000001
        emf.extend_from_slice(&1u32.to_le_bytes());
        // Size = 88
        emf.extend_from_slice(&88u32.to_le_bytes());
        // Bounds RECTL (16 bytes) + Frame (16) = 32 bytes
        emf.extend_from_slice(&[0u8; 32]);
        // Signature " EMF"
        emf.extend_from_slice(b" EMF");
        // Version = 0x00010000
        emf.extend_from_slice(&0x0001_0000u32.to_le_bytes());
        // Bytes (file size, left 0)
        emf.extend_from_slice(&0u32.to_le_bytes());
        // Records
        emf.extend_from_slice(&2u32.to_le_bytes());
        // Handles
        emf.extend_from_slice(&0u16.to_le_bytes());
        // Reserved
        emf.extend_from_slice(&0u16.to_le_bytes());
        // nDescription
        emf.extend_from_slice(&0u32.to_le_bytes());
        // offDescription
        emf.extend_from_slice(&0u32.to_le_bytes());
        // nPalEntries
        emf.extend_from_slice(&0u32.to_le_bytes());
        // SizeL.cx, SizeL.cy
        emf.extend_from_slice(&100i32.to_le_bytes());
        emf.extend_from_slice(&100i32.to_le_bytes());
        // SizeMillimeters.cx,.cy
        emf.extend_from_slice(&26i32.to_le_bytes());
        emf.extend_from_slice(&26i32.to_le_bytes());
        assert_eq!(emf.len(), 88);

        // -- EMR_STRETCHDIBITS (80 hdr + 40 BITMAPINFOHEADER + 4 bits = 124) -
        let dib_off = emf.len();
        let record_size = 80 + 40 + 4;
        emf.extend_from_slice(&0x0000_0051u32.to_le_bytes()); // Type
        emf.extend_from_slice(&(record_size as u32).to_le_bytes()); // Size
        emf.extend_from_slice(&[0u8; 16]); // Bounds
        emf.extend_from_slice(&[0u8; 24]); // xDest, yDest, xSrc, ySrc, cxSrc, cySrc
        // offBmiSrc = 80, cbBmiSrc = 40, offBitsSrc = 120, cbBitsSrc = 4
        emf.extend_from_slice(&80u32.to_le_bytes());
        emf.extend_from_slice(&40u32.to_le_bytes());
        emf.extend_from_slice(&120u32.to_le_bytes());
        emf.extend_from_slice(&4u32.to_le_bytes());
        // UsageSrc, BitBltRasterOperation, cxDest, cyDest
        emf.extend_from_slice(&[0u8; 16]);
        // BITMAPINFOHEADER (40 bytes): 1x1, 24bpp.
        emf.extend_from_slice(&40u32.to_le_bytes()); // biSize
        emf.extend_from_slice(&1i32.to_le_bytes()); // biWidth
        emf.extend_from_slice(&1i32.to_le_bytes()); // biHeight
        emf.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
        emf.extend_from_slice(&24u16.to_le_bytes()); // biBitCount
        emf.extend_from_slice(&[0u8; 24]); // biCompression.. biClrImportant
        // 1 RGB pixel padded to 4-byte row.
        emf.extend_from_slice(&[0xFF, 0x00, 0x00, 0x00]);
        assert_eq!(emf.len() - dib_off, record_size);

        // -- EMR_EOF (20 bytes minimum) --------------------------------
        emf.extend_from_slice(&0x0000_000Eu32.to_le_bytes()); // Type
        emf.extend_from_slice(&20u32.to_le_bytes()); // Size
        emf.extend_from_slice(&[0u8; 12]);

        emf
    }

    #[test]
    fn extracts_bmp_from_synthetic_stretchdibits() {
        let emf = synthetic_stretchdibits_emf();
        let bmp = extract_raster_from_emf(&emf).expect("extract OK");
        assert_eq!(&bmp[..2], b"BM");
        // BITMAPFILEHEADER (14) + BITMAPINFOHEADER (40) + 4 pixel bytes
        assert_eq!(bmp.len(), 14 + 40 + 4);
    }

    #[test]
    fn the_top_level_entry_tags_a_gdi_bitmap_as_bmp() {
        let image = extract_raster(&synthetic_stretchdibits_emf()).expect("a bitmap");
        assert_eq!(image.format, RasterFormat::Bmp);
        assert_eq!(image.bytes.len(), 14 + 40 + 4);
    }

    #[test]
    fn rejects_too_short_input() {
        assert_eq!(
            extract_raster_from_emf(&[0u8; 10]),
            Err(EmfRasterError::TooShort)
        );
    }

    #[test]
    fn rejects_non_emf_input() {
        let mut bytes = vec![0u8; 50];
        bytes[40] = b'P';
        bytes[41] = b'N';
        bytes[42] = b'G';
        bytes[43] = b'!';
        // First record type is still 0, not 1, so this trips the
        // signature check first.
        assert_eq!(
            extract_raster_from_emf(&bytes),
            Err(EmfRasterError::NotAnEmf)
        );
    }
}
