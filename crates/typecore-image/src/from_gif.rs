//! GIF: the first frame, laid on a transparent canvas of the logical
//! screen's size, as a still picture shows it. A screen past the budget is
//! read row by row into the reduction's sums, never into a whole frame, and
//! so is a frame past it, which states its size apart from the screen's; a
//! frame of more than [`MAX_READ_PIXELS`] pixels is refused.

use std::num::NonZeroU64;

use gif::{ColorOutput, DecodeOptions, Decoder, Frame, MemoryLimit};

use crate::reduce::{self, Grid, Plan, Rows, Within};
use crate::{ImageError, MAX_PIXELS, MAX_READ_PIXELS, Pixels, Samples};

fn malformed(e: gif::DecodingError) -> ImageError {
    ImageError::Malformed(e.to_string())
}

fn no_frame() -> ImageError {
    ImageError::Malformed(String::from("no frame"))
}

/// Where a frame stands on its screen, and its size, which the frame states apart from the
/// screen's: it may reach past the screen or be far larger.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub(crate) left: usize,
    pub(crate) top: usize,
    pub(crate) width: usize,
    pub(crate) height: usize,
    interlaced: bool,
}

impl Place {
    pub(crate) fn of(frame: &Frame<'_>) -> Self {
        Self {
            left: usize::from(frame.left),
            top: usize::from(frame.top),
            width: usize::from(frame.width),
            height: usize::from(frame.height),
            interlaced: frame.interlaced,
        }
    }

    pub(crate) fn pixels(self) -> u64 {
        self.width as u64 * self.height as u64
    }

    /// Refuses a frame of more than `most` pixels, before a row of it is read.
    ///
    /// # Errors
    ///
    /// [`ImageError::TooLarge`] with the frame's size.
    pub(crate) fn check(self, most: u64) -> Result<(), ImageError> {
        if self.pixels() > most {
            return Err(ImageError::TooLarge {
                width: u32::try_from(self.width).unwrap_or(u32::MAX),
                height: u32::try_from(self.height).unwrap_or(u32::MAX),
            });
        }
        Ok(())
    }
}

/// The pixels of the first frame of `bytes`, which reading the picture goes through; `None` for a
/// file that is refused before.
pub(crate) fn read_pixels(bytes: &[u8]) -> Option<u64> {
    let mut decoder = DecodeOptions::new().read_info(bytes).ok()?;
    let place = Place::of(decoder.next_frame_info().ok()??);
    place.check(MAX_READ_PIXELS).ok()?;
    Some(place.pixels())
}

pub(crate) fn decode(bytes: &[u8], budget: Within) -> Result<Pixels, ImageError> {
    let mut options = DecodeOptions::new();
    options.set_color_output(ColorOutput::RGBA);
    if let Some(limit) = NonZeroU64::new(MAX_PIXELS * 4) {
        options.set_memory_limit(MemoryLimit::Bytes(limit));
    }
    let mut decoder = options.read_info(bytes).map_err(malformed)?;
    let (width, height) = (u32::from(decoder.width()), u32::from(decoder.height()));
    let plan = reduce::plan(width, height, budget)?;
    let place = Place::of(
        decoder
            .next_frame_info()
            .map_err(malformed)?
            .ok_or_else(no_frame)?,
    );
    place.check(MAX_READ_PIXELS)?;
    // A frame past what is held whole is read row by row, on a screen kept whole too.
    if plan.reduces() || place.pixels() > MAX_PIXELS {
        return by_rows(&mut decoder, plan, place);
    }
    let stride = width as usize * 4;
    let mut canvas = vec![0u8; stride * height as usize];
    let mut frame = vec![0u8; decoder.buffer_size()];
    decoder.read_into_buffer(&mut frame).map_err(malformed)?;
    let frame_stride = place.width * 4;
    for (row, line) in frame.chunks_exact(frame_stride.max(1)).enumerate() {
        let y = place.top + row;
        if y >= height as usize || place.left >= width as usize {
            continue;
        }
        // A frame reaching past the screen is cut to it.
        let kept = frame_stride.min(stride - place.left * 4);
        let at = y * stride + place.left * 4;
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

/// The frame at `place`, which `decoder` stands at, read row by row into `plan`'s reduction;
/// the screen around the frame is transparent.
fn by_rows(decoder: &mut Decoder<&[u8]>, plan: Plan, place: Place) -> Result<Pixels, ImageError> {
    let Place { left, top, .. } = place;
    let (frame_w, frame_h) = (place.width, place.height);
    let (width, height) = (plan.width as usize, plan.height as usize);
    let mut line = vec![0u8; frame_w * 4];
    let mut read = |line: &mut [u8]| -> Result<(), ImageError> {
        // An index past the palette leaves its pixel as it is: transparent, as in a new buffer.
        line.fill(0);
        if decoder.fill_buffer(line).map_err(malformed)? {
            Ok(())
        } else {
            Err(ImageError::Malformed(String::from(
                "the frame ends before its last row",
            )))
        }
    };
    let kept = frame_w.min(width.saturating_sub(left));
    let samples = if place.interlaced {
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
