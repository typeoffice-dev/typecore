//! Pictures: an image's pixels drawn into a rectangle.
//!
//! The image bytes live once in the display list's image table and a
//! picture names them by [`ImageId`], so a logo on every slide is held once.
//! `typeslides-render` resolves how the image fits its box (SVG's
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

/// How a decoded pixel's colour relates to its alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Alpha {
    /// The colour as it shows at full opacity, the alpha apart (PNG's
    /// convention).
    Straight,
    /// The colour already multiplied by the alpha, so no channel exceeds
    /// it (what a rasteriser composites with).
    Premultiplied,
}

/// The encoding an image's bytes are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    /// Decoded pixels: four bytes per pixel, red, green, blue and alpha,
    /// rows top first with no padding, so the bytes number width times
    /// height times four. What `typeslides-render` makes when it changes
    /// a picture's pixels itself (a colour change, an averaged tile), so
    /// it needs no encoder and a backend no decoder.
    Rgba8(Alpha),
    /// PNG.
    Png,
    /// JPEG.
    Jpeg,
    /// GIF.
    Gif,
    /// BMP, as a metafile's bitmap lifts out (`typecore-emf`).
    Bmp,
    /// TIFF.
    Tiff,
    /// WebP.
    Webp,
    /// An SVG document, and where it came from.
    Svg(SvgOrigin),
    /// Bytes no reader recognises: kept as they are, decoded by no backend, which draws a
    /// picture of them as a white box (a raster reports the box as a picture it could not
    /// draw), as PowerPoint 16.114 draws a picture part whose header does not read
    /// (measured). The image states no size: its width and height are 1.
    Unread,
}

impl ImageData {
    /// The picture of `bytes`, whose format no reader recognises ([`ImageFormat::Unread`]).
    #[must_use]
    pub fn unread(bytes: Arc<[u8]>) -> Self {
        Self {
            format: ImageFormat::Unread,
            bytes,
            width: 1,
            height: 1,
        }
    }
}

impl ImageFormat {
    /// Whether the bytes are an SVG document, whatever its origin.
    #[must_use]
    pub fn is_svg(self) -> bool {
        matches!(self, Self::Svg(_))
    }
}

/// Where an SVG picture's document came from, which decides how a PDF holds
/// it: PowerPoint 16.114 writes an `<asvg:svgBlip>` picture into its PDF as
/// a 300 dpi raster and a metafile's records as vectors
/// (`testing/powerpoint-probes/frames-and-pictures`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SvgOrigin {
    /// The SVG original of a blip (`<asvg:svgBlip>`).
    Blip,
    /// An EMF or WMF played to SVG (`typecore-emf`).
    Metafile,
}

/// An image's bytes and its size in pixels.
///
/// For [`ImageFormat::Rgba8`] the display list's `validate` checks that the
/// bytes are as many as the size asks for and, premultiplied, that no
/// channel exceeds its alpha; an encoded image is the backend's to decode.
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

impl ImageData {
    /// Decoded pixels `width` by `height`, four bytes each in `bytes`.
    ///
    /// # Errors
    ///
    /// The errors of [`ImageData::check_pixels`].
    pub fn rgba8(
        width: u32,
        height: u32,
        alpha: Alpha,
        bytes: Arc<[u8]>,
    ) -> Result<Self, DrawError> {
        let image = Self {
            format: ImageFormat::Rgba8(alpha),
            bytes,
            width,
            height,
        };
        image.check_pixels()?;
        Ok(image)
    }

    /// `Ok` when decoded pixels are as many as the size asks for and,
    /// premultiplied, no colour channel exceeds its alpha; always `Ok` for
    /// an encoded image.
    ///
    /// # Errors
    ///
    /// [`DrawError::PixelCount`] or [`DrawError::NotPremultiplied`].
    pub fn check_pixels(&self) -> Result<(), DrawError> {
        let ImageFormat::Rgba8(alpha) = self.format else {
            return Ok(());
        };
        let expected = u64::from(self.width) * u64::from(self.height) * 4;
        // A length past u64 cannot be held, so the conversion only fails
        // where the count cannot match anyway.
        let found = u64::try_from(self.bytes.len()).unwrap_or(u64::MAX);
        if found != expected {
            return Err(DrawError::PixelCount { expected, found });
        }
        if alpha == Alpha::Premultiplied
            && let Some(index) = self
                .bytes
                .as_chunks::<4>()
                .0
                .iter()
                .position(|px| px[..3].iter().any(|&c| c > px[3]))
        {
            return Err(DrawError::NotPremultiplied { pixel: index });
        }
        Ok(())
    }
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
    fn decoded_pixels_number_four_bytes_each() {
        let pixels = |n: usize| Arc::from(vec![0_u8; n]);
        assert!(ImageData::rgba8(3, 2, Alpha::Straight, pixels(24)).is_ok());
        assert_eq!(
            ImageData::rgba8(3, 2, Alpha::Straight, pixels(23)),
            Err(DrawError::PixelCount {
                expected: 24,
                found: 23
            })
        );
        assert!(ImageData::rgba8(3, 2, Alpha::Straight, pixels(28)).is_err());
        // An encoded image is the backend's to read.
        let png = ImageData {
            format: ImageFormat::Png,
            bytes: pixels(3),
            width: 100,
            height: 100,
        };
        assert_eq!(png.check_pixels(), Ok(()));
    }

    #[test]
    fn a_premultiplied_channel_never_exceeds_its_alpha() {
        // Half-transparent red, straight and premultiplied.
        let straight: Arc<[u8]> = Arc::from(vec![0, 0, 0, 0, 255, 0, 0, 128]);
        let premultiplied: Arc<[u8]> = Arc::from(vec![0, 0, 0, 0, 128, 0, 0, 128]);
        assert!(ImageData::rgba8(2, 1, Alpha::Straight, straight.clone()).is_ok());
        assert_eq!(
            ImageData::rgba8(2, 1, Alpha::Premultiplied, straight),
            Err(DrawError::NotPremultiplied { pixel: 1 })
        );
        assert!(ImageData::rgba8(2, 1, Alpha::Premultiplied, premultiplied).is_ok());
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
