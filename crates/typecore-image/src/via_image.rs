//! The formats read through the `image` crate's codecs: BMP, as a
//! metafile's lifted bitmap or a deck's own picture carries it (any DIB
//! depth and compression), and WebP, lossy or lossless, its first frame.
//!
//! The codecs decode a whole frame only, so a picture past the budget is
//! decoded whole, up to [`MAX_HELD_PIXELS`] pixels, and reduced from there
//! row by row without an RGBA copy of the frame.

use std::io::Cursor;

use image::{DynamicImage, ImageFormat, ImageReader, Limits};

use crate::reduce::{self, Plan, Rows, Within, widen_into};
use crate::{ImageError, MAX_HELD_PIXELS, MAX_PIXELS, Pixels, Samples, check_held, webp};

/// `bytes` decoded as `format`, its size checked from its header first.
pub(crate) fn decode(
    bytes: &[u8],
    format: ImageFormat,
    budget: Within,
) -> Result<Pixels, ImageError> {
    let malformed = |e: image::ImageError| ImageError::Malformed(e.to_string());
    let (width, height) = ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions()
        .map_err(malformed)?;
    let plan = reduce::plan(width, height, budget)?;
    if plan.reduces() {
        check_held(width, height)?;
    }
    if format == ImageFormat::WebP {
        webp::check_frame(bytes, (width, height))?;
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(width);
    limits.max_image_height = Some(height);
    // A whole picture: the decoded frame and the RGBA copy made from it. A
    // reduced one: the decoded frame alone, four bytes a pixel at most.
    limits.max_alloc = Some(if plan.reduces() {
        MAX_HELD_PIXELS * 4
    } else {
        MAX_PIXELS * 4 * 2
    });
    reader.limits(limits);
    let frame = reader.decode().map_err(malformed)?;
    if plan.reduces() {
        return reduced(frame, plan);
    }
    Ok(Pixels {
        width,
        height,
        samples: Samples::Eight(frame.into_rgba8().into_raw()),
    })
}

/// A decoded frame reduced by `plan`, its RGB or RGBA rows read in place.
fn reduced(frame: DynamicImage, plan: Plan) -> Result<Pixels, ImageError> {
    let (raw, channels) = match frame {
        DynamicImage::ImageRgb8(f) => (f.into_raw(), 3),
        DynamicImage::ImageRgba8(f) => (f.into_raw(), 4),
        DynamicImage::ImageLuma8(f) => (f.into_raw(), 1),
        DynamicImage::ImageLumaA8(f) => (f.into_raw(), 2),
        other => (other.into_rgba8().into_raw(), 4),
    };
    let mut rows = Rows::new(plan);
    let mut line = Vec::with_capacity(plan.width as usize * 4);
    for row in raw.chunks_exact(plan.width as usize * channels) {
        widen_into(row, channels, u8::MAX, &mut line);
        rows.push(&line);
    }
    Ok(Pixels {
        width: plan.out_width(),
        height: plan.out_height(),
        samples: Samples::Eight(rows.finish()?),
    })
}
