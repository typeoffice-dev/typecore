//! Why a display list could not be written as SVG.

use std::error::Error;
use std::fmt;

use slideglance_draw::{DrawError, ImageFormat};
use slideglance_image::ImageError;

/// Why a display list could not be written as SVG.
#[derive(Debug, Clone, PartialEq)]
pub enum SvgError {
    /// The display list breaks one of its own rules (`DisplayList::validate`).
    Invalid(DrawError),
    /// The list holds something this writer does not write yet.
    NotImplemented(&'static str),
    /// A glyph run names a face of the list's face table that no face was
    /// given for.
    NoFace(usize),
    /// A picture's image is in a format no SVG viewer is relied on to
    /// decode, and this writer cannot re-encode it.
    UnsupportedImage(ImageFormat),
    /// A picture this writer re-encodes could not be decoded.
    Image(ImageError),
    /// Decoded pixels could not be encoded as PNG.
    Png(String),
    /// A link names a scheme that runs code or carries a document when
    /// followed (`javascript:`, `vbscript:`, `data:`), which an SVG viewer
    /// in a browser would execute or open.
    UnsafeLink(String),
}

impl fmt::Display for SvgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(e) => write!(f, "the display list is not valid: {e}"),
            Self::NotImplemented(what) => write!(f, "{what} is not implemented in the SVG writer"),
            Self::NoFace(index) => write!(f, "no face was given for face {index} of the list"),
            Self::UnsupportedImage(format) => {
                write!(f, "a {format:?} picture cannot be written into SVG")
            }
            Self::Image(e) => write!(f, "a picture could not be re-encoded: {e}"),
            Self::Png(e) => write!(f, "decoded pixels could not be encoded as PNG: {e}"),
            Self::UnsafeLink(url) => write!(f, "the link {url:?} names a scheme that runs code"),
        }
    }
}

impl Error for SvgError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Invalid(e) => Some(e),
            Self::Image(e) => Some(e),
            _ => None,
        }
    }
}

impl From<DrawError> for SvgError {
    fn from(e: DrawError) -> Self {
        Self::Invalid(e)
    }
}
