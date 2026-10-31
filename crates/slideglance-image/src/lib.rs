//! Picture decoding: a PNG, JPEG, GIF, BMP, TIFF or WebP file read into
//! straight RGBA pixels, and an SVG picture read into display list items
//! ([`read_svg`]).
//!
//! The renderer and the backends both need a picture's pixels:
//! `slideglance-render` to recolour or average a picture before it is drawn
//! (a colour change keyed on the picture's own pixels, the one colour
//! PowerPoint draws a 2 by 2 picture as), and a backend to draw a format it
//! cannot embed as it is (`slideglance-svg` re-encodes a BMP, a TIFF and a
//! WebP as PNG; the raster and PDF backends decode every format). They sit in one row of the
//! dependency order and cannot reach each other, so the decoders live here,
//! once, below all of them.
//!
//! A picture is untrusted input. Its size is read from its header before
//! any pixel is decoded, and a picture of more than [`MAX_PIXELS`] is
//! refused without allocating for it; every decoder is also told the same
//! bound, so a header that lies about its size cannot make it allocate
//! past it. Nothing is kept: the pixels a call returns are the caller's,
//! held at most [`MAX_PIXELS`] times 8 bytes (a 16-bit picture's RGBA),
//! 128 MiB, and released when the caller drops them.
//!
//! Decoding is deterministic: the JPEG decoder runs its scalar path on
//! every target (the workspace builds it without its SIMD features), so the
//! same file gives the same pixels on every platform. A JPEG of a coding
//! process it refuses (12-bit, arithmetic coded, lossless) is decoded by this
//! crate's own decoder, in integers only.

mod from_gif;
mod from_jpeg;
mod from_png;
mod from_tiff;
mod gif_frames;
mod header;
mod jpeg;
mod svg;
mod tiff_jpeg;
mod tiff_palette;
mod via_image;

use std::error::Error;
use std::fmt;
use std::sync::Arc;

// The `image` crate's codec names are renamed apart from the display
// list's formats this crate decodes.
use image::ImageFormat as Codec;
use slideglance_draw::{Alpha, DrawError, ImageData, ImageFormat};

pub use gif_frames::{
    FRAME_OVERHEAD, GifAnimation, GifFrame, MAX_FRAMES, SHORT_DELAY, gif_animation,
};
pub use header::{Header, tiff_header, webp_header};
pub use svg::{SvgFonts, SvgLoss, SvgPicture, read_svg};

/// The most pixels a decoded picture may have: 4096 by 4096. Larger
/// pictures are refused before any pixel is decoded.
pub const MAX_PIXELS: u64 = 4096 * 4096;

/// The longest side a decoded picture may have, which the decoders are
/// told as well.
const MAX_SIDE: u32 = 65_535;

/// Why a picture was not decoded.
#[derive(Debug, Clone, PartialEq)]
pub enum ImageError {
    /// The format is not one this crate decodes into pixels: an SVG
    /// picture, which [`read_svg`] reads into display list items instead.
    Unsupported(ImageFormat),
    /// The picture states more pixels than [`MAX_PIXELS`].
    TooLarge { width: u32, height: u32 },
    /// The picture states no pixels.
    Empty,
    /// The decoder could not read the file.
    Malformed(String),
    /// Decoded pixels the display list refuses.
    Draw(DrawError),
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(format) => write!(f, "{format:?} pictures are not decoded"),
            Self::TooLarge { width, height } => write!(
                f,
                "a picture of {width} by {height} pixels is past the {MAX_PIXELS} pixel budget"
            ),
            Self::Empty => f.write_str("the picture has no pixels"),
            Self::Malformed(cause) => write!(f, "the picture cannot be decoded: {cause}"),
            Self::Draw(e) => write!(f, "the decoded pixels are refused: {e}"),
        }
    }
}

impl Error for ImageError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Draw(e) => Some(e),
            _ => None,
        }
    }
}

impl From<DrawError> for ImageError {
    fn from(e: DrawError) -> Self {
        Self::Draw(e)
    }
}

/// A picture's samples, four to a pixel (red, green, blue, alpha), rows top
/// first, straight alpha.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Samples {
    /// Eight bits a channel.
    Eight(Vec<u8>),
    /// Sixteen bits a channel, as a 16-bit PNG holds them.
    Sixteen(Vec<u16>),
}

/// A decoded picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub samples: Samples,
}

impl Pixels {
    /// The samples at eight bits a channel, a 16-bit sample rounded to the
    /// nearest level.
    #[must_use]
    pub fn to_rgba8(&self) -> Vec<u8> {
        match &self.samples {
            Samples::Eight(v) => v.clone(),
            Samples::Sixteen(v) => v.iter().map(|&s| sixteen_to_eight(s)).collect(),
        }
    }

    /// The pixels as a display list image of straight 8-bit RGBA.
    ///
    /// # Errors
    ///
    /// [`ImageError::Draw`] when the sample count does not match the size.
    pub fn into_image_data(self) -> Result<ImageData, ImageError> {
        let bytes = match self.samples {
            Samples::Eight(v) => v,
            Samples::Sixteen(v) => v.into_iter().map(sixteen_to_eight).collect(),
        };
        Ok(ImageData::rgba8(
            self.width,
            self.height,
            Alpha::Straight,
            Arc::from(bytes),
        )?)
    }
}

/// A 16-bit sample rounded to the nearest 8-bit level.
pub fn sixteen_to_eight(sample: u16) -> u8 {
    // At most 255 by construction: (65535 * 255 + 32767) / 65535 = 255.
    u8::try_from((u32::from(sample) * 255 + 32_767) / 65_535).unwrap_or(u8::MAX)
}

/// Refuses a picture of no pixels or of more than [`MAX_PIXELS`].
fn check_size(width: u32, height: u32) -> Result<(), ImageError> {
    if width == 0 || height == 0 {
        return Err(ImageError::Empty);
    }
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(ImageError::TooLarge { width, height });
    }
    Ok(())
}

/// The pixels of `image`.
///
/// # Errors
///
/// [`ImageError::Unsupported`] for SVG,
/// [`ImageError::TooLarge`] past the budget, [`ImageError::Empty`] for a
/// picture of no pixels, [`ImageError::Malformed`] for a file the decoder
/// cannot read.
pub fn decode(image: &ImageData) -> Result<Pixels, ImageError> {
    match image.format {
        ImageFormat::Rgba8(alpha) => {
            check_size(image.width, image.height)?;
            image.check_pixels()?;
            let bytes = match alpha {
                Alpha::Straight => image.bytes.to_vec(),
                Alpha::Premultiplied => image
                    .bytes
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(unpremultiply)
                    .collect(),
            };
            Ok(Pixels {
                width: image.width,
                height: image.height,
                samples: Samples::Eight(bytes),
            })
        }
        ImageFormat::Png => from_png::decode(&image.bytes),
        ImageFormat::Jpeg => from_jpeg::decode(&image.bytes),
        ImageFormat::Gif => from_gif::decode(&image.bytes),
        ImageFormat::Bmp => via_image::decode(&image.bytes, Codec::Bmp),
        ImageFormat::Webp => via_image::decode(&image.bytes, Codec::WebP),
        ImageFormat::Tiff => from_tiff::decode(&image.bytes),
        ImageFormat::Svg(origin) => Err(ImageError::Unsupported(ImageFormat::Svg(origin))),
    }
}

/// One premultiplied pixel with its colour divided back out of its alpha,
/// rounded to the nearest level; a transparent pixel stays black.
pub fn unpremultiply(px: &[u8; 4]) -> [u8; 4] {
    let a = px[3];
    if a == 0 {
        return [0, 0, 0, 0];
    }
    let channel = |i: usize| {
        let c = u32::from(px[i]);
        u8::try_from((c * 255 + u32::from(a) / 2) / u32::from(a)).unwrap_or(u8::MAX)
    };
    [channel(0), channel(1), channel(2), a]
}

#[cfg(test)]
mod retention_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tiff_webp_tests;
