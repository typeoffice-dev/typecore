//! PNG: palette and low bit depths expanded to 8 bits, `tRNS` to alpha,
//! 16-bit samples kept at 16 bits.

use std::io::Cursor;

use png::{BitDepth, ColorType, Decoder, Limits, Transformations};

use crate::{ImageError, MAX_PIXELS, Pixels, Samples, check_size};

pub(crate) fn decode(bytes: &[u8]) -> Result<Pixels, ImageError> {
    let malformed = |e: png::DecodingError| ImageError::Malformed(e.to_string());
    // Eight bytes a pixel is a 16-bit RGBA picture at the budget; the
    // decoder's own buffers are bounded by the same figure.
    let limit = usize::try_from(MAX_PIXELS * 8).unwrap_or(usize::MAX);
    let mut decoder = Decoder::new_with_limits(Cursor::new(bytes), Limits { bytes: limit });
    decoder.set_transformations(Transformations::EXPAND);
    let (width, height) = decoder.read_header_info().map_err(malformed)?.size();
    check_size(width, height)?;
    let mut reader = decoder.read_info().map_err(malformed)?;
    let size = reader
        .output_buffer_size()
        .ok_or(ImageError::TooLarge { width, height })?;
    let mut buffer = vec![0; size];
    let frame = reader.next_frame(&mut buffer).map_err(malformed)?;
    buffer.truncate(frame.buffer_size());
    let channels = match frame.color_type {
        ColorType::Grayscale => 1,
        ColorType::GrayscaleAlpha => 2,
        ColorType::Rgb => 3,
        ColorType::Rgba => 4,
        ColorType::Indexed => {
            return Err(ImageError::Malformed(String::from(
                "a palette left unexpanded",
            )));
        }
    };
    let samples = match frame.bit_depth {
        BitDepth::Eight => Samples::Eight(to_rgba(&buffer, channels, u8::MAX)),
        BitDepth::Sixteen => {
            let wide: Vec<u16> = buffer
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_be_bytes(*b))
                .collect();
            Samples::Sixteen(to_rgba(&wide, channels, u16::MAX))
        }
        depth @ (BitDepth::One | BitDepth::Two | BitDepth::Four) => {
            return Err(ImageError::Malformed(format!(
                "{depth:?} bit samples left unexpanded"
            )));
        }
    };
    Ok(Pixels {
        width,
        height,
        samples,
    })
}

/// Samples of `channels` per pixel (grey, grey and alpha, RGB or RGBA)
/// widened to RGBA, `opaque` the alpha of a pixel that states none.
fn to_rgba<T: Copy>(samples: &[T], channels: usize, opaque: T) -> Vec<T> {
    let mut out = Vec::with_capacity(samples.len() / channels * 4);
    for px in samples.chunks_exact(channels) {
        match *px {
            [g] => out.extend_from_slice(&[g, g, g, opaque]),
            [g, a] => out.extend_from_slice(&[g, g, g, a]),
            [r, g, b] => out.extend_from_slice(&[r, g, b, opaque]),
            [r, g, b, a] => out.extend_from_slice(&[r, g, b, a]),
            _ => {}
        }
    }
    out
}
