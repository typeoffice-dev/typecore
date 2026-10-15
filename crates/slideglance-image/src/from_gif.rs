//! GIF: the first frame, laid on a transparent canvas of the logical
//! screen's size, as a still picture shows it.

use gif::{ColorOutput, DecodeOptions, MemoryLimit};

use crate::{ImageError, MAX_PIXELS, Pixels, Samples, check_size};

pub(crate) fn decode(bytes: &[u8]) -> Result<Pixels, ImageError> {
    let malformed = |e: gif::DecodingError| ImageError::Malformed(e.to_string());
    let mut options = DecodeOptions::new();
    options.set_color_output(ColorOutput::RGBA);
    if let Some(limit) = std::num::NonZeroU64::new(MAX_PIXELS * 4) {
        options.set_memory_limit(MemoryLimit::Bytes(limit));
    }
    let mut decoder = options.read_info(bytes).map_err(malformed)?;
    let (width, height) = (u32::from(decoder.width()), u32::from(decoder.height()));
    check_size(width, height)?;
    let stride = width as usize * 4;
    let mut canvas = vec![0u8; stride * height as usize];
    let frame = decoder
        .read_next_frame()
        .map_err(malformed)?
        .ok_or_else(|| ImageError::Malformed(String::from("no frame")))?;
    let (left, top) = (usize::from(frame.left), usize::from(frame.top));
    let frame_stride = usize::from(frame.width) * 4;
    for (row, line) in frame.buffer.chunks_exact(frame_stride.max(1)).enumerate() {
        let y = top + row;
        if y >= height as usize || left >= width as usize {
            continue;
        }
        // A frame reaching past the screen is cut to it.
        let kept = frame_stride.min(stride - left * 4);
        let at = y * stride + left * 4;
        canvas[at..at + kept].copy_from_slice(&line[..kept]);
    }
    Ok(Pixels {
        width,
        height,
        samples: Samples::Eight(canvas),
    })
}
