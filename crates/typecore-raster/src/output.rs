//! A drawn target: its pixels, premultiplied, and what was not drawn.

use std::sync::Arc;

use png::{BitDepth, ColorType, Compression, Encoder};
use typecore_image::{ImageError, SvgLoss};
use vello_cpu::Pixmap;

use crate::error::RasterError;

/// A picture that could not be decoded: where it stands on the target, in pixels, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct UndrawnPicture {
    /// The picture's frame on the target: left, top, width and height of its bounds.
    pub frame: [f64; 4],
    /// Why its file did not decode.
    pub error: ImageError,
}

/// Pixels a display list was drawn into.
#[derive(Clone, Debug)]
pub struct Raster {
    width: u32,
    height: u32,
    pixmap: Arc<Pixmap>,
    /// What an SVG picture held that was not drawn, each kind once, in
    /// order (`typecore_image::SvgPicture::losses` of every SVG picture
    /// drawn).
    pub losses: Vec<SvgLoss>,
    /// The pictures that could not be decoded, in drawing order: each is left as a white box
    /// on the target, which a host marks as a picture that cannot be shown.
    pub undrawn: Vec<UndrawnPicture>,
    decoded: usize,
    printed: (usize, usize),
    warped: (usize, usize),
}

impl Raster {
    pub(crate) fn new(
        width: u32,
        height: u32,
        pixmap: Arc<Pixmap>,
        losses: Vec<SvgLoss>,
        undrawn: Vec<UndrawnPicture>,
        (decoded, printed, warped): (usize, (usize, usize), (usize, usize)),
    ) -> Self {
        Self {
            width,
            height,
            pixmap,
            losses,
            undrawn,
            decoded,
            printed,
            warped,
        }
    }

    /// How many warp sources the call drew into a buffer, and how many it took from the
    /// warp source cache instead, drawn by an earlier call.
    #[must_use]
    pub fn warped(&self) -> (usize, usize) {
        self.warped
    }

    /// How many SVG pictures the call drew into a print raster
    /// (`print_size`), and how many it took from the print raster cache
    /// instead, drawn by an earlier call.
    #[must_use]
    pub fn printed(&self) -> (usize, usize) {
        self.printed
    }

    /// How many picture files the call decoded into pixels or read into
    /// items (an SVG picture): each distinct file once, however often the
    /// list draws it. The decoded copies were held until the call returned.
    #[must_use]
    pub fn decoded(&self) -> usize {
        self.decoded
    }

    /// The width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// The height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Four bytes a pixel, red, green, blue and alpha, rows top first, each
    /// colour already multiplied by its alpha (what a compositor blends).
    #[must_use]
    pub fn premultiplied(&self) -> &[u8] {
        self.pixmap.data_as_u8_slice()
    }

    /// Four bytes a pixel, red, green, blue and alpha, rows top first, with
    /// straight alpha (what PNG stores): each colour divided by its alpha,
    /// rounded to the nearest level.
    #[must_use]
    pub fn straight(&self) -> Vec<u8> {
        self.premultiplied()
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(typecore_image::unpremultiply)
            .collect()
    }

    /// The pixels as a PNG file of straight 8-bit RGBA. The encoder's
    /// settings are fixed, so the same pixels give the same bytes.
    ///
    /// # Errors
    ///
    /// [`RasterError::Png`] when the encoder refuses.
    pub fn to_png(&self) -> Result<Vec<u8>, RasterError> {
        let mut out = Vec::new();
        let mut encoder = Encoder::new(&mut out, self.width, self.height);
        encoder.set_color(ColorType::Rgba);
        encoder.set_depth(BitDepth::Eight);
        encoder.set_compression(Compression::Balanced);
        let mut writer = encoder
            .write_header()
            .map_err(|e| RasterError::Png(e.to_string()))?;
        writer
            .write_image_data(&self.straight())
            .map_err(|e| RasterError::Png(e.to_string()))?;
        writer
            .finish()
            .map_err(|e| RasterError::Png(e.to_string()))?;
        Ok(out)
    }
}
