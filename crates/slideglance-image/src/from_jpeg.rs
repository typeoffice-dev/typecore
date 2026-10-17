//! JPEG, decoded to RGBA on the decoder's scalar path; a file of a coding process
//! `zune-jpeg` refuses goes to [`crate::jpeg`].

use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::{ImageError, MAX_SIDE, Pixels, Samples, check_size};

pub(crate) fn decode(bytes: &[u8]) -> Result<Pixels, ImageError> {
    // A file neither decoder reads keeps `zune-jpeg`'s reason.
    baseline(bytes).or_else(|refused| crate::jpeg::decode(bytes).map_err(|_| refused))
}

/// A baseline or progressive 8-bit Huffman coded JPEG, through `zune-jpeg`.
fn baseline(bytes: &[u8]) -> Result<Pixels, ImageError> {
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
    check_size(width, height)?;
    let pixels = decoder.decode().map_err(malformed)?;
    if pixels.len() as u64 != u64::from(width) * u64::from(height) * 4 {
        return Err(ImageError::Malformed(String::from(
            "the decoder returned a frame of another size",
        )));
    }
    Ok(Pixels {
        width,
        height,
        samples: Samples::Eight(pixels),
    })
}
