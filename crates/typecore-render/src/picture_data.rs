//! A picture file's format, pixel size and resolution, read from its header.
//!
//! Render reads what it needs to place a picture from the header: the size
//! in pixels and the resolution the file states, which sets the size a tile
//! is laid at (SlideGlance 1's `image_pixels.rs` header readers). It decodes
//! pixels only where PowerPoint draws other pixels than the file's: a 2 by 2
//! truecolour picture is replaced by the one colour PowerPoint draws it as
//! ([`crate::pixels::averaged`]).

use std::borrow::Cow;
use std::sync::Arc;

use typecore_draw::{ImageData, ImageFormat, SvgOrigin};
use typecore_emf::{detect_metafile_kind, extract_raster, to_svg_within};
use typecore_image::{tiff_header, webp_header};

use crate::page_work::PageWork;
use crate::svg_picture::SvgFile;

/// The resolution PowerPoint 16.113.4 lays a picture at when its file states
/// none: a 64 px PNG with no `pHYs` tiled at 75 % by 50 % made tiles 32 by
/// 21.3 px (`SlideGlance/slideglance:testing/corpus/decks/probes/effects.pptx` slide 42), which is
/// 64 px at 144 dpi.
pub const UNSTATED_DPI: f64 = 144.0;

/// A picture file the renderer can place.
#[derive(Clone, Debug, PartialEq)]
pub struct PictureData {
    pub image: ImageData,
    /// The resolution the file states, in dots per inch along x and y.
    pub dpi: Option<(f64, f64)>,
}

impl PictureData {
    /// The picture `bytes` hold, as PowerPoint draws it: a truecolour
    /// picture of 2 by 2 pixels becomes the one colour of its four pixels'
    /// mean, at the same size. A TIFF's and a WebP's header is read by
    /// `typecore-image`. `None` for a format whose size this module does
    /// not read (a metafile, an SVG) or a header it cannot.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        Self::read_shared(&Arc::from(bytes))
    }

    /// [`PictureData::read`] of bytes held in an `Arc`, which the picture shares: a picture
    /// drawn again from the document's own bytes keeps their address, so the raster's cache of
    /// decoded pictures finds the hash of them it has made.
    pub fn read_shared(shared: &Arc<[u8]>) -> Option<Self> {
        let bytes: &[u8] = shared;
        let (format, (width, height), dpi, averaged) =
            if let Some((w, h, truecolour)) = png_header(bytes) {
                (
                    ImageFormat::Png,
                    (w, h),
                    png_dpi(bytes),
                    truecolour && (w, h) == (2, 2),
                )
            } else if let Some(size) = jpeg_size(bytes) {
                (ImageFormat::Jpeg, size, jfif_dpi(bytes), size == (2, 2))
            } else if let Some(size) = gif_size(bytes) {
                (ImageFormat::Gif, size, None, false)
            } else if let Some(size) = bmp_size(bytes) {
                (ImageFormat::Bmp, size, None, false)
            } else {
                let header = tiff_header(bytes).or_else(|| webp_header(bytes))?;
                (
                    header.format,
                    (header.width, header.height),
                    header.dpi,
                    false,
                )
            };
        if width == 0 || height == 0 {
            return None;
        }
        let image = ImageData {
            format,
            bytes: Arc::clone(shared),
            width,
            height,
        };
        // A file the decoder cannot read keeps its own bytes, which every
        // backend then fails on alike.
        let image = if averaged {
            crate::pixels::averaged(&image).unwrap_or(image)
        } else {
            image
        };
        Some(Self { image, dpi })
    }

    /// The picture of `shared`, bytes whose format no reader here recognises: drawn as a
    /// white box that a raster reports ([`ImageFormat::Unread`]), as PowerPoint 16.114 draws
    /// a picture part whose header does not read (measured). It states no resolution.
    #[must_use]
    pub fn unread(shared: &Arc<[u8]>) -> Self {
        Self {
            image: ImageData::unread(Arc::clone(shared)),
            dpi: None,
        }
    }

    /// The SVG file `shared` from `origin` as a picture, as PowerPoint draws it ([`SvgFile`]), at
    /// its intrinsic size in px (96 dots per inch). A file that is no markup is a picture that
    /// cannot be shown ([`PictureData::unread`]); `None` for a document that is no SVG, of which
    /// nothing is drawn.
    pub fn svg(shared: &Arc<[u8]>, origin: SvgOrigin) -> Option<Self> {
        let (source, (width, height)) = match SvgFile::read(shared) {
            SvgFile::Document { source, size } => (source, size),
            SvgFile::Unread => return Some(Self::unread(shared)),
            SvgFile::Other => return None,
        };
        let bytes = match source {
            Cow::Borrowed(_) => Arc::clone(shared),
            Cow::Owned(rewritten) => Arc::from(rewritten),
        };
        Some(Self {
            image: ImageData {
                format: ImageFormat::Svg(origin),
                bytes,
                width,
                height,
            },
            dpi: Some((96.0, 96.0)),
        })
    }

    /// An EMF or WMF picture: the SVG its records play to, which draws the
    /// whole picture; failing that, the bitmap a bitmap-wrapping metafile
    /// carries (`typecore-emf`). `None` for bytes that are no metafile,
    /// or one neither plays nor holds a bitmap. The bytes its records draw
    /// are taken from `work`, and one that draws more than is left does not
    /// play.
    pub fn metafile(bytes: &[u8], work: &mut PageWork) -> Option<Self> {
        detect_metafile_kind(bytes)?;
        let mut left = work.left();
        let svg = to_svg_within(bytes, &mut left);
        work.take(work.left() - left);
        if let Some(played) = svg
            .ok()
            .and_then(|svg| Self::svg(&Arc::from(svg), SvgOrigin::Metafile))
        {
            return Some(played);
        }
        let raster = extract_raster(bytes)?;
        Self::read(&raster.bytes)
    }

    /// The size the picture is laid at when nothing scales it, in px: its
    /// pixels at the resolution its file states, and at [`UNSTATED_DPI`]
    /// where it states none.
    pub fn natural_size(&self) -> (f64, f64) {
        let (dpi_x, dpi_y) = self.dpi.unwrap_or((UNSTATED_DPI, UNSTATED_DPI));
        (
            f64::from(self.image.width) * 96.0 / dpi_x,
            f64::from(self.image.height) * 96.0 / dpi_y,
        )
    }
}

/// A picture file's size: its pixels, and the size it is laid at when nothing scales it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureSize {
    /// Pixels across and down.
    pub pixels: (u32, u32),
    /// The size it is laid at when nothing scales it, in px at 96 per inch: its pixels at the
    /// resolution its file states, at 144 per inch where it states none (measured in
    /// PowerPoint 16.114: a 400 by 200 px PNG with no `pHYs` is 2.78 by 1.39 in at 100 %).
    pub natural: (f64, f64),
}

/// The size of the picture file `bytes` hold; `None` for a file whose size the renderer does
/// not read.
#[must_use]
pub fn picture_size(bytes: &[u8]) -> Option<PictureSize> {
    PictureData::read(bytes).map(|data| PictureSize {
        pixels: (data.image.width, data.image.height),
        natural: data.natural_size(),
    })
}

/// A PNG's width, height and whether it is truecolour (grey, grey and
/// alpha, RGB or RGBA at 8 or 16 bits a channel), from its `IHDR`, which
/// the format puts first.
fn png_header(bytes: &[u8]) -> Option<(u32, u32, bool)> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if bytes.get(..8)? != SIGNATURE || bytes.get(12..16)? != b"IHDR" {
        return None;
    }
    let word = |at: usize| -> Option<u32> {
        Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    };
    let bit_depth = *bytes.get(24)?;
    let colour_type = *bytes.get(25)?;
    let truecolour = matches!(colour_type, 0 | 2 | 4 | 6) && matches!(bit_depth, 8 | 16);
    Some((word(16)?, word(20)?, truecolour))
}

/// A PNG's `pHYs` resolution in dots per inch, when it states one per metre:
/// PowerPoint 16.113.4 lays the picture at the whole number of dots per inch
/// nearest the pixels per metre it states (3779 and 3780 at 96, 2834 at 72,
/// 4000 at 102; `testing/powerpoint-probes/picture-tile`). One that rounds to
/// none states no resolution.
fn png_dpi(bytes: &[u8]) -> Option<(f64, f64)> {
    let mut at: usize = 8;
    loop {
        let header = bytes.get(at..at.checked_add(8)?)?;
        let len = usize::try_from(u32::from_be_bytes(header.get(..4)?.try_into().ok()?)).ok()?;
        let kind = header.get(4..8)?;
        if kind == b"IDAT" || kind == b"IEND" {
            return None;
        }
        let body_start = at.checked_add(8)?;
        let body = bytes.get(body_start..body_start.checked_add(len)?)?;
        if kind == b"pHYs" && len == 9 {
            let word = |i: usize| -> Option<f64> {
                Some(f64::from(u32::from_be_bytes(
                    body.get(i..i + 4)?.try_into().ok()?,
                )))
            };
            // Unit 1 is the metre; 0 states only the pixels' aspect.
            let (x, y) = ((word(0)? * 0.0254).round(), (word(4)? * 0.0254).round());
            return (*body.get(8)? == 1 && x > 0.0 && y > 0.0).then_some((x, y));
        }
        at = body_start.checked_add(len)?.checked_add(4)?;
    }
}

/// A JPEG's width and height, from the first frame header among its
/// segments.
fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    let mut at: usize = 2;
    loop {
        let (&0xFF, &marker) = (bytes.get(at)?, bytes.get(at.checked_add(1)?)?) else {
            return None;
        };
        // Fill bytes before a marker.
        if marker == 0xFF {
            at += 1;
            continue;
        }
        let length = usize::from(u16::from_be_bytes([
            *bytes.get(at + 2)?,
            *bytes.get(at + 3)?,
        ]));
        let is_frame = (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
        if is_frame {
            let height = u16::from_be_bytes([*bytes.get(at + 5)?, *bytes.get(at + 6)?]);
            let width = u16::from_be_bytes([*bytes.get(at + 7)?, *bytes.get(at + 8)?]);
            return Some((u32::from(width), u32::from(height)));
        }
        at = at.checked_add(2 + length)?;
    }
}

/// A JPEG's JFIF density in dots per inch, when it states one per inch or
/// per centimetre. PowerPoint 16.113.4 keeps a density per centimetre
/// unrounded: 37 and 38 lay the picture at 93.98 and 96.52 dpi
/// (`testing/powerpoint-probes/picture-tile`).
fn jfif_dpi(bytes: &[u8]) -> Option<(f64, f64)> {
    let app0 = bytes.get(2..20)?;
    if app0[0] != 0xFF || app0[1] != 0xE0 || &app0[4..9] != b"JFIF\0" {
        return None;
    }
    let x = f64::from(u16::from_be_bytes([app0[12], app0[13]]));
    let y = f64::from(u16::from_be_bytes([app0[14], app0[15]]));
    match app0[11] {
        1 if x > 0.0 && y > 0.0 => Some((x, y)),
        2 if x > 0.0 && y > 0.0 => Some((x * 2.54, y * 2.54)),
        _ => None,
    }
}

/// A GIF's logical screen width and height.
fn gif_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let head = bytes.get(..10)?;
    if &head[..6] != b"GIF87a" && &head[..6] != b"GIF89a" {
        return None;
    }
    Some((
        u32::from(u16::from_le_bytes([head[6], head[7]])),
        u32::from(u16::from_le_bytes([head[8], head[9]])),
    ))
}

/// A BMP's width and height from its info header; a bottom-up bitmap
/// states a negative height.
fn bmp_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.get(..2)? != b"BM" {
        return None;
    }
    let word = |at: usize| -> Option<i32> {
        Some(i32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    };
    Some((word(18)?.unsigned_abs(), word(22)?.unsigned_abs()))
}

#[cfg(test)]
mod tests {
    use typecore_draw::Alpha;

    use super::*;
    use crate::test_support::{encoded_png, pixels_of, png};

    #[test]
    fn a_picture_read_from_shared_bytes_shares_them() {
        let shared: Arc<[u8]> = Arc::from(png(64, 48, 8, 6, None));
        let data = PictureData::read_shared(&shared).expect("a PNG");
        assert!(
            Arc::ptr_eq(&data.image.bytes, &shared),
            "no copy of the file"
        );
        assert_eq!(PictureData::read(&shared), Some(data));
    }

    #[test]
    fn a_png_states_its_size_and_resolution() {
        assert_eq!(
            picture_size(&png(400, 200, 8, 6, None)),
            Some(PictureSize {
                pixels: (400, 200),
                natural: (400.0 * 96.0 / 144.0, 200.0 * 96.0 / 144.0),
            })
        );
        let data = PictureData::read(&png(64, 48, 8, 6, Some(3780))).expect("a PNG");
        assert_eq!(data.image.format, ImageFormat::Png);
        assert_eq!((data.image.width, data.image.height), (64, 48));
        assert_eq!(data.dpi, Some((96.0, 96.0)));
    }

    /// The resolutions PowerPoint 16.113.4 drew the probe picture's tiles at
    /// (`testing/powerpoint-probes/picture-tile/readings.json`, the `res-` cases).
    #[test]
    fn a_png_lays_at_the_whole_dots_per_inch_nearest_its_pixels_per_metre() {
        for (ppm, dpi) in [
            (3779, 96.0),
            (3780, 96.0),
            (2834, 72.0),
            (2835, 72.0),
            (3937, 100.0),
            (3938, 100.0),
            (4000, 102.0),
            (5905, 150.0),
            (11811, 300.0),
        ] {
            let data = PictureData::read(&png(40, 20, 8, 6, Some(ppm))).expect("a PNG");
            assert_eq!(data.dpi, Some((dpi, dpi)), "{ppm} pixels per metre");
        }
        let none = PictureData::read(&png(40, 20, 8, 6, Some(19))).expect("a PNG");
        assert_eq!(none.dpi, None, "19 pixels per metre round to no resolution");
    }

    #[test]
    fn a_jpeg_density_per_centimetre_is_kept_unrounded() {
        let jfif = |units: u8, density: u16| {
            let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 16];
            bytes.extend_from_slice(b"JFIF\0");
            bytes.extend_from_slice(&[1, 1, units]);
            bytes.extend_from_slice(&density.to_be_bytes());
            bytes.extend_from_slice(&density.to_be_bytes());
            bytes.extend_from_slice(&[0, 0]);
            bytes
        };
        let close = |got: Option<(f64, f64)>, want: f64| {
            got.is_some_and(|(x, y)| (x - want).abs() < 1e-9 && (y - want).abs() < 1e-9)
        };
        assert!(close(jfif_dpi(&jfif(2, 37)), 93.98));
        assert!(close(jfif_dpi(&jfif(2, 38)), 96.52));
        assert!(close(jfif_dpi(&jfif(1, 150)), 150.0));
    }

    #[test]
    fn a_picture_stating_no_resolution_is_laid_at_144_dpi() {
        let data = PictureData::read(&png(64, 48, 8, 2, None)).expect("a PNG");
        assert_eq!(
            data.natural_size(),
            (64.0 * 96.0 / 144.0, 48.0 * 96.0 / 144.0)
        );
    }

    /// Red, green, blue and white, which PowerPoint draws as `#808080`.
    fn four_colour_png(colour: png::ColorType, data: &[u8]) -> Vec<u8> {
        encoded_png(2, 2, colour, png::BitDepth::Eight, data)
    }

    #[test]
    fn only_a_truecolour_two_by_two_is_averaged() {
        let rgb = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255];
        let data = PictureData::read(&four_colour_png(png::ColorType::Rgb, &rgb)).expect("a PNG");
        assert_eq!(data.image.format, ImageFormat::Rgba8(Alpha::Straight));
        assert_eq!((data.image.width, data.image.height), (2, 2));
        assert_eq!(pixels_of(&data.image), vec![[128, 128, 128, 255]; 4]);
        // A palette PNG keeps its pixels, as does every other size.
        let mut palette = four_colour_png(png::ColorType::Rgb, &rgb);
        palette[25] = 3;
        let kept = PictureData::read(&palette).expect("a PNG");
        assert_eq!(kept.image.format, ImageFormat::Png);
        let kept = PictureData::read(&png(3, 3, 8, 2, None)).expect("a PNG");
        assert_eq!(kept.image.format, ImageFormat::Png);
        // A grey PNG of 1 or 4 bits keeps its pixels too.
        for depth in [1, 4] {
            let low = PictureData::read(&png(2, 2, depth, 0, None)).expect("a PNG");
            assert_eq!(low.image.format, ImageFormat::Png, "{depth}");
        }
    }

    /// A PNG's chunks with `pHYs` third: before it a chunk of 4 bytes and
    /// one of `len` bytes stating `stated` as its length.
    fn chunks(stated: u32, len: usize) -> Vec<u8> {
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk = |kind: &[u8], body: &[u8], stated: u32| {
            png.extend_from_slice(&stated.to_be_bytes());
            png.extend_from_slice(kind);
            png.extend_from_slice(body);
            png.extend_from_slice(&[0; 4]);
        };
        chunk(b"IHDR", &[0; 4], 4);
        chunk(b"tEXt", &vec![b'a'; len], stated);
        let mut phys = 3780_u32.to_be_bytes().to_vec();
        phys.extend_from_slice(&7560_u32.to_be_bytes());
        phys.push(1);
        chunk(b"pHYs", &phys, 9);
        png
    }

    /// The resolution is read past the chunks before it, and a chunk stating
    /// a length longer than the bytes there are, up to `u32::MAX`, ends the
    /// walk with no resolution instead of overflowing an offset.
    #[test]
    fn a_png_resolution_is_read_past_its_chunks_and_a_long_length_ends_the_walk() {
        assert_eq!(png_dpi(&chunks(3, 3)), Some((96.0, 192.0)));
        for stated in [1_000, u32::MAX - 7, u32::MAX] {
            assert_eq!(png_dpi(&chunks(stated, 3)), None, "{stated}");
        }
    }

    #[test]
    fn a_jpeg_states_its_frame_size_and_jfif_density() {
        let mut jpeg = vec![0xFF, 0xD8];
        // APP0 JFIF, 72 by 72 dots per inch.
        jpeg.extend_from_slice(&[0xFF, 0xE0, 0, 16]);
        jpeg.extend_from_slice(b"JFIF\0");
        jpeg.extend_from_slice(&[1, 1, 1, 0, 72, 0, 72, 0, 0]);
        // SOF0: precision, height 30, width 40.
        jpeg.extend_from_slice(&[0xFF, 0xC0, 0, 11, 8, 0, 30, 0, 40, 3, 0, 0, 0, 0]);
        let data = PictureData::read(&jpeg).expect("a JPEG");
        assert_eq!(data.image.format, ImageFormat::Jpeg);
        assert_eq!((data.image.width, data.image.height), (40, 30));
        assert_eq!(data.dpi, Some((72.0, 72.0)));
    }

    #[test]
    fn gif_and_bmp_state_their_sizes() {
        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&[5, 0, 7, 0]);
        let data = PictureData::read(&gif).expect("a GIF");
        assert_eq!(
            (data.image.format, data.image.width, data.image.height),
            (ImageFormat::Gif, 5, 7)
        );
        let mut bmp = b"BM".to_vec();
        bmp.extend_from_slice(&[0; 16]);
        bmp.extend_from_slice(&3i32.to_le_bytes());
        bmp.extend_from_slice(&(-4i32).to_le_bytes());
        let data = PictureData::read(&bmp).expect("a BMP");
        assert_eq!(
            (data.image.format, data.image.width, data.image.height),
            (ImageFormat::Bmp, 3, 4)
        );
    }

    #[test]
    fn an_unknown_file_or_an_empty_picture_is_not_read() {
        assert_eq!(PictureData::read(b"not a picture"), None);
        assert_eq!(PictureData::read(&png(0, 4, 8, 2, None)), None);
    }
}
