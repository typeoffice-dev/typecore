//! EMF / WMF interpretation.
//!
//! A metafile reaches the renderer in one of two shapes, and this crate
//! answers both.
//!
//! [`to_svg`] plays a metafile's records into an SVG document the
//! renderer draws like any other vector picture. It is what a caller
//! should ask first, because it draws the whole picture.
//! [`extract_raster`] lifts a bitmap out of a metafile that carries one,
//! for the metafiles whose records the interpreter cannot play at all.
//! It answers the *first* bitmap-bearing record, so on a metafile that
//! draws around its bitmap it answers a fragment rather than the
//! picture; that is why it is the fallback and not the first choice.
//!
//! # Which interpreter, and why
//!
//! The vector side is `emf-core` 0.1.1, which plays EMF records through
//! an SVG player and delegates a WMF to the `wmf-core` 0.1.2 it
//! re-exports, so one dependency reads both. It is MIT licensed, needs
//! Rust 1.88 as this workspace does, has no build script and no C
//! dependency, is `no_std`, and its output is a pure function of its
//! input, which the deterministic-rendering rule needs.
//!
//! It was chosen against `emfsdk` 0.2 over twelve metafiles taken from
//! the Apache POI and LibreOffice test corpora: `emf-core` read ten and
//! `emfsdk` eight, and the two `emf-core` misses are a file whose header
//! is not a metafile at all and a WMF that names a bitmap it does not
//! carry. `emfsdk` rasterises rather than producing SVG, which loses the
//! vector at any scale the deck is drawn at, and took 80 to 1000 ms per
//! file against single-digit milliseconds.
//!
//! # What EMF+ does here
//!
//! `emf-core` routes the EMF+ records carried in `EMR_COMMENT` to an
//! EMF+ player. A metafile that is EMF+ only (its EMF+ header has no dual
//! flag) is drawn from those records: brushes, pens, paths, regions,
//! fonts and bitmaps from the object table, the fill and draw records,
//! text, images, the world and page transforms, saved states and
//! containers, and clipping. A dual metafile, the shape Office exports,
//! carries ordinary EMF records beside its EMF+ ones and is drawn from
//! the EMF records alone, as `PowerPoint` 16.114 for Mac draws it
//! (`testing/powerpoint-probes/pictures-text`, deck `emfplus`). A
//! metafile whose records draw nothing plays to an empty document, which
//! [`to_svg`] reports as [`VectorError::Empty`] rather than drawing
//! nothing at all.
//!
//! # What a metafile may ask for
//!
//! A record of a few bytes can name an object of megabytes, so what is
//! drawn is not held by the size of the file. The records are walked
//! before they are played: one that states a bitmap it does not hold is
//! refused, and so is a WMF whose records together draw more than 256 MiB.
//! The records of an EMF are held to the same while they play.
//!
//! # The raster shape
//!
//! `PowerPoint` frequently wraps a single bitmap (a screenshot, an
//! exported chart, a pasted picture) inside an EMF or WMF metafile.
//! The metafile contains exactly one bitmap-bearing record
//! (`EMR_STRETCHDIBITS`, `EMR_BITBLT`, `EMR_STRETCHBLT`,
//! `EMR_SETDIBITSTODEVICE`, `EMR_TRANSPARENTBLT` for EMF; the
//! `META_DIBBITBLT` / `META_DIBSTRETCHBLT` / `META_STRETCHDIB`
//! family for WMF) whose Device-Independent-Bitmap payload can be
//! reassembled into a standard `.bmp` file. An EMF+ image object carries
//! either raw pixels, reassembled into a `.bmp` the same way, or a
//! complete PNG, JPEG or GIF stream, which is returned as found.
//!
//! [`extract_raster`] returns the bytes with the format they are in
//! ([`RasterImage`]). It never re-encodes: the backends decode BMP, PNG,
//! JPEG and GIF themselves, and a re-encode is where alpha is lost (a
//! 24-bit intermediate turns a transparent icon background into a white
//! square).
//!
//! A caller keeps a placeholder only when both answer nothing.

#![warn(missing_docs)]

mod bitmap;
mod emf;
mod emfplus;
mod frame;
mod validate;
mod vector;
mod wmf;

pub use emf::{EmfRasterError, extract_raster_from_emf};
pub use vector::{VectorError, to_svg, to_svg_within};
pub use wmf::{WmfRasterError, extract_raster_from_wmf};

/// Detected metafile flavour. Set by [`detect_metafile_kind`] from
/// the leading bytes; [`extract_raster`] dispatches on it before invoking
/// [`extract_raster_from_emf`] / [`extract_raster_from_wmf`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetafileKind {
    /// Enhanced Metafile (32-bit). First record is `EMR_HEADER` and
    /// the bytes at offset 40 spell ` EMF` (4 bytes incl. leading
    /// space) per [MS-EMF] section 2.3.4.2.
    Emf,
    /// Aldus Placeable Metafile: a 22-byte header (magic `D7CDC69A`)
    /// preceding a standard Windows-3 WMF body.
    WmfPlaceable,
    /// Standard (non-placeable) Windows Metafile. Header is `META_HEADER`
    /// (18 bytes) starting with `Type` (1=memory, 2=disk) followed by
    /// `HeaderSize` (9 = 18 bytes / 2).
    WmfStandard,
}

/// Sniffs the first bytes of `bytes` to decide whether it is EMF,
/// placeable WMF, or standard WMF. Returns `None` when no metafile
/// signature matches.
#[must_use]
pub fn detect_metafile_kind(bytes: &[u8]) -> Option<MetafileKind> {
    // Aldus Placeable Metafile: 22-byte header starting with the
    // 4-byte magic `D7 CD C6 9A` (little-endian DWORD `0x9AC6CDD7`).
    if bytes.len() >= 22 && bytes.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A]) {
        return Some(MetafileKind::WmfPlaceable);
    }

    // EMF: leading record is `EMR_HEADER` (Type = 0x00000001) and at
    // record offset 40 the 4-byte signature ` EMF` appears.
    if read_u32_le(bytes, 0) == Some(0x0000_0001) && bytes.get(40..44) == Some(b" EMF".as_slice()) {
        return Some(MetafileKind::Emf);
    }

    // Standard WMF: Type in {1, 2}, HeaderSize = 9 (18 bytes / 2),
    // Version = 0x0300 (Windows 3.0+ format).
    if bytes.len() >= 18 {
        let type_u16 = read_u16_le(bytes, 0).unwrap_or(0);
        let header_size = read_u16_le(bytes, 2).unwrap_or(0);
        let version = read_u16_le(bytes, 4).unwrap_or(0);
        if (type_u16 == 1 || type_u16 == 2) && header_size == 9 && version == 0x0300 {
            return Some(MetafileKind::WmfStandard);
        }
    }

    None
}

/// The encoding a lifted bitmap is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RasterFormat {
    /// A complete BMP file: `BITMAPFILEHEADER`, DIB header, palette, pixels.
    Bmp,
    /// A PNG stream, as an EMF+ image object carried it.
    Png,
    /// A JPEG stream, as an EMF+ image object carried it.
    Jpeg,
    /// A GIF stream, as an EMF+ image object carried it.
    Gif,
}

impl RasterFormat {
    /// The format `bytes` begin with, read from its signature; `None` when
    /// they begin with none of the four.
    #[must_use]
    pub fn sniff(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            Some(Self::Gif)
        } else if bytes.len() >= 14 && bytes.starts_with(b"BM") {
            Some(Self::Bmp)
        } else {
            None
        }
    }

    /// The media type a backend embeds the bytes under.
    #[must_use]
    pub fn media_type(self) -> &'static str {
        match self {
            Self::Bmp => "image/bmp",
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
        }
    }
}

/// A bitmap lifted out of a metafile, in the encoding it was found in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RasterImage {
    /// Which encoding `bytes` are in.
    pub format: RasterFormat,
    /// The complete file.
    pub bytes: Vec<u8>,
}

/// Top-level extraction entry. Detects the metafile flavour, dispatches
/// to the matching extractor, and returns the bitmap with its format.
/// Returns `None` when the input is not a recognised metafile, contains
/// no bitmap-bearing record, or the bytes found carry no known signature.
#[must_use]
pub fn extract_raster(bytes: &[u8]) -> Option<RasterImage> {
    let found = match detect_metafile_kind(bytes)? {
        MetafileKind::Emf => extract_raster_from_emf(bytes).ok()?,
        // Skip the 22-byte placeable header, then parse the standard WMF body.
        MetafileKind::WmfPlaceable => extract_raster_from_wmf(bytes.get(22..)?).ok()?,
        MetafileKind::WmfStandard => extract_raster_from_wmf(bytes).ok()?,
    };
    let format = RasterFormat::sniff(&found)?;
    Some(RasterImage {
        format,
        bytes: found,
    })
}

// -- Little-endian byte readers ------------------------------------------

#[inline]
pub(crate) fn read_u16_le(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

#[inline]
pub(crate) fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset.checked_add(4)?)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Build a complete BMP file from a DIB header (with any palette after it)
/// and a pixel buffer.
///
/// The DIB header is the bytes following the EMF/WMF record's
/// `offBmiSrc` field; the bits buffer is the bytes at `offBitsSrc`.
/// This helper prepends the 14-byte `BITMAPFILEHEADER` so the result
/// is a self-contained, decodable BMP.
pub(crate) fn build_bmp_file(dib_header: &[u8], dib_bits: &[u8]) -> Option<Vec<u8>> {
    // Need at least the 4-byte biSize prefix to know the actual DIB
    // header length (`BITMAPCOREHEADER` is 12, `BITMAPINFOHEADER` 40,
    // `BITMAPV4HEADER` 108, `BITMAPV5HEADER` 124).
    if dib_header.len() < 4 {
        return None;
    }
    let dib_size = read_u32_le(dib_header, 0)? as usize;
    if dib_size < 12 || dib_size > dib_header.len() {
        return None;
    }

    // The pixel offset counts the palette the bitmap's bit depth implies
    // (4 bytes per RGBQUAD entry, 3 per RGBTRIPLE for a core header).
    // Both are what the header states, so nothing is reserved by them.
    let palette_len = compute_palette_len(dib_header)?;
    let bits_offset = dib_size.checked_add(palette_len)?.checked_add(14)?;
    let file_size = bits_offset.checked_add(dib_bits.len())?;

    let mut out = Vec::with_capacity(14 + dib_header.len() + dib_bits.len());
    // BITMAPFILEHEADER (14 bytes):
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&u32::try_from(file_size).ok()?.to_le_bytes());
    out.extend_from_slice(&[0u8; 4]); // reserved1 + reserved2
    out.extend_from_slice(&u32::try_from(bits_offset).ok()?.to_le_bytes());
    // DIB header + palette (header in `dib_header[..]` already includes
    // any palette appended by EMF when cbBmiSrc > biSize):
    out.extend_from_slice(dib_header);
    // Pixel bits:
    out.extend_from_slice(dib_bits);
    Some(out)
}

/// The length in bytes of the palette following a DIB header.
pub(crate) fn compute_palette_len(dib_header: &[u8]) -> Option<usize> {
    let dib_size = read_u32_le(dib_header, 0)? as usize;
    if dib_size == 12 {
        // BITMAPCOREHEADER. Palette = 2^biBitCount entries x 3 bytes.
        // biBitCount at offset 10 (u16 within 12-byte header).
        let bpp = read_u16_le(dib_header, 10)? as usize;
        if bpp <= 8 {
            return Some(3 * (1usize << bpp));
        }
        return Some(0);
    }
    // BITMAPINFOHEADER family: palette uses RGBQUAD (4 bytes).
    // biBitCount at offset 14 (u16); biClrUsed at offset 32 (u32).
    let bpp = read_u16_le(dib_header, 14)? as usize;
    if bpp == 0 || bpp > 8 {
        return Some(0);
    }
    let used = read_u32_le(dib_header, 32)? as usize;
    let count = if used == 0 { 1usize << bpp } else { used };
    count.checked_mul(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_returns_none_for_empty() {
        assert_eq!(detect_metafile_kind(&[]), None);
    }

    #[test]
    fn detect_returns_none_for_random_bytes() {
        assert_eq!(detect_metafile_kind(b"hello world"), None);
    }

    #[test]
    fn detect_recognises_placeable_wmf_magic() {
        let mut bytes = vec![0u8; 22];
        bytes[0] = 0xD7;
        bytes[1] = 0xCD;
        bytes[2] = 0xC6;
        bytes[3] = 0x9A;
        assert_eq!(
            detect_metafile_kind(&bytes),
            Some(MetafileKind::WmfPlaceable)
        );
    }

    #[test]
    fn detect_recognises_emf_signature() {
        let mut bytes = vec![0u8; 44];
        bytes[0] = 0x01; // Type = EMR_HEADER
        bytes[40] = b' ';
        bytes[41] = b'E';
        bytes[42] = b'M';
        bytes[43] = b'F';
        assert_eq!(detect_metafile_kind(&bytes), Some(MetafileKind::Emf));
    }

    #[test]
    fn detect_recognises_standard_wmf_header() {
        // Type=1, HeaderSize=9, Version=0x0300
        let mut bytes = vec![0u8; 18];
        bytes[0] = 0x01; // Type
        bytes[2] = 0x09; // HeaderSize lo
        bytes[4] = 0x00; // Version lo
        bytes[5] = 0x03; // Version hi
        assert_eq!(
            detect_metafile_kind(&bytes),
            Some(MetafileKind::WmfStandard)
        );
    }

    #[test]
    fn build_bmp_file_assembles_header_and_bits() {
        // Minimal BITMAPINFOHEADER (40 bytes), 1x1 24bpp pixel.
        let mut dib = vec![0u8; 40];
        dib[0] = 40; // biSize = 40
        dib[4] = 1; // biWidth = 1
        dib[8] = 1; // biHeight = 1
        dib[12] = 1; // biPlanes = 1
        dib[14] = 24; // biBitCount = 24
        let bits = vec![0xFFu8, 0x00, 0x00, 0x00]; // 1 BGR pixel padded to DWORD
        let bmp = build_bmp_file(&dib, &bits).expect("BMP build");
        assert_eq!(&bmp[..2], b"BM");
        // file size = 14 + 40 + 4 = 58
        assert_eq!(read_u32_le(&bmp, 2), Some(58));
        // bits offset = 14 + 40 = 54
        assert_eq!(read_u32_le(&bmp, 10), Some(54));
        // Trailing bytes should be the bits we passed in.
        assert_eq!(&bmp[54..], &bits[..]);
    }

    #[test]
    fn each_raster_signature_is_told_apart() {
        assert_eq!(
            RasterFormat::sniff(b"\x89PNG\r\n\x1a\n...."),
            Some(RasterFormat::Png)
        );
        assert_eq!(
            RasterFormat::sniff(&[0xFF, 0xD8, 0xFF, 0xE0]),
            Some(RasterFormat::Jpeg)
        );
        assert_eq!(RasterFormat::sniff(b"GIF89a.."), Some(RasterFormat::Gif));
        assert_eq!(
            RasterFormat::sniff(b"BM............"),
            Some(RasterFormat::Bmp)
        );
        // Two bytes of `BM` are not yet a file header.
        assert_eq!(RasterFormat::sniff(b"BM"), None);
        assert_eq!(RasterFormat::sniff(b"not an image"), None);
    }

    #[test]
    fn a_reader_past_the_end_reads_nothing() {
        assert_eq!(read_u32_le(&[1, 2, 3], 0), None);
        assert_eq!(read_u16_le(&[1, 2], usize::MAX), None);
    }
}
