//! BMP, as a metafile's lifted bitmap or a deck's own picture carries it:
//! any DIB depth and compression the `image` crate's BMP codec reads.

use std::io::Cursor;

use image::{ImageFormat, ImageReader, Limits};

use crate::{ImageError, MAX_PIXELS, Pixels, Samples, check_size};

pub(crate) fn decode(bytes: &[u8]) -> Result<Pixels, ImageError> {
    let malformed = |e: image::ImageError| ImageError::Malformed(e.to_string());
    let (width, height) = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Bmp)
        .into_dimensions()
        .map_err(malformed)?;
    check_size(width, height)?;
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Bmp);
    let mut limits = Limits::default();
    limits.max_image_width = Some(width);
    limits.max_image_height = Some(height);
    // The decoded picture and the RGBA copy made from it.
    limits.max_alloc = Some(MAX_PIXELS * 4 * 2);
    reader.limits(limits);
    let rgba = reader.decode().map_err(malformed)?.into_rgba8();
    Ok(Pixels {
        width,
        height,
        samples: Samples::Eight(rgba.into_raw()),
    })
}
