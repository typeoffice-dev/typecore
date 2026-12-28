//! Picture decoding: a PNG, JPEG, GIF, BMP, TIFF or WebP file read into
//! straight RGBA pixels, and an SVG picture read into display list items
//! ([`read_svg`]).
//!
//! The renderer and the backends both need a picture's pixels:
//! `typeslides-render` to recolour or average a picture before it is drawn
//! (a colour change keyed on the picture's own pixels, the one colour
//! PowerPoint draws a 2 by 2 picture as), and a backend to draw a format it
//! cannot embed as it is (`typecore-svg` re-encodes a BMP, a TIFF and a
//! WebP as PNG; the raster and PDF backends decode every format). They sit in one row of the
//! dependency order and cannot reach each other, so the decoders live here,
//! once, below all of them.
//!
//! A picture is untrusted input. Its size is read from its header before
//! any pixel is decoded. A picture of at most [`MAX_PIXELS`] pixels is
//! decoded whole; a larger one is decoded reduced, halved `k` times (each
//! side rounded up) for the smallest `k` that fits [`MAX_PIXELS`], each
//! output pixel the mean of the block of input pixels it covers, as
//! PowerPoint holds such a picture ([`reduced_size`]). A side past 65535
//! pixels is refused, and so is a picture of more than [`MAX_READ_PIXELS`]. The pixels a call returns are the caller's: at most
//! [`MAX_PIXELS`] times 8 bytes (a 16-bit picture's RGBA), 96 MiB, released
//! when the caller drops them.
//!
//! A reduced picture is never held at its full size. PNG rows, GIF rows, TIFF
//! strips or tiles and JPEG blocks are decoded one by one into sums of the
//! output: a non-interlaced PNG or GIF holds one output row of sums, an
//! interlaced one 8 bytes an output pixel (16 for 16-bit samples). A
//! sequential JPEG is transformed straight to the reduced size in the DCT
//! domain (libjpeg's scaled inverse DCTs) and keeps no coefficients: about
//! 16 bytes an output pixel while its colour is converted. The decoders that
//! need more than the output are bounded by [`MAX_HELD_PIXELS`] input pixels,
//! a larger picture refused: a progressive JPEG keeps its coefficients (2
//! bytes a sample, at most 384 MiB at 4:4:4), a lossless JPEG its samples
//! and differences (6 bytes a sample), BMP and WebP their whole decoded frame
//! (3 or 4 bytes a pixel, at most 256 MiB) and a TIFF one row of its strips
//! or tiles (at most 10 bytes a pixel of that row).
//!
//! Decoding is deterministic: the JPEG decoder runs its scalar path on
//! every target (the workspace builds it without its SIMD features), so the
//! same file gives the same pixels on every platform. A JPEG of a coding
//! process it refuses (12-bit, arithmetic coded, lossless), and every JPEG
//! decoded reduced, is decoded by this crate's own decoder, in integers only;
//! the reduction is integer arithmetic throughout.

pub mod corrections;
mod from_gif;
mod from_jpeg;
mod from_jxr;
mod from_png;
mod from_tiff;
mod gif_frames;
mod header;
mod jpeg;
mod picture_work;
mod reduce;
mod svg;
mod tiff_jpeg;
mod tiff_palette;
mod via_image;
mod webp;

use std::error::Error;
use std::fmt;
use std::sync::Arc;

// The `image` crate's codec names are renamed apart from the display
// list's formats this crate decodes.
use image::ImageFormat as Codec;
use typecore_draw::{Alpha, DrawError, ImageData, ImageFormat};

use crate::reduce::Within;

pub use gif_frames::{
    FRAME_OVERHEAD, GifAnimation, GifFrame, MAX_FRAMES, SHORT_DELAY, gif_animation,
    gif_animation_size,
};
pub use header::{Header, tiff_header, webp_header};
pub use picture_work::PictureWork;
pub use svg::{
    SvgFonts, SvgLoss, SvgPicture, read_svg, read_svg_within, with_document as with_svg_document,
};

/// The most pixels a decoded picture has: a picture of more is decoded
/// halved until it fits ([`reduced_size`]).
///
/// From measurement, PowerPoint 16.114 for Mac
/// (`testing/powerpoint-probes/pictures-text`, deck `big`, the picture's size
/// in its saved PDF): it keeps a picture of 11,250,000 pixels whole (12500
/// by 900) and halves one of 13,500,000 (9000 by 6000 is held at 2250 by
/// 1500, so its halving, 4500 by 3000, was halved again). 4096 by 3072,
/// 12,582,912, lies between the two; the exact figure waits on a finer
/// measurement.
pub const MAX_PIXELS: u64 = 4096 * 3072;

/// The most input pixels a decoder that cannot stream holds whole: a
/// progressive or lossless JPEG, a BMP, a WebP, and one row of a TIFF's
/// strips or tiles. 8192 by 8192; a picture needing more is refused.
pub const MAX_HELD_PIXELS: u64 = 1 << 26;

/// The most input pixels of a picture that is read row by row: 23,170 by 23,170, above every
/// camera and scanner. A picture of one colour packs a thousand times smaller than its rows, so
/// the size it states, not the bytes it holds, is what reading it takes.
pub const MAX_READ_PIXELS: u64 = 1 << 29;

/// The longest side a decoded picture may have, which the decoders are
/// told as well; a picture with a longer side is refused.
const MAX_SIDE: u32 = 65_535;

/// The size a picture of `width` by `height` pixels decodes to: whole when
/// it holds at most [`MAX_PIXELS`] pixels, otherwise each side halved,
/// rounded up, as many times as it takes to fit (6000 by 6000 decodes to
/// 3000 by 3000, 9000 by 6000 to 2250 by 1500). `None` for a picture of no
/// pixels, with a side past 65535 or of more than [`MAX_READ_PIXELS`].
#[must_use]
pub fn reduced_size(width: u32, height: u32) -> Option<(u32, u32)> {
    let plan = reduce::plan(width, height, MAX_PIXELS).ok()?;
    Some((plan.out_width(), plan.out_height()))
}

/// Why a picture was not decoded.
#[derive(Debug, Clone, PartialEq)]
pub enum ImageError {
    /// The format is not one this crate decodes into pixels: an SVG
    /// picture, which [`read_svg`] reads into display list items instead.
    Unsupported(ImageFormat),
    /// The picture states a side past 65535 pixels, or more pixels than
    /// [`MAX_READ_PIXELS`], or than [`MAX_HELD_PIXELS`] for a decoder that holds the whole
    /// picture.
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
                "a picture of {width} by {height} pixels is past what is decoded"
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
    /// The pixel at (`x`, `y`) at eight bits a channel, as [`Pixels::to_rgba8`]
    /// rounds it; `None` outside the picture.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width {
            return None;
        }
        let at = (y as usize * self.width as usize + x as usize) * 4;
        match &self.samples {
            Samples::Eight(v) => v.get(at..at + 4)?.try_into().ok(),
            Samples::Sixteen(v) => {
                let wide: [u16; 4] = v.get(at..at + 4)?.try_into().ok()?;
                Some(wide.map(sixteen_to_eight))
            }
        }
    }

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

/// Refuses a picture of no pixels or of more than [`MAX_PIXELS`]: an animation's frames are
/// each held whole, and an animation is not decoded reduced.
fn check_size(width: u32, height: u32) -> Result<(), ImageError> {
    if width == 0 || height == 0 {
        return Err(ImageError::Empty);
    }
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(ImageError::TooLarge { width, height });
    }
    Ok(())
}

/// Refuses a picture whose decoder holds it whole past [`MAX_HELD_PIXELS`].
fn check_held(width: u32, height: u32) -> Result<(), ImageError> {
    if u64::from(width) * u64::from(height) > MAX_HELD_PIXELS {
        return Err(ImageError::TooLarge { width, height });
    }
    Ok(())
}

/// The pixels of `image`, reduced to at most [`MAX_PIXELS`] pixels.
///
/// # Errors
///
/// [`ImageError::Unsupported`] for SVG, [`ImageError::TooLarge`] for a side
/// past 65535, a picture past [`MAX_READ_PIXELS`] or one past [`MAX_HELD_PIXELS`] that its
/// decoder holds whole, [`ImageError::Empty`] for a picture of no pixels,
/// [`ImageError::Malformed`] for a file the decoder cannot read.
pub fn decode(image: &ImageData) -> Result<Pixels, ImageError> {
    decode_within(image, MAX_PIXELS)
}

/// The pixels reading `image` goes through, by the headers of its file: those it states, or those
/// of the frame, the strips or the tiles inside it, which state their size apart from it.
pub(crate) fn read_pixels(image: &ImageData) -> u64 {
    let stated = u64::from(image.width) * u64::from(image.height);
    let inside = match image.format {
        ImageFormat::Gif => from_gif::read_pixels(&image.bytes),
        ImageFormat::Tiff => from_tiff::read_pixels(&image.bytes),
        _ => None,
    };
    inside.map_or(stated, |inside| inside.max(stated))
}

/// The pixels of `image`, reduced to at most `budget` pixels (at most
/// [`MAX_PIXELS`]; a larger budget is taken as [`MAX_PIXELS`]): halved, each
/// side rounded up, as many times as it takes to fit.
///
/// The size `image` states, where it states one, bounds what is read: a file whose decoder finds
/// more pixels than the header it was placed by is refused.
///
/// # Errors
///
/// As [`decode`].
pub fn decode_within(image: &ImageData, budget: u64) -> Result<Pixels, ImageError> {
    let stated = u64::from(image.width) * u64::from(image.height);
    let budget = Within {
        made: budget.clamp(1, MAX_PIXELS),
        read: match stated {
            0 => MAX_READ_PIXELS,
            stated => stated,
        },
    };
    match image.format {
        ImageFormat::Rgba8(alpha) => {
            let plan = reduce::plan(image.width, image.height, budget)?;
            image.check_pixels()?;
            let straight = |px: &[u8; 4]| match alpha {
                Alpha::Straight => *px,
                Alpha::Premultiplied => unpremultiply(px),
            };
            let bytes = if plan.reduces() {
                let mut rows = reduce::Rows::new(plan);
                let mut line = Vec::with_capacity(image.width as usize * 4);
                for row in image.bytes.chunks_exact(image.width as usize * 4) {
                    line.clear();
                    line.extend(row.as_chunks::<4>().0.iter().flat_map(straight));
                    rows.push(&line);
                }
                rows.finish()?
            } else {
                match alpha {
                    Alpha::Straight => image.bytes.to_vec(),
                    Alpha::Premultiplied => image
                        .bytes
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .flat_map(unpremultiply)
                        .collect(),
                }
            };
            Ok(Pixels {
                width: plan.out_width(),
                height: plan.out_height(),
                samples: Samples::Eight(bytes),
            })
        }
        ImageFormat::Png => from_png::decode(&image.bytes, budget),
        ImageFormat::Jpeg => from_jpeg::decode(&image.bytes, budget),
        ImageFormat::Gif => from_gif::decode(&image.bytes, budget),
        ImageFormat::Bmp => via_image::decode(&image.bytes, Codec::Bmp, budget),
        ImageFormat::Webp => via_image::decode(&image.bytes, Codec::WebP, budget),
        ImageFormat::Tiff => from_tiff::decode(&image.bytes, budget),
        format @ (ImageFormat::Svg(_) | ImageFormat::Unread) => {
            Err(ImageError::Unsupported(format))
        }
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
mod reduce_tests;
#[cfg(test)]
mod retention_tests;
#[cfg(test)]
mod stated_size_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tiff_webp_tests;
