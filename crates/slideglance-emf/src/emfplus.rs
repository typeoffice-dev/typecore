//! EMF+ image objects: the bitmap a modern `PowerPoint` export wraps in
//! `EMR_COMMENT` records ([MS-EMFPLUS]).

use std::borrow::Cow;

use crate::{RasterFormat, build_bmp_file, read_u32_le};

/// `EmfPlusEOF`.
const EOF: u16 = 0x4002;
/// `EmfPlusObject`.
const OBJECT: u16 = 0x4008;
/// `Continued` flag in the upper bits of an `EmfPlusObject` Flags
/// field. When set, the object body continues in the next record.
const FLAG_CONTINUED: u16 = 0x8000;
/// `ObjectType.Image` (§2.1.2.6).
const OBJECT_TYPE_IMAGE: u16 = 5;
/// `ImageDataType.Bitmap` (§2.1.1.15).
const IMAGE_TYPE_BITMAP: u32 = 1;
/// `BitmapDataType.Pixel`: raw pixel bytes follow at `BitmapData` (§2.1.1.2).
const BITMAP_DATA_TYPE_PIXEL: u32 = 0;
/// `BitmapDataType.Compressed`: the `BitmapData` payload is a
/// self-contained PNG / JPEG / GIF stream.
const BITMAP_DATA_TYPE_COMPRESSED: u32 = 1;

/// Walk a (possibly cross-record-concatenated) EMF+ stream and return the
/// bitmap of the first `EmfPlusObject` whose payload is an `Image` of
/// `Bitmap` data type: a BMP for raw pixels, the stream as found for a
/// compressed one.
///
/// Returns `None` when no image is found, the metadata is malformed,
/// or the pixel format is unsupported. The caller treats `None` as
/// "fall back to placeholder", the same contract as the legacy GDI path.
pub(crate) fn try_extract_emfplus_bitmap(stream: &[u8]) -> Option<Vec<u8>> {
    let mut p = 0usize;
    // The image object being assembled across continuation records: its
    // id and the body so far.
    let mut pending: Option<(u8, Vec<u8>)> = None;
    while p + 12 <= stream.len() {
        let rt = u16::from_le_bytes([stream[p], stream[p + 1]]);
        let flags = u16::from_le_bytes([stream[p + 2], stream[p + 3]]);
        let size = read_u32_le(stream, p + 4)? as usize;
        let data_size = read_u32_le(stream, p + 8)? as usize;
        // Sizes read from the file can reach past `usize` on a 32-bit target.
        let record_end = p.checked_add(size)?;
        if size < 12 || record_end > stream.len() || data_size > size - 12 {
            return None;
        }
        if rt == EOF {
            break;
        }
        if rt == OBJECT {
            // Flags low byte is ObjectId, bits 8..15 the ObjectType, and the
            // top bit the Continued flag.
            let object_id = (flags & 0x00FF) as u8;
            let object_type = (flags >> 8) & 0x7F;
            let continued = flags & FLAG_CONTINUED != 0;
            let body = &stream[p + 12..p + 12 + data_size];

            if object_type == OBJECT_TYPE_IMAGE {
                // The first record carrying an ObjectId starts a fresh
                // accumulator; continuation records append.
                let mut assembled = match pending.take() {
                    Some((id, buf)) if id == object_id => buf,
                    _ => Vec::with_capacity(data_size),
                };
                assembled.extend_from_slice(body);

                if continued {
                    pending = Some((object_id, assembled));
                } else if let Some(image) = decode_emfplus_image(&assembled) {
                    return Some(image);
                }
            }
        }
        p = record_end;
    }
    None
}

/// Decode an `EmfPlusImage` body (§2.2.2.18). Returns BMP bytes for raw
/// pixels, the PNG, JPEG or GIF stream for a compressed bitmap, or `None`
/// if the format is not a supported bitmap variant.
fn decode_emfplus_image(body: &[u8]) -> Option<Vec<u8>> {
    // ImageData header: Version(4) + Type(4)
    let image_type = read_u32_le(body, 4)?;
    if image_type != IMAGE_TYPE_BITMAP {
        return None;
    }
    // Bitmap object header (§2.2.2.2): Width Height Stride PixelFormat Type
    #[allow(clippy::cast_possible_wrap)]
    let width = read_u32_le(body, 8)? as i32;
    #[allow(clippy::cast_possible_wrap)]
    let height = read_u32_le(body, 12)? as i32;
    #[allow(clippy::cast_possible_wrap)]
    let stride = read_u32_le(body, 16)? as i32;
    let pixel_format = read_u32_le(body, 20)?;
    let bmp_type = read_u32_le(body, 24)?;
    let bitmap_data = body.get(28..)?;

    match bmp_type {
        // A compressed bitmap is already a complete image file. It goes
        // through as found, so a PNG keeps its alpha; one whose signature
        // is none of the known ones is not a picture this crate can name.
        BITMAP_DATA_TYPE_COMPRESSED => {
            RasterFormat::sniff(bitmap_data).map(|_| bitmap_data.to_vec())
        }
        BITMAP_DATA_TYPE_PIXEL => pixels_to_bmp(bitmap_data, width, height, stride, pixel_format),
        _ => None,
    }
}

/// Raw EMF+ pixel data as a BMP file.
///
/// Stride is in bytes per scanline (signed: negative means bottom-up).
/// Width and Height are unsigned in the specification, and `PowerPoint`
/// exports use positive values.
fn pixels_to_bmp(
    bitmap_data: &[u8],
    width: i32,
    height: i32,
    stride: i32,
    pixel_format: u32,
) -> Option<Vec<u8>> {
    let stride_abs = stride.unsigned_abs() as usize;
    let height_abs = height.unsigned_abs() as usize;
    let width_abs = width.unsigned_abs() as usize;
    if width_abs == 0 || height_abs == 0 || stride_abs == 0 {
        return None;
    }
    // PixelFormat encoding (§2.1.1.20). Common values:
    //   0x0021_0008 = 8bppIndexed     (not supported here)
    //   0x0022_0010 = 16bppRGB555
    //   0x0024_0010 = 16bppRGB565
    //   0x0021_8200 = 16bppGrayScale
    //   0x0028_1018 = 24bppRGB
    //   0x0026_2020 = 32bppARGB     (high byte 0x26: PixelFormatAlpha bit set)
    //   0x000E_2020 = 32bppRGB      (high byte 0x0E: no alpha, X channel is padding)
    //   0x000F_2020 = 32bppPARGB    (high byte 0x0F: premultiplied alpha)
    // Only the RGB / ARGB families map to a BMP.
    let bpp = (pixel_format & 0xFF00) >> 8;
    if bpp != 24 && bpp != 32 {
        return None;
    }
    let expected_bytes = stride_abs.checked_mul(height_abs)?;
    let pixels = bitmap_data.get(..expected_bytes)?;
    if bpp == 32 && width_abs.checked_mul(4)? > stride_abs {
        return None;
    }
    // For 32bpp pixel data, whether the X / alpha byte is meaningful has
    // to be decided. `PowerPoint` mislabels EMF payloads: pictures whose
    // bitmap holds an alpha channel are tagged 0x000E_xxxx ("32bppRGB, no
    // alpha") even though every transparent corner pixel sits at A=0.
    // Real alpha is detected by sampling the data: if every X byte is 0x00
    // or every X byte is 0xFF, the channel carries no information and the
    // bitmap collapses to opaque 24bpp BGR. Otherwise it keeps 32bpp with
    // BI_BITFIELDS and an explicit alpha mask, so a decoder keeps the
    // channel.
    let alpha_state = if bpp == 32 {
        detect_alpha_state(pixels, width_abs, height_abs, stride_abs)
    } else {
        AlphaState::None
    };
    let (final_bpp, compression, packed_bits): (u16, u32, Cow<'_, [u8]>) = match alpha_state {
        // 32bpp BI_BITFIELDS; the masks are written below.
        AlphaState::Variable => (32, 3, Cow::Borrowed(pixels)),
        // The X channel is uniform and so meaningless: repack as 24bpp
        // BGR so a decoder sees an opaque image rather than a fully
        // transparent rectangle.
        _ if bpp == 32 => (
            24,
            0,
            Cow::Owned(pack_bgr(pixels, width_abs, height_abs, stride_abs)),
        ),
        _ => (24, 0, Cow::Borrowed(pixels)),
    };
    // BITMAPV4HEADER (108 bytes) is required to declare the four colour
    // masks: they live at offset 40 and beyond, and are read only when
    // biCompression is BI_BITFIELDS.
    let header_size: u32 = if compression == 3 { 108 } else { 40 };
    let mut dib = vec![0u8; header_size as usize];
    dib[0..4].copy_from_slice(&header_size.to_le_bytes()); // biSize
    // A positive stride is top-down, which a BMP states as a negative height.
    let bmp_height = if stride > 0 { -height } else { height };
    dib[4..8].copy_from_slice(&width.to_le_bytes());
    dib[8..12].copy_from_slice(&bmp_height.to_le_bytes());
    dib[12..14].copy_from_slice(&1u16.to_le_bytes()); // biPlanes
    dib[14..16].copy_from_slice(&final_bpp.to_le_bytes());
    dib[16..20].copy_from_slice(&compression.to_le_bytes()); // biCompression
    let len_u32 = u32::try_from(packed_bits.len()).ok()?;
    dib[20..24].copy_from_slice(&len_u32.to_le_bytes());
    if compression == 3 {
        // V4 colour masks for the BGRA layout (pixel bytes are B G R A in
        // memory, so the little-endian DWORD is 0xAARRGGBB).
        dib[40..44].copy_from_slice(&0x00FF_0000u32.to_le_bytes()); // bV4RedMask
        dib[44..48].copy_from_slice(&0x0000_FF00u32.to_le_bytes()); // bV4GreenMask
        dib[48..52].copy_from_slice(&0x0000_00FFu32.to_le_bytes()); // bV4BlueMask
        dib[52..56].copy_from_slice(&0xFF00_0000u32.to_le_bytes()); // bV4AlphaMask
        dib[56..60].copy_from_slice(&0x7352_4742u32.to_le_bytes()); // sRGB colour space
    }
    build_bmp_file(&dib, &packed_bits)
}

/// 32bpp BGRX rows repacked as 24bpp BGR rows padded to four bytes.
fn pack_bgr(pixels: &[u8], width: usize, height: usize, stride: usize) -> Vec<u8> {
    let new_stride = (width * 3 + 3) & !3;
    let mut packed = vec![0u8; new_stride * height];
    for (row, dst_row) in packed.chunks_exact_mut(new_stride).enumerate() {
        let start = row * stride;
        let Some(src) = pixels.get(start..start + width * 4) else {
            break;
        };
        for (dst, px) in dst_row.chunks_exact_mut(3).zip(src.chunks_exact(4)) {
            dst.copy_from_slice(&px[..3]);
        }
    }
    packed
}

/// Result of scanning the X / alpha byte of a 32-bit pixel buffer.
#[derive(Debug, PartialEq, Eq)]
enum AlphaState {
    /// The X bytes differ from one another: real alpha.
    Variable,
    /// Every X byte equals 0xFF: opaque, X is padding.
    AllOpaque,
    /// Every X byte equals 0x00: would draw fully transparent if passed
    /// through; treated as padding instead.
    AllTransparent,
    /// No pixel was read.
    None,
}

fn detect_alpha_state(pixels: &[u8], width: usize, height: usize, stride: usize) -> AlphaState {
    let mut saw_zero = false;
    let mut saw_full = false;
    for row in 0..height {
        let start = row * stride;
        let Some(line) = pixels.get(start..start + width * 4) else {
            break;
        };
        for px in line.chunks_exact(4) {
            match px[3] {
                0 => saw_zero = true,
                0xFF => saw_full = true,
                _ => return AlphaState::Variable,
            }
        }
    }
    match (saw_zero, saw_full) {
        (true, true) => AlphaState::Variable,
        (false, true) => AlphaState::AllOpaque,
        (true, false) => AlphaState::AllTransparent,
        (false, false) => AlphaState::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One `EmfPlusObject` record of an image object: id 1, `continued` as
    /// given, carrying `body`.
    fn object_record(body: &[u8], continued: bool) -> Vec<u8> {
        let mut flags = (OBJECT_TYPE_IMAGE << 8) | 1;
        if continued {
            flags |= FLAG_CONTINUED;
        }
        let data_size = u32::try_from(body.len()).expect("small");
        let mut out = Vec::new();
        out.extend_from_slice(&OBJECT.to_le_bytes());
        out.extend_from_slice(&flags.to_le_bytes());
        out.extend_from_slice(&(12 + data_size).to_le_bytes());
        out.extend_from_slice(&data_size.to_le_bytes());
        out.extend_from_slice(body);
        out
    }

    /// An `EmfPlusImage` body of a bitmap: the header, then `data`.
    fn bitmap_body(
        width: u32,
        height: u32,
        stride: u32,
        format: u32,
        kind: u32,
        data: &[u8],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        for value in [
            0xdbc0_1002,
            IMAGE_TYPE_BITMAP,
            width,
            height,
            stride,
            format,
            kind,
        ] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(data);
        out
    }

    #[test]
    fn a_compressed_jpeg_goes_through_as_found() {
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3, 4];
        let body = bitmap_body(1, 1, 0, 0, BITMAP_DATA_TYPE_COMPRESSED, &jpeg);
        let found = try_extract_emfplus_bitmap(&object_record(&body, false)).expect("an image");
        assert_eq!(found, jpeg);
    }

    #[test]
    fn a_compressed_stream_of_no_known_format_is_not_an_image() {
        let body = bitmap_body(1, 1, 0, 0, BITMAP_DATA_TYPE_COMPRESSED, b"neither");
        assert_eq!(
            try_extract_emfplus_bitmap(&object_record(&body, false)),
            None
        );
    }

    #[test]
    fn an_object_split_across_records_is_assembled_before_decoding() {
        let png = b"\x89PNG\r\n\x1a\nrest-of-file";
        let body = bitmap_body(1, 1, 0, 0, BITMAP_DATA_TYPE_COMPRESSED, png);
        let (first, second) = body.split_at(20);
        let mut stream = object_record(first, true);
        stream.extend_from_slice(&object_record(second, false));
        let found = try_extract_emfplus_bitmap(&stream).expect("an image");
        assert_eq!(found, png);
    }

    #[test]
    fn varying_alpha_keeps_a_32_bit_bitmap_with_an_alpha_mask() {
        // Two pixels, one transparent and one half opaque.
        let pixels = [10, 20, 30, 0, 40, 50, 60, 128];
        let body = bitmap_body(2, 1, 8, 0x0026_2020, BITMAP_DATA_TYPE_PIXEL, &pixels);
        let bmp = try_extract_emfplus_bitmap(&object_record(&body, false)).expect("a bitmap");
        // BITMAPFILEHEADER, then a 108-byte V4 header with BI_BITFIELDS.
        assert_eq!(read_u32_le(&bmp, 14), Some(108));
        assert_eq!(read_u32_le(&bmp, 14 + 16), Some(3));
        assert_eq!(read_u32_le(&bmp, 14 + 52), Some(0xFF00_0000));
        assert_eq!(&bmp[14 + 108..], &pixels);
    }

    #[test]
    fn uniform_padding_collapses_to_opaque_24_bit() {
        // Two pixels whose X byte is 0 throughout: padding, not alpha.
        let pixels = [10, 20, 30, 0, 40, 50, 60, 0];
        let body = bitmap_body(2, 1, 8, 0x000E_2020, BITMAP_DATA_TYPE_PIXEL, &pixels);
        let bmp = try_extract_emfplus_bitmap(&object_record(&body, false)).expect("a bitmap");
        assert_eq!(read_u32_le(&bmp, 14), Some(40));
        // biBitCount 24, rows padded to four bytes: 6 bytes of BGR and 2 of pad.
        assert_eq!(&bmp[14 + 14..14 + 16], &24u16.to_le_bytes());
        assert_eq!(&bmp[14 + 40..], &[10, 20, 30, 40, 50, 60, 0, 0]);
    }

    #[test]
    fn alpha_state_reads_every_pixel() {
        assert_eq!(
            detect_alpha_state(&[0, 0, 0, 255, 0, 0, 0, 255], 2, 1, 8),
            AlphaState::AllOpaque
        );
        assert_eq!(
            detect_alpha_state(&[0, 0, 0, 0, 0, 0, 0, 0], 2, 1, 8),
            AlphaState::AllTransparent
        );
        assert_eq!(
            detect_alpha_state(&[0, 0, 0, 0, 0, 0, 0, 255], 2, 1, 8),
            AlphaState::Variable
        );
        assert_eq!(detect_alpha_state(&[], 2, 1, 8), AlphaState::None);
    }
}
