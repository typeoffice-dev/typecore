//! Why a display list could not be drawn into pixels.

use std::error::Error;
use std::fmt;

use slideglance_draw::DrawError;
use slideglance_image::ImageError;

/// Why a display list could not be drawn into pixels.
#[derive(Debug, Clone, PartialEq)]
pub enum RasterError {
    /// The display list breaks one of its own rules (`DisplayList::validate`).
    Invalid(DrawError),
    /// The scale is not a number above zero.
    Scale(f64),
    /// A target or a filter's working area has a side of zero, a side past
    /// the engine's 65535 pixels, or more than `MAX_PIXELS` pixels.
    TooLarge {
        /// The width asked for, in pixels.
        width: u64,
        /// The height asked for, in pixels.
        height: u64,
    },
    /// A glyph run names a face of the list's face table that no face was
    /// given for.
    NoFace(usize),
    /// A picture's image could not be decoded.
    Image(ImageError),
    /// Pixels could not be encoded as PNG.
    Png(String),
    /// Pixels given for a picture are not as many as its size holds.
    Pixels {
        /// The bytes given.
        given: usize,
        /// The picture's width and height, in pixels.
        width: u32,
        height: u32,
    },
}

impl fmt::Display for RasterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(e) => write!(f, "the display list is not valid: {e}"),
            Self::Scale(s) => write!(f, "a scale of {s} is not a number above zero"),
            Self::TooLarge { width, height } => write!(
                f,
                "a target of {width} by {height} pixels is empty or past the raster limits"
            ),
            Self::NoFace(index) => write!(f, "no face was given for face {index} of the list"),
            Self::Image(e) => write!(f, "a picture could not be decoded: {e}"),
            Self::Png(e) => write!(f, "the pixels could not be encoded as PNG: {e}"),
            Self::Pixels {
                given,
                width,
                height,
            } => write!(
                f,
                "{given} bytes of pixels are not a picture of {width} by {height} pixels"
            ),
        }
    }
}

impl Error for RasterError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Invalid(e) => Some(e),
            Self::Image(e) => Some(e),
            _ => None,
        }
    }
}

impl From<DrawError> for RasterError {
    fn from(e: DrawError) -> Self {
        Self::Invalid(e)
    }
}

impl From<ImageError> for RasterError {
    fn from(e: ImageError) -> Self {
        Self::Image(e)
    }
}
