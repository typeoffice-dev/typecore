//! Why a display list could not be written as SVG.

use std::error::Error;
use std::fmt;

use typecore_draw::DrawError;
use typecore_raster::RasterError;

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
    /// Decoded pixels could not be encoded as PNG.
    Png(String),
    /// A solid could not be drawn into pixels.
    Raster(RasterError),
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
            Self::Png(e) => write!(f, "decoded pixels could not be encoded as PNG: {e}"),
            Self::Raster(e) => write!(f, "a solid could not be drawn into pixels: {e}"),
            Self::UnsafeLink(url) => write!(f, "the link {url:?} names a scheme that runs code"),
        }
    }
}

impl Error for SvgError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Invalid(e) => Some(e),
            Self::Raster(e) => Some(e),
            _ => None,
        }
    }
}

impl From<DrawError> for SvgError {
    fn from(e: DrawError) -> Self {
        Self::Invalid(e)
    }
}
