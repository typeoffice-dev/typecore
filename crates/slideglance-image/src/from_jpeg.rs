//! JPEG, decoded to RGBA on the decoder's scalar path; a file of a coding process
//! `zune-jpeg` refuses, and every picture past the budget, goes to [`crate::jpeg`],
//! which decodes at a reduced scale. `zune-jpeg` 0.5.15, its latest release
//! (crates.io, 2026-10-31; 0.5.16 is a release candidate), decodes at full size
//! only.

use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::{ImageError, MAX_SIDE, Pixels, Samples, reduce};

pub(crate) fn decode(bytes: &[u8], budget: u64) -> Result<Pixels, ImageError> {
    match baseline(bytes, budget) {
        Ok(Some(pixels)) => Ok(pixels),
        Ok(None) => crate::jpeg::decode(bytes, budget),
        // A file neither decoder reads keeps `zune-jpeg`'s reason, unless its size is
        // what this crate's decoder refuses it for.
        Err(refused) => crate::jpeg::decode(bytes, budget).map_err(|e| match e {
            ImageError::TooLarge { .. } => e,
            _ => refused,
        }),
    }
}

/// A baseline or progressive 8-bit Huffman coded JPEG within the budget, through
/// `zune-jpeg`; `None` for one past the budget.
fn baseline(bytes: &[u8], budget: u64) -> Result<Option<Pixels>, ImageError> {
    let malformed = |e: zune_jpeg::errors::DecodeErrors| ImageError::Malformed(e.to_string());
    let side = usize::try_from(MAX_SIDE).unwrap_or(usize::MAX);
    // No SIMD at run time either: the same file decodes to the same pixels
    // on every target.
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        .set_max_width(side)
        .set_max_height(side)
        .set_use_unsafe(false);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().map_err(malformed)?;
    let info = decoder
        .info()
        .ok_or_else(|| ImageError::Malformed(String::from("no frame header")))?;
    let (width, height) = (u32::from(info.width), u32::from(info.height));
    if reduce::plan(width, height, budget)?.reduces() {
        return Ok(None);
    }
    let pixels = decoder.decode().map_err(malformed)?;
    if pixels.len() as u64 != u64::from(width) * u64::from(height) * 4 {
        return Err(ImageError::Malformed(String::from(
            "the decoder returned a frame of another size",
        )));
    }
    Ok(Some(Pixels {
        width,
        height,
        samples: Samples::Eight(pixels),
    }))
}
