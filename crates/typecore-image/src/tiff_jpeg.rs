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
//!
//! The streams are decoded a row of strips or tiles at a time, the row's
//! image rows passed on before the next row is decoded; a picture past the
//! budget sums them into the reduction, and a row of strips or tiles of more
//! than [`crate::MAX_HELD_PIXELS`] pixels (a picture stored as one strip)
//! is refused. A stream states its own size beside its strip's or tile's, and
//! many strips or tiles can name the same stream, so the bytes and the pixels
//! of a picture's streams are bounded together, those past the picture among
//! them, the bytes by [`crate::MAX_READ_PIXELS`] and the pixels by a few times
//! those of the strips or tiles ([`most_pixels`]).

use std::io::Cursor;

use tiff::TiffError;
use tiff::decoder::Decoder;
use tiff::tags::Tag;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::reduce::{Plan, Rows};
use crate::{ImageError, MAX_HELD_PIXELS, MAX_READ_PIXELS, MAX_SIDE, Pixels, Samples};

/// `Compression` 7: JPEG, one stream a strip or tile.
pub(crate) const JPEG: u16 = 7;

/// The colour of the samples a stream holds.
#[derive(Clone, Copy)]
enum Photometric {
    Grey,
    Rgb,
    YCbCr,
}

/// The most bytes the streams of one picture hold together, the directory's tables in front of
/// every stream among them: a byte for each pixel of the largest picture that is read.
const MAX_STREAM_BYTES: u64 = MAX_READ_PIXELS;

/// What a stream takes besides its bytes, counted with them: its decoder's tables are made anew
/// for each, so a picture in tiles of a few pixels is bounded by their number.
const STREAM_OVERHEAD: u64 = 4 * 1024;

/// How many times the pixels of its strips or tiles a picture's streams may hold: a stream that
/// is larger than its strip or tile is cut to it.
const PADDED: u64 = 4;

/// The most pixels the streams of the picture of `plan` hold together, stored in strips or tiles
/// of `chunk_w` by `chunk_h`.
pub(crate) fn most_pixels(plan: Plan, chunk_w: u32, chunk_h: u32) -> u64 {
    let covered = |side: u32, chunk: u32| {
        u64::from(side.div_ceil(chunk.max(1))).saturating_mul(u64::from(chunk))
    };
    covered(plan.width, chunk_w)
        .saturating_mul(covered(plan.height, chunk_h))
        .saturating_mul(PADDED)
        .min(MAX_READ_PIXELS)
}

pub(crate) fn decode(bytes: &[u8], plan: Plan) -> Result<Pixels, ImageError> {
    decode_within(bytes, plan, MAX_READ_PIXELS)
}

/// The picture of `plan`, its streams decoded to at most `left` pixels together.
fn decode_within(bytes: &[u8], plan: Plan, mut left: u64) -> Result<Pixels, ImageError> {
    let malformed = |e: TiffError| ImageError::Malformed(e.to_string());
    let mut decoder = Decoder::new(Cursor::new(bytes)).map_err(malformed)?;
    let (width, height) = (plan.width, plan.height);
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
    left = left.min(most_pixels(plan, chunk_w, chunk_h));
    if chunk_w == 0 || chunk_h == 0 {
        return Err(ImageError::Malformed(String::from(
            "an empty strip or tile",
        )));
    }
    let across = width.div_ceil(chunk_w) as usize;
    let down = height.div_ceil(chunk_h) as usize;
    let chunks = across.saturating_mul(down);
    if offsets.len() < chunks || counts.len() < chunks {
        return Err(ImageError::Malformed(String::from(
            "fewer strips or tiles than the image needs",
        )));
    }
    let (w, h) = (width as usize, height as usize);
    // In 64 bits: a strip or tile states its size freely, and on a 32-bit target the
    // product could wrap below the bound.
    let held = (across as u64)
        .saturating_mul(u64::from(chunk_w))
        .saturating_mul(u64::from(chunk_h));
    if plan.reduces() && held > MAX_HELD_PIXELS {
        return Err(ImageError::TooLarge { width, height });
    }
    let mut whole = Vec::new();
    let mut rows = plan.reduces().then(|| Rows::<u8>::new(plan));
    if rows.is_none() {
        whole.reserve_exact(w * h * 4);
    }
    let mut band = Vec::new();
    let streams: Vec<(u64, u64)> = offsets
        .iter()
        .zip(&counts)
        .map(|(&o, &c)| (o, c))
        .take(chunks)
        .collect();
    let tables = tables.as_deref();
    let besides = tables.map_or(0, |t| t.len() as u64) + STREAM_OVERHEAD;
    let read = streams.iter().fold(0u64, |n, &(_, count)| {
        n.saturating_add(count).saturating_add(besides)
    });
    if read > MAX_STREAM_BYTES {
        return Err(ImageError::TooLarge { width, height });
    }
    for (r, row_of_chunks) in streams.chunks_exact(across).enumerate() {
        let y0 = r * chunk_h as usize;
        let band_rows = (chunk_h as usize).min(h - y0);
        band.clear();
        band.resize(w * band_rows * 4, 0);
        for (c, &(offset, count)) in row_of_chunks.iter().enumerate() {
            let stream = slice(bytes, offset, count)?;
            let chunk = decode_stream(&spliced(tables, stream), photometric, &mut left)?;
            let x0 = c * chunk_w as usize;
            // A tile at the right or bottom edge holds padding past the image.
            let kept_rows = chunk.height.min(band_rows);
            let cols = chunk.width.min(w - x0);
            for row in 0..kept_rows {
                let from = row * chunk.width * 4;
                let to = (row * w + x0) * 4;
                band[to..to + cols * 4].copy_from_slice(&chunk.rgba[from..from + cols * 4]);
            }
        }
        match rows.as_mut() {
            Some(rows) => band.chunks_exact(w * 4).for_each(|line| rows.push(line)),
            None => whole.extend_from_slice(&band),
        }
    }
    let samples = match rows {
        Some(rows) => rows.finish()?,
        None => whole,
    };
    Ok(Pixels {
        width: plan.out_width(),
        height: plan.out_height(),
        samples: Samples::Eight(samples),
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
/// widened here. The pixels the stream states are taken from `left`, the most
/// the picture's streams may still hold, before one is decoded.
fn decode_stream(
    stream: &[u8],
    photometric: Photometric,
    left: &mut u64,
) -> Result<Chunk, ImageError> {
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
    if info.width == 0 || info.height == 0 {
        return Err(ImageError::Empty);
    }
    let pixels = u64::from(info.width) * u64::from(info.height);
    *left = left
        .checked_sub(pixels)
        .filter(|_| pixels <= MAX_HELD_PIXELS)
        .ok_or(ImageError::TooLarge {
            width: u32::from(info.width),
            height: u32::from(info.height),
        })?;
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

#[cfg(test)]
mod tests {
    use super::decode_within;
    use crate::tiff_webp_tests::jpeg_tiff;
    use crate::{ImageError, MAX_PIXELS, reduce};

    #[test]
    fn a_pictures_streams_hold_no_more_pixels_together_than_they_may() {
        let flat = include_bytes!("../testdata/flat-8x8.jpg");
        // Four strips of two rows, each named with a stream of eight.
        let file = jpeg_tiff((8, 8, 2), 3, 6, None, &[flat, flat, flat, flat]);
        let plan = reduce::plan(8, 8, MAX_PIXELS).expect("a plan");
        assert!(decode_within(&file, plan, 4 * 64).is_ok());
        assert_eq!(
            decode_within(&file, plan, 4 * 64 - 1),
            Err(ImageError::TooLarge {
                width: 8,
                height: 8
            })
        );
    }
}
