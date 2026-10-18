//! A JPEG-compressed TIFF (`Compression` 7): each strip or tile is a JPEG
//! stream, cut from the file by its offset and byte count and decoded on the
//! workspace's scalar JPEG path ([`crate::from_jpeg`]'s decoder settings).
//!
//! The `tiff` crate decodes these only through its own `jpeg` feature, which
//! turns on the JPEG decoder's SIMD paths for the whole graph, so the streams
//! are decoded here instead. A stream may leave its tables out and rely on
//! the directory's `JPEGTables`, which are then put in front of it (TIFF
//! Technical Note 2). The samples are YCbCr (`PhotometricInterpretation` 6),
//! RGB (2) or grey (1), chunky; old-style JPEG (`Compression` 6) is refused.

use std::io::Cursor;

use tiff::TiffError;
use tiff::decoder::Decoder;
use tiff::tags::Tag;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::{ImageError, MAX_SIDE, Pixels, Samples, check_size};

/// `Compression` 7: JPEG, one stream a strip or tile.
pub(crate) const JPEG: u16 = 7;

/// The colour of the samples a stream holds.
#[derive(Clone, Copy)]
enum Photometric {
    Grey,
    Rgb,
    YCbCr,
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Pixels, ImageError> {
    let malformed = |e: TiffError| ImageError::Malformed(e.to_string());
    let mut decoder = Decoder::new(Cursor::new(bytes)).map_err(malformed)?;
    let (width, height) = decoder.dimensions().map_err(malformed)?;
    check_size(width, height)?;
    let photometric = match decoder
        .find_tag_unsigned::<u16>(Tag::PhotometricInterpretation)
        .map_err(malformed)?
    {
        Some(1) => Photometric::Grey,
        Some(2) => Photometric::Rgb,
        Some(6) => Photometric::YCbCr,
        other => {
            return Err(ImageError::Malformed(format!(
                "JPEG samples of photometric interpretation {other:?}"
            )));
        }
    };
    if decoder
        .find_tag_unsigned::<u16>(Tag::PlanarConfiguration)
        .map_err(malformed)?
        == Some(2)
    {
        return Err(ImageError::Malformed(String::from("planar JPEG samples")));
    }
    let tables = decoder
        .find_tag_unsigned_vec::<u8>(Tag::JPEGTables)
        .map_err(malformed)?;
    let tiled = decoder
        .find_tag_unsigned::<u32>(Tag::TileWidth)
        .map_err(malformed)?;
    let (chunk_w, chunk_h, offsets, counts) = match tiled {
        Some(tile_w) => (
            tile_w,
            decoder.get_tag_u32(Tag::TileLength).map_err(malformed)?,
            decoder
                .get_tag_u64_vec(Tag::TileOffsets)
                .map_err(malformed)?,
            decoder
                .get_tag_u64_vec(Tag::TileByteCounts)
                .map_err(malformed)?,
        ),
        None => (
            width,
            decoder
                .find_tag_unsigned::<u32>(Tag::RowsPerStrip)
                .map_err(malformed)?
                .unwrap_or(height)
                .min(height),
            decoder
                .get_tag_u64_vec(Tag::StripOffsets)
                .map_err(malformed)?,
            decoder
                .get_tag_u64_vec(Tag::StripByteCounts)
                .map_err(malformed)?,
        ),
    };
    if chunk_w == 0 || chunk_h == 0 {
        return Err(ImageError::Malformed(String::from(
            "an empty strip or tile",
        )));
    }
    let across = width.div_ceil(chunk_w) as usize;
    let down = height.div_ceil(chunk_h) as usize;
    if offsets.len() < across * down || counts.len() < across * down {
        return Err(ImageError::Malformed(String::from(
            "fewer strips or tiles than the image needs",
        )));
    }
    let (w, h) = (width as usize, height as usize);
    let mut out = vec![0u8; w * h * 4];
    for (n, (&offset, &count)) in offsets.iter().zip(&counts).take(across * down).enumerate() {
        let stream = slice(bytes, offset, count)?;
        let chunk = decode_stream(&spliced(tables.as_deref(), stream), photometric)?;
        let (x0, y0) = (
            (n % across) * chunk_w as usize,
            (n / across) * chunk_h as usize,
        );
        // A tile at the right or bottom edge holds padding past the image.
        let rows = chunk.height.min(h - y0);
        let cols = chunk.width.min(w - x0);
        for row in 0..rows {
            let from = row * chunk.width * 4;
            let to = ((y0 + row) * w + x0) * 4;
            out[to..to + cols * 4].copy_from_slice(&chunk.rgba[from..from + cols * 4]);
        }
    }
    Ok(Pixels {
        width,
        height,
        samples: Samples::Eight(out),
    })
}

/// The `count` bytes of `bytes` from `offset`.
fn slice(bytes: &[u8], offset: u64, count: u64) -> Result<&[u8], ImageError> {
    let start = usize::try_from(offset).ok();
    let end = start
        .zip(usize::try_from(count).ok())
        .and_then(|(s, c)| s.checked_add(c));
    start
        .zip(end)
        .and_then(|(s, e)| bytes.get(s..e))
        .ok_or_else(|| ImageError::Malformed(String::from("a strip or tile past the file's end")))
}

/// `stream` with the directory's `tables` in front of it: the tables'
/// stream without its end-of-image marker, then the strip's without its
/// start-of-image marker.
fn spliced(tables: Option<&[u8]>, stream: &[u8]) -> Vec<u8> {
    const SOI: &[u8] = &[0xFF, 0xD8];
    const EOI: &[u8] = &[0xFF, 0xD9];
    match tables {
        Some(t) if t.starts_with(SOI) && t.ends_with(EOI) && stream.starts_with(SOI) => {
            [&t[..t.len() - 2], &stream[2..]].concat()
        }
        _ => stream.to_vec(),
    }
}

/// One decoded strip or tile.
struct Chunk {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

/// A JPEG stream of `photometric` samples decoded to RGBA. A stream of
/// three components that names no colour of its own is taken as YCbCr by
/// the decoder, so an RGB one is read without its colour converted and
/// widened here.
fn decode_stream(stream: &[u8], photometric: Photometric) -> Result<Chunk, ImageError> {
    let malformed = |e: zune_jpeg::errors::DecodeErrors| ImageError::Malformed(e.to_string());
    let side = usize::try_from(MAX_SIDE).unwrap_or(usize::MAX);
    let options = |colour| {
        DecoderOptions::default()
            .jpeg_set_out_colorspace(colour)
            .set_max_width(side)
            .set_max_height(side)
            .set_use_unsafe(false)
    };
    let mut probe = JpegDecoder::new_with_options(ZCursor::new(stream), options(ColorSpace::RGBA));
    probe.decode_headers().map_err(malformed)?;
    let unconverted = matches!(photometric, Photometric::Rgb)
        && probe.input_colorspace() == Some(ColorSpace::YCbCr);
    let mut decoder = if unconverted {
        let mut d = JpegDecoder::new_with_options(ZCursor::new(stream), options(ColorSpace::YCbCr));
        d.decode_headers().map_err(malformed)?;
        d
    } else {
        probe
    };
    let info = decoder
        .info()
        .ok_or_else(|| ImageError::Malformed(String::from("no frame header")))?;
    check_size(u32::from(info.width), u32::from(info.height))?;
    let (width, height) = (usize::from(info.width), usize::from(info.height));
    let raw = decoder.decode().map_err(malformed)?;
    let channels = if unconverted { 3 } else { 4 };
    if raw.len() != width * height * channels {
        return Err(ImageError::Malformed(String::from(
            "the decoder returned a frame of another size",
        )));
    }
    let rgba = if unconverted {
        raw.as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], u8::MAX])
            .collect()
    } else {
        raw
    };
    Ok(Chunk {
        width,
        height,
        rgba,
    })
}
