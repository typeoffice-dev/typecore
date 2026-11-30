//! GIF: the first frame, laid on a transparent canvas of the logical
//! screen's size, as a still picture shows it. A screen past the budget is
//! read row by row into the reduction's sums, never into a whole frame.

use std::num::NonZeroU64;

use gif::{ColorOutput, DecodeOptions, Decoder, MemoryLimit};

use crate::reduce::{self, Grid, Plan, Rows};
use crate::{ImageError, MAX_PIXELS, Pixels, Samples};

fn malformed(e: gif::DecodingError) -> ImageError {
    ImageError::Malformed(e.to_string())
}

fn no_frame() -> ImageError {
    ImageError::Malformed(String::from("no frame"))
}

pub(crate) fn decode(bytes: &[u8], budget: u64) -> Result<Pixels, ImageError> {
    let mut options = DecodeOptions::new();
    options.set_color_output(ColorOutput::RGBA);
    if let Some(limit) = NonZeroU64::new(MAX_PIXELS * 4) {
        options.set_memory_limit(MemoryLimit::Bytes(limit));
    }
    let mut decoder = options.read_info(bytes).map_err(malformed)?;
    let (width, height) = (u32::from(decoder.width()), u32::from(decoder.height()));
    let plan = reduce::plan(width, height, budget)?;
    if plan.reduces() {
        return reduced(&mut decoder, plan);
    }
    let stride = width as usize * 4;
    let mut canvas = vec![0u8; stride * height as usize];
    let frame = decoder
        .read_next_frame()
        .map_err(malformed)?
        .ok_or_else(no_frame)?;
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

/// The frame rows in the order an interlaced frame stores them: every
/// eighth row from 0, every eighth from 4, every fourth from 2, every
/// second from 1 (GIF89a, appendix E).
fn interlaced_rows(height: usize) -> impl Iterator<Item = usize> {
    [(0, 8), (4, 8), (2, 4), (1, 2)]
        .into_iter()
        .flat_map(move |(first, step)| (first..height).step_by(step))
}

/// The first frame read row by row into `plan`'s reduction; the screen
/// around the frame is transparent.
fn reduced(decoder: &mut Decoder<&[u8]>, plan: Plan) -> Result<Pixels, ImageError> {
    let frame = decoder
        .next_frame_info()
        .map_err(malformed)?
        .ok_or_else(no_frame)?;
    let (left, top) = (usize::from(frame.left), usize::from(frame.top));
    let (frame_w, frame_h) = (usize::from(frame.width), usize::from(frame.height));
    let interlaced = frame.interlaced;
    let (width, height) = (plan.width as usize, plan.height as usize);
    let mut line = vec![0u8; frame_w * 4];
    let mut read = |line: &mut [u8]| -> Result<(), ImageError> {
        if decoder.fill_buffer(line).map_err(malformed)? {
            Ok(())
        } else {
            Err(ImageError::Malformed(String::from(
                "the frame ends before its last row",
            )))
        }
    };
    let kept = frame_w.min(width.saturating_sub(left));
    let samples = if interlaced {
        let mut grid = Grid::new::<u8>(plan);
        for row in interlaced_rows(frame_h) {
            read(&mut line)?;
            for (x, px) in line.as_chunks::<4>().0.iter().take(kept).enumerate() {
                grid.put(left + x, top + row, *px);
            }
        }
        grid.finish()
    } else {
        let mut rows = Rows::new(plan);
        let mut canvas = vec![0u8; width * 4];
        for y in 0..height {
            canvas.fill(0);
            if (top..top + frame_h).contains(&y) {
                read(&mut line)?;
                if kept > 0 {
                    // A frame reaching past the screen is cut to it.
                    canvas[left * 4..(left + kept) * 4].copy_from_slice(&line[..kept * 4]);
                }
            }
            rows.push(&canvas);
        }
        rows.finish()?
    };
    Ok(Pixels {
        width: plan.out_width(),
        height: plan.out_height(),
        samples: Samples::Eight(samples),
    })
}
