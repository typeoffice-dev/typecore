//! PNG: palette and low bit depths expanded to 8 bits, `tRNS` to alpha,
//! 16-bit samples kept at 16 bits. A picture past the budget is read row by
//! row into the reduction's sums, never into a whole-picture buffer.
//!
//! A progressive picture cut short keeps the rows read before the cut and is opaque black past
//! it, as PowerPoint 16.114 draws a PNG part cut in half (measured); a picture that ends before
//! its first row is malformed.

use std::io::Cursor;

use png::{BitDepth, ColorType, Decoder, Limits, Reader, Transformations};

use crate::reduce::{self, Grid, Level, Plan, Rows, Within, widen_into};
use crate::{ImageError, MAX_PIXELS, Pixels, Samples};

fn malformed(e: png::DecodingError) -> ImageError {
    ImageError::Malformed(e.to_string())
}

pub(crate) fn decode(bytes: &[u8], budget: Within) -> Result<Pixels, ImageError> {
    // Eight bytes a pixel is a 16-bit RGBA picture at the budget; the
    // decoder's own buffers are bounded by the same figure.
    let limit = usize::try_from(MAX_PIXELS * 8).unwrap_or(usize::MAX);
    let mut decoder = Decoder::new_with_limits(Cursor::new(bytes), Limits { bytes: limit });
    decoder.set_transformations(Transformations::EXPAND);
    let (width, height) = decoder.read_header_info().map_err(malformed)?.size();
    let plan = reduce::plan(width, height, budget)?;
    let mut reader = decoder.read_info().map_err(malformed)?;
    if plan.reduces() {
        return reduced(&mut reader, plan);
    }
    if !reader.info().interlaced {
        let (colour, depth) = reader.output_color_type();
        let channels = channels(colour)?;
        let size = (width as usize, height as usize);
        let samples = match depth {
            BitDepth::Eight => {
                Samples::Eight(progressive(&mut reader, size, channels, |b| b.to_vec())?)
            }
            BitDepth::Sixteen => {
                Samples::Sixteen(progressive(&mut reader, size, channels, big_endian)?)
            }
            depth @ (BitDepth::One | BitDepth::Two | BitDepth::Four) => {
                return Err(unexpanded(depth));
            }
        };
        return Ok(Pixels {
            width,
            height,
            samples,
        });
    }
    let size = reader
        .output_buffer_size()
        .ok_or(ImageError::TooLarge { width, height })?;
    let mut buffer = vec![0; size];
    let frame = reader.next_frame(&mut buffer).map_err(malformed)?;
    buffer.truncate(frame.buffer_size());
    let channels = channels(frame.color_type)?;
    let samples = match frame.bit_depth {
        BitDepth::Eight => Samples::Eight(to_rgba(&buffer, channels, u8::MAX)),
        BitDepth::Sixteen => Samples::Sixteen(to_rgba(&big_endian(&buffer), channels, u16::MAX)),
        depth @ (BitDepth::One | BitDepth::Two | BitDepth::Four) => return Err(unexpanded(depth)),
    };
    Ok(Pixels {
        width,
        height,
        samples,
    })
}

/// The samples a pixel of `colour` holds once expanded.
fn channels(colour: ColorType) -> Result<usize, ImageError> {
    match colour {
        ColorType::Grayscale => Ok(1),
        ColorType::GrayscaleAlpha => Ok(2),
        ColorType::Rgb => Ok(3),
        ColorType::Rgba => Ok(4),
        ColorType::Indexed => Err(ImageError::Malformed(String::from(
            "a palette left unexpanded",
        ))),
    }
}

fn unexpanded(depth: BitDepth) -> ImageError {
    ImageError::Malformed(format!("{depth:?} bit samples left unexpanded"))
}

/// 16-bit samples, two bytes each, most significant first.
fn big_endian(bytes: &[u8]) -> Vec<u16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_be_bytes(*b))
        .collect()
}

/// Samples of `channels` per pixel (grey, grey and alpha, RGB or RGBA)
/// widened to RGBA, `opaque` the alpha of a pixel that states none.
fn to_rgba<T: Copy>(samples: &[T], channels: usize, opaque: T) -> Vec<T> {
    let mut out = Vec::with_capacity(samples.len() / channels * 4);
    widen_into(samples, channels, opaque, &mut out);
    out
}

/// The RGBA samples of a progressive picture of `(width, height)`, row by row: the rows read
/// before a cut and opaque black past it. The picture is decoded whole only within the pixel
/// budget (the plan reduces any larger one), so the black rows are part of an output of at
/// most the budget's pixels.
fn progressive<T: Level>(
    reader: &mut Reader<Cursor<&[u8]>>,
    (width, height): (usize, usize),
    channels: usize,
    samples: impl Fn(&[u8]) -> Vec<T>,
) -> Result<Vec<T>, ImageError> {
    let mut out = Vec::with_capacity(width * height * 4);
    let mut rgba = Vec::with_capacity(width * 4);
    let mut read = 0;
    while read < height {
        match reader.next_row() {
            Ok(Some(row)) => {
                widen_into(&samples(row.data()), channels, T::MAX, &mut rgba);
                out.extend_from_slice(&rgba);
                read += 1;
            }
            Ok(None) => break,
            Err(e) if read == 0 => return Err(malformed(e)),
            Err(_) => break,
        }
    }
    let black = [T::default(), T::default(), T::default(), T::MAX];
    out.extend(
        black
            .iter()
            .copied()
            .cycle()
            .take((height - read) * width * 4),
    );
    Ok(out)
}

/// The picture `reader` holds, read row by row into `plan`'s reduction.
fn reduced(reader: &mut Reader<Cursor<&[u8]>>, plan: Plan) -> Result<Pixels, ImageError> {
    let (colour, depth) = reader.output_color_type();
    let channels = channels(colour)?;
    let interlaced = reader.info().interlaced;
    let samples = match depth {
        BitDepth::Eight => Samples::Eight(read_rows(reader, plan, channels, interlaced, |b| {
            b.to_vec()
        })?),
        BitDepth::Sixteen => {
            Samples::Sixteen(read_rows(reader, plan, channels, interlaced, big_endian)?)
        }
        depth @ (BitDepth::One | BitDepth::Two | BitDepth::Four) => return Err(unexpanded(depth)),
    };
    Ok(Pixels {
        width: plan.out_width(),
        height: plan.out_height(),
        samples,
    })
}

/// Adam7's passes: the first column and row of each, and its steps across
/// and down (PNG, section 8.2).
const ADAM7: [(usize, usize, usize, usize); 7] = [
    (0, 0, 8, 8),
    (4, 0, 8, 8),
    (0, 4, 4, 8),
    (2, 0, 4, 4),
    (0, 2, 2, 4),
    (1, 0, 2, 2),
    (0, 1, 1, 2),
];

/// The image rows of each Adam7 pass in the order the decoder returns them,
/// passes of no pixels left out: `(x0, dx, y, samples)` for each row.
fn adam7_rows(width: usize, height: usize) -> impl Iterator<Item = (usize, usize, usize, usize)> {
    ADAM7.into_iter().flat_map(move |(x0, y0, dx, dy)| {
        let samples = width.saturating_sub(x0).div_ceil(dx);
        let lines = if samples == 0 {
            0
        } else {
            height.saturating_sub(y0).div_ceil(dy)
        };
        (0..lines).map(move |line| (x0, dx, y0 + line * dy, samples))
    })
}

/// Every row `reader` returns, its bytes made samples by `samples`, widened
/// to RGBA and summed into `plan`'s reduction: row by row for a progressive
/// picture, pixel by pixel into the output's sums for an interlaced one.
fn read_rows<T: Level>(
    reader: &mut Reader<Cursor<&[u8]>>,
    plan: Plan,
    channels: usize,
    interlaced: bool,
    samples: impl Fn(&[u8]) -> Vec<T>,
) -> Result<Vec<T>, ImageError> {
    let mut rgba = Vec::with_capacity(plan.width as usize * 4);
    if !interlaced {
        let mut rows = Rows::new(plan);
        let mut read = 0;
        loop {
            match reader.next_row() {
                Ok(Some(row)) => {
                    widen_into(&samples(row.data()), channels, T::MAX, &mut rgba);
                    rows.push(&rgba);
                    read += 1;
                }
                Ok(None) => break,
                Err(e) if read == 0 => return Err(malformed(e)),
                Err(_) => break,
            }
        }
        // Past a cut the picture is opaque black, as it is decoded whole: the rows the file
        // does not hold are summed in closed form, so the work follows the reduced picture,
        // not the height the header declares.
        let black = [T::default(), T::default(), T::default(), T::MAX];
        rows.push_repeated(black, (plan.height as usize).saturating_sub(read));
        return rows.finish();
    }
    let mut grid = Grid::new::<T>(plan);
    let mut passes = adam7_rows(plan.width as usize, plan.height as usize);
    while let Some(row) = reader.next_row().map_err(malformed)? {
        let (x0, dx, y, count) = passes.next().ok_or_else(|| {
            ImageError::Malformed(String::from("more interlaced rows than the picture has"))
        })?;
        widen_into(&samples(row.data()), channels, T::MAX, &mut rgba);
        for (i, px) in rgba.as_chunks::<4>().0.iter().take(count).enumerate() {
            grid.put(x0 + i * dx, y, *px);
        }
    }
    if passes.next().is_some() {
        return Err(ImageError::Malformed(String::from(
            "the picture ends before its last row",
        )));
    }
    Ok(grid.finish())
}
