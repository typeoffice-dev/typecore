//! JPEG, decoded to RGBA on the decoder's scalar path; a file of a coding process
//! `zune-jpeg` refuses, and every picture past the budget, goes to [`crate::jpeg`],
//! which decodes at a reduced scale. `zune-jpeg` 0.5.15, its latest release
//! (crates.io, 2026-10-31; 0.5.16 is a release candidate), decodes at full size
//! only.

use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::reduce::{self, Within};
use crate::{ImageError, MAX_SIDE, Pixels, Samples};

pub(crate) fn decode(bytes: &[u8], budget: Within) -> Result<Pixels, ImageError> {
    match baseline(bytes, budget, true) {
        Ok(Some(pixels)) => Ok(pixels),
        Ok(None) => crate::jpeg::decode(bytes, budget),
        // A file `zune-jpeg` reads only leniently (one ending inside its entropy-coded data
        // among them, which it fills from the next row of MCUs on where PowerPoint 16.114
        // leaves the blocks grey from the one the data ended in,
        // `testing/powerpoint-probes/jpeg-ends`) goes to this crate's decoder, which follows
        // libjpeg; one that decoder refuses too is read leniently, and one neither reads
        // keeps `zune-jpeg`'s reason, unless its size is what this crate's decoder refuses it
        // for. Data ending at a marker inside a scan passes the strict reading, and
        // `zune-jpeg` decodes the rest of the scan from zeros.
        Err(refused) => match crate::jpeg::decode(bytes, budget) {
            Ok(pixels) => Ok(pixels),
            Err(e @ ImageError::TooLarge { .. }) => Err(e),
            Err(_) => match baseline(bytes, budget, false) {
                Ok(Some(pixels)) => Ok(pixels),
                Ok(None) | Err(_) => Err(refused),
            },
        },
    }
}

/// A baseline or progressive 8-bit Huffman coded JPEG within the budget, through
/// `zune-jpeg`, which refuses any departure from the standard when `strict`; `None` for one
/// past the budget.
fn baseline(bytes: &[u8], budget: Within, strict: bool) -> Result<Option<Pixels>, ImageError> {
    let malformed = |e: zune_jpeg::errors::DecodeErrors| ImageError::Malformed(e.to_string());
    let side = usize::try_from(MAX_SIDE).unwrap_or(usize::MAX);
    // No SIMD at run time either: the same file decodes to the same pixels
    // on every target.
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        .set_max_width(side)
        .set_max_height(side)
        .set_strict_mode(strict)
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
