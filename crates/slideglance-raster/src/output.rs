//! A drawn target: its pixels, premultiplied, and what was not drawn.

use png::{BitDepth, ColorType, Compression, Encoder};
use slideglance_image::SvgLoss;
use vello_cpu::Pixmap;

use crate::error::RasterError;

/// Pixels a display list was drawn into.
#[derive(Clone, Debug)]
pub struct Raster {
    width: u32,
    height: u32,
    pixmap: Pixmap,
    /// What an SVG picture held that was not drawn, each kind once, in
    /// order (`slideglance_image::SvgPicture::losses` of every SVG picture
    /// drawn).
    pub losses: Vec<SvgLoss>,
}

impl Raster {
    pub(crate) fn new(width: u32, height: u32, pixmap: Pixmap, losses: Vec<SvgLoss>) -> Self {
        Self {
            width,
            height,
            pixmap,
            losses,
        }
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
            .chunks_exact(4)
            .flat_map(slideglance_image::unpremultiply)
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
