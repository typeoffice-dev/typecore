//! Why pages could not be written as PDF.

use std::error::Error;
use std::fmt;

use slideglance_draw::DrawError;
use slideglance_image::ImageError;
use slideglance_raster::RasterError;

/// Why pages could not be written as PDF.
#[derive(Debug, Clone, PartialEq)]
pub enum PdfError {
    /// No page was given.
    NoPages,
    /// A page's display list breaks one of its own rules
    /// (`DisplayList::validate`).
    Invalid {
        /// The page, 1-based.
        page: usize,
        /// The rule broken.
        error: DrawError,
    },
    /// A glyph run names a face of its list's face table that no face was
    /// given for.
    NoFace {
        /// The page, 1-based.
        page: usize,
        /// The index into the list's face table.
        index: usize,
    },
    /// A picture's image could not be decoded.
    Image {
        /// The page, 1-based.
        page: usize,
        /// Why.
        error: ImageError,
    },
    /// A filtered group could not be drawn into pixels.
    Raster {
        /// The page, 1-based.
        page: usize,
        /// Why.
        error: RasterError,
    },
    /// A link names a scheme that runs code or carries a document when
    /// followed (`javascript:`, `vbscript:`, `data:`).
    UnsafeLink {
        /// The page, 1-based.
        page: usize,
        /// The link as the list states it.
        url: String,
    },
}

impl fmt::Display for PdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPages => f.write_str("no pages to export"),
            Self::Invalid { page, error } => {
                write!(f, "page {page}: the display list is not valid: {error}")
            }
            Self::NoFace { page, index } => {
                write!(
                    f,
                    "page {page}: no face was given for face {index} of the list"
                )
            }
            Self::Image { page, error } => {
                write!(f, "page {page}: a picture could not be decoded: {error}")
            }
            Self::Raster { page, error } => {
                write!(
                    f,
                    "page {page}: a filtered group could not be drawn: {error}"
                )
            }
            Self::UnsafeLink { page, url } => {
                write!(
                    f,
                    "page {page}: the link {url:?} names a scheme that runs code"
                )
            }
        }
    }
}

impl Error for PdfError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Invalid { error, .. } => Some(error),
            Self::Image { error, .. } => Some(error),
            Self::Raster { error, .. } => Some(error),
            _ => None,
        }
    }
}

/// What a page's walk can fail with, before the page number is known to
/// it: [`PdfError`] without its page.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PageError {
    NoFace(usize),
    Image(ImageError),
    Raster(RasterError),
    UnsafeLink(String),
}

impl PageError {
    pub(crate) fn on(self, page: usize) -> PdfError {
        match self {
            Self::NoFace(index) => PdfError::NoFace { page, index },
            Self::Image(error) => PdfError::Image { page, error },
            Self::Raster(error) => PdfError::Raster { page, error },
            Self::UnsafeLink(url) => PdfError::UnsafeLink { page, url },
        }
    }
}
