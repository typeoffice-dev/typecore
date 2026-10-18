//! TIFF: the file's first image, stripped or tiled, chunky or planar,
//! uncompressed or compressed with PackBits, LZW, Deflate or CCITT fax.
//!
//! Grey at 1, 2, 4, 8 or 16 bits, grey with alpha, RGB and RGBA at 8 or 16
//! bits, and CMYK at 8 or 16 bits (with or without alpha) converted to RGB.
//! An associated (premultiplied) alpha is divided back out. A palette TIFF
//! is expanded through its colour map ([`crate::tiff_palette`]) and a
//! JPEG-compressed one is decoded stream by stream on the workspace's scalar
//! JPEG path ([`crate::tiff_jpeg`]). Refused: YCbCr and Lab samples outside
//! JPEG, and signed or floating-point samples.

use std::io::Cursor;

use tiff::decoder::{Decoder, DecodingResult, Limits};
use tiff::tags::Tag;
use tiff::{ColorType, TiffError};

use crate::{
    ImageError, MAX_PIXELS, Pixels, Samples, check_size, tiff_jpeg, tiff_palette, unpremultiply,
};

/// `PlanarConfiguration` 2: each sample in a plane of its own.
const PLANAR: u16 = 2;
/// `ExtraSamples` 1: the extra sample is an associated (premultiplied) alpha.
const ASSOCIATED_ALPHA: u16 = 1;

pub(crate) fn decode(bytes: &[u8]) -> Result<Pixels, ImageError> {
    let malformed = |e: TiffError| ImageError::Malformed(e.to_string());
    let mut decoder = Decoder::new(Cursor::new(bytes)).map_err(malformed)?;
    let (width, height) = decoder.dimensions().map_err(malformed)?;
    check_size(width, height)?;
    if decoder
        .find_tag_unsigned::<u16>(Tag::Compression)
        .map_err(malformed)?
        == Some(tiff_jpeg::JPEG)
    {
        return tiff_jpeg::decode(bytes);
    }
    if decoder
        .find_tag_unsigned::<u16>(Tag::PhotometricInterpretation)
        .map_err(malformed)?
        == Some(tiff_palette::RGB_PALETTE)
    {
        return tiff_palette::decode(bytes);
    }
    let mut limits = Limits::default();
    // Eight bytes a pixel is a 16-bit RGBA or CMYK picture at the budget;
    // a picture needing more (16-bit CMYK with alpha) is refused.
    limits.decoding_buffer_size = usize::try_from(MAX_PIXELS * 8).unwrap_or(usize::MAX);
    let mut decoder = decoder.with_limits(limits);
    let colour = decoder.colortype().map_err(malformed)?;
    let planar = decoder
        .find_tag_unsigned::<u16>(Tag::PlanarConfiguration)
        .map_err(malformed)?
        == Some(PLANAR);
    let associated = decoder
        .find_tag_unsigned_vec::<u16>(Tag::ExtraSamples)
        .map_err(malformed)?
        .is_some_and(|extra| extra.first() == Some(&ASSOCIATED_ALPHA));
    let mut result = DecodingResult::U8(Vec::new());
    let layout = decoder
        .read_image_to_buffer(&mut result)
        .map_err(malformed)?;
    let layout_of = Layout {
        pixels: width as usize * height as usize,
        width: width as usize,
        planar,
    };
    let rgba = match (colour, result) {
        (ColorType::Gray(bits @ (1 | 2 | 4)), DecodingResult::U8(v)) => {
            Samples::Eight(packed_grey(&v, bits, &layout_of)?)
        }
        (colour, DecodingResult::U8(v)) => {
            check_complete(v.len(), layout.complete_len)?;
            let mut out = widen(&v, colour, 8, &layout_of)?;
            if associated {
                out = out
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(unpremultiply)
                    .collect();
            }
            Samples::Eight(out)
        }
        (colour, DecodingResult::U16(v)) => {
            check_complete(v.len() * 2, layout.complete_len)?;
            let mut out = widen(&v, colour, 16, &layout_of)?;
            if associated {
                out = out
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(unpremultiply16)
                    .collect();
            }
            Samples::Sixteen(out)
        }
        _ => {
            return Err(ImageError::Malformed(String::from(
                "signed or floating-point samples",
            )));
        }
    };
    Ok(Pixels {
        width,
        height,
        samples: rgba,
    })
}

/// The image's shape, which a sample is found in.
struct Layout {
    pixels: usize,
    width: usize,
    planar: bool,
}

/// Refuses a buffer holding less than the whole image: the planes of a
/// planar image the decoder could not fit.
fn check_complete(read: usize, complete: usize) -> Result<(), ImageError> {
    if read < complete {
        return Err(ImageError::Malformed(String::from(
            "the image's planes do not fit the budget",
        )));
    }
    Ok(())
}

/// A sample type of 8 or 16 bits.
trait Sample: Copy {
    const MAX: Self;
    fn wide(self) -> u32;
    fn narrow(v: u32) -> Self;
}

impl Sample for u8 {
    const MAX: Self = u8::MAX;
    fn wide(self) -> u32 {
        u32::from(self)
    }
    fn narrow(v: u32) -> Self {
        u8::try_from(v).unwrap_or(u8::MAX)
    }
}

impl Sample for u16 {
    const MAX: Self = u16::MAX;
    fn wide(self) -> u32 {
        u32::from(self)
    }
    fn narrow(v: u32) -> Self {
        u16::try_from(v).unwrap_or(u16::MAX)
    }
}

/// Samples of `colour` (8 or 16 bits each, chunky or planar) widened to
/// RGBA.
fn widen<T: Sample>(
    samples: &[T],
    colour: ColorType,
    depth: u8,
    layout: &Layout,
) -> Result<Vec<T>, ImageError> {
    let channels = match colour {
        ColorType::Gray(d) if d == depth => 1,
        // A grey image with alpha reads as two bands.
        ColorType::GrayA(d)
        | ColorType::Multiband {
            bit_depth: d,
            num_samples: 2,
        } if d == depth => 2,
        ColorType::RGB(d) if d == depth => 3,
        ColorType::RGBA(d) | ColorType::CMYK(d) if d == depth => 4,
        ColorType::CMYKA(d) if d == depth => 5,
        other => {
            return Err(ImageError::Malformed(format!(
                "{other:?} samples are not decoded"
            )));
        }
    };
    let cmyk = matches!(colour, ColorType::CMYK(_) | ColorType::CMYKA(_));
    if samples.len() < layout.pixels * channels {
        return Err(ImageError::Malformed(String::from(
            "fewer samples than pixels",
        )));
    }
    let at = |px: usize, c: usize| {
        if layout.planar {
            samples[c * layout.pixels + px]
        } else {
            samples[px * channels + c]
        }
    };
    let mut out = Vec::with_capacity(layout.pixels * 4);
    for px in 0..layout.pixels {
        let s = |c| at(px, c);
        let pixel = match (channels, cmyk) {
            (1, _) => [s(0), s(0), s(0), T::MAX],
            (2, _) => [s(0), s(0), s(0), s(1)],
            (3, _) => [s(0), s(1), s(2), T::MAX],
            (4, false) => [s(0), s(1), s(2), s(3)],
            (4, true) => cmyk_to_rgba(s(0), s(1), s(2), s(3), T::MAX),
            _ => cmyk_to_rgba(s(0), s(1), s(2), s(3), s(4)),
        };
        out.extend_from_slice(&pixel);
    }
    Ok(out)
}

/// One CMYK pixel as RGB, each colour `(max - c) * (max - k) / max`
/// rounded to the nearest level.
fn cmyk_to_rgba<T: Sample>(c: T, m: T, y: T, k: T, alpha: T) -> [T; 4] {
    let max = T::MAX.wide();
    let ink = |v: T| T::narrow(((max - v.wide()) * (max - k.wide()) + max / 2) / max);
    [ink(c), ink(m), ink(y), alpha]
}

/// One sample of `bits` bits from rows of packed samples, the first in
/// the high bits of each byte and each row starting on a byte.
fn packed(row_bytes: &[u8], x: usize, bits: u8) -> u8 {
    let bit = x * usize::from(bits);
    let byte = row_bytes.get(bit / 8).copied().unwrap_or(0);
    let shift = 8 - usize::from(bits) - bit % 8;
    (byte >> shift) & ((1u8 << bits) - 1)
}

/// The packed samples of each row of a one-sample image, `bits` each.
fn packed_rows(v: &[u8], bits: u8, layout: &Layout) -> Result<Vec<u8>, ImageError> {
    let stride = (layout.width * usize::from(bits)).div_ceil(8);
    let rows = layout.pixels / layout.width.max(1);
    if v.len() < stride * rows {
        return Err(ImageError::Malformed(String::from(
            "fewer samples than pixels",
        )));
    }
    let mut out = Vec::with_capacity(layout.pixels);
    for row in v.chunks_exact(stride.max(1)).take(rows) {
        out.extend((0..layout.width).map(|x| packed(row, x, bits)));
    }
    Ok(out)
}

/// Grey at 1, 2 or 4 bits, each level stretched over 0 to 255.
fn packed_grey(v: &[u8], bits: u8, layout: &Layout) -> Result<Vec<u8>, ImageError> {
    let top = u32::from((1u8 << bits) - 1);
    Ok(packed_rows(v, bits, layout)?
        .into_iter()
        .flat_map(|level| {
            let g = u8::try_from((u32::from(level) * 255 + top / 2) / top).unwrap_or(u8::MAX);
            [g, g, g, u8::MAX]
        })
        .collect())
}

/// One premultiplied 16-bit pixel with its colour divided back out of its
/// alpha, rounded to the nearest level; a transparent pixel stays black.
fn unpremultiply16(px: &[u16; 4]) -> [u16; 4] {
    let a = px[3];
    if a == 0 {
        return [0, 0, 0, 0];
    }
    let channel = |i: usize| {
        let c = u32::from(px[i]);
        u16::try_from((c * 65_535 + u32::from(a) / 2) / u32::from(a)).unwrap_or(u16::MAX)
    };
    [channel(0), channel(1), channel(2), a]
}
