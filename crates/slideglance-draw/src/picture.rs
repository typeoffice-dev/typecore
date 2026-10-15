//! Pictures: an image's pixels drawn into a rectangle.
//!
//! The image bytes live once in the display list's image table and a
//! picture names them by [`ImageId`], so a logo on every slide is held once.
//! `slideglance-render` resolves how the image fits its box (SVG's
//! `preserveAspectRatio`, a picture's crop and stretch) into the
//! destination and source rectangles, so a backend only maps one rectangle
//! of pixels onto another.

use std::sync::Arc;

use crate::error::{DrawError, Opacity};
use crate::geom::Rect;

/// An image in a display list's image table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ImageId(u32);

impl ImageId {
    /// The id of the image at `index` in the image table.
    pub(crate) fn from_index(index: usize) -> Option<Self> {
        u32::try_from(index).ok().map(Self)
    }

    /// The image's index in the display list's image table.
    #[must_use]
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// The encoding an image's bytes are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    /// PNG.
    Png,
    /// JPEG.
    Jpeg,
    /// GIF.
    Gif,
    /// BMP, as a metafile's bitmap lifts out (`slideglance-emf`).
    Bmp,
    /// TIFF.
    Tiff,
    /// WebP.
    Webp,
    /// An SVG document: an `<asvg:svgBlip>`, or a metafile played to SVG.
    Svg,
}

/// An image's bytes and its size in pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageData {
    /// The encoding of `bytes`.
    pub format: ImageFormat,
    /// The complete file, shared by every display list holding it.
    pub bytes: Arc<[u8]>,
    /// The width in pixels; for SVG, its intrinsic width in px.
    pub width: u32,
    /// The height in pixels; for SVG, its intrinsic height in px.
    pub height: u32,
}

/// An image drawn into a rectangle.
///
/// Invariants, checked by [`Picture::new`]: the destination covers some
/// area, and the source, when given, covers some area. Whether the image is
/// in the display list and the source lies inside it are checked by the
/// display list's `validate`.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    image: ImageId,
    dest: Rect,
    source: Option<Rect>,
    /// The picture's opacity, as a picture's alpha modulation sets it.
    pub opacity: Opacity,
}

impl Picture {
    /// The picture drawing `source` of `image` (the whole image for `None`),
    /// in the image's pixels, into `dest` in user space.
    ///
    /// # Errors
    ///
    /// [`DrawError::NoArea`] when `dest` or `source` covers no area.
    pub fn new(image: ImageId, dest: Rect, source: Option<Rect>) -> Result<Self, DrawError> {
        if !dest.has_area() {
            return Err(DrawError::NoArea("a picture's destination"));
        }
        if source.is_some_and(|s| !s.has_area()) {
            return Err(DrawError::NoArea("a picture's source"));
        }
        Ok(Self {
            image,
            dest,
            source,
            opacity: Opacity::OPAQUE,
        })
    }

    /// The image drawn.
    #[must_use]
    pub fn image(&self) -> ImageId {
        self.image
    }

    /// Where the image is drawn, in user space.
    #[must_use]
    pub fn dest(&self) -> Rect {
        self.dest
    }

    /// Which pixels of the image are drawn; `None` for all of them.
    #[must_use]
    pub fn source(&self) -> Option<Rect> {
        self.source
    }

    /// The source rectangle in pixels, the whole image for `None`.
    #[must_use]
    pub fn source_in(&self, image: &ImageData) -> Rect {
        self.source.unwrap_or(Rect::new(
            0.0,
            0.0,
            f64::from(image.width),
            f64::from(image.height),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id() -> ImageId {
        ImageId::from_index(0).expect("small")
    }

    #[test]
    fn a_picture_draws_into_an_area() {
        assert!(Picture::new(id(), Rect::new(0.0, 0.0, 10.0, 5.0), None).is_ok());
        assert_eq!(
            Picture::new(id(), Rect::new(0.0, 0.0, 10.0, 0.0), None),
            Err(DrawError::NoArea("a picture's destination"))
        );
        assert_eq!(
            Picture::new(
                id(),
                Rect::new(0.0, 0.0, 10.0, 5.0),
                Some(Rect::new(0.0, 0.0, 0.0, 3.0))
            ),
            Err(DrawError::NoArea("a picture's source"))
        );
    }

    #[test]
    fn no_source_means_every_pixel() {
        let image = ImageData {
            format: ImageFormat::Png,
            bytes: Arc::from(Vec::new()),
            width: 40,
            height: 30,
        };
        let picture = Picture::new(id(), Rect::new(0.0, 0.0, 10.0, 5.0), None).expect("valid");
        assert_eq!(picture.source_in(&image), Rect::new(0.0, 0.0, 40.0, 30.0));
    }
}
