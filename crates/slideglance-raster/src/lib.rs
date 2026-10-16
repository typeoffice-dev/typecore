//! The raster backend: a display list drawn into pixels, for the screen and for PNG.
//!
//! The backend reads only the display list (`slideglance-draw`), so its
//! pixels draw what the SVG and the PDF draw. Paths, paints, clips, masks
//! and group opacity are drawn by `vello_cpu`; a filter's primitives are
//! computed here on the pixels of the filtered group ([`filter`]), since
//! the engine offers only a few of them. A glyph run is drawn as the
//! outlines of its glyphs from the faces the caller hands beside the list
//! (index for index with its face table), the same outlines the SVG writer
//! writes. A picture is decoded by `slideglance-image`; an SVG picture is
//! read into display list items there and drawn by this same code.
//!
//! Determinism: the engine runs single-threaded at its scalar level on
//! every target (`fearless_simd`'s fallback, never the level a machine
//! detects), and the colour-space conversions and kernels of the filters
//! use `libm`, so the same list gives the same pixels everywhere this code
//! runs. The curve stroker and flattener are `kurbo`'s.
//!
//! Memory: the target holds width times height times four bytes, at most
//! [`MAX_PIXELS`] pixels. Each mask nesting level holds one more buffer the
//! size of the target it draws into, each pattern one tile no larger than
//! the target, and a filter one 16-byte-a-pixel plane per live primitive
//! result over its region cut to what can reach the target, at most
//! [`MAX_PIXELS`] pixels. A picture file is decoded once per call however
//! often the list draws it, and held until the call returns: one decoded
//! copy per distinct picture of the list (at most
//! `slideglance_image::MAX_PIXELS` pixels each), counted in
//! [`Raster::decoded`]. Nothing is kept between calls: the faces and the
//! picture bytes the caller hands over are referenced only while the call
//! runs.

mod canvas;
mod convert;
mod error;
mod filter;
mod group;
mod outline;
mod output;
mod paint;
mod picture;

pub use error::RasterError;
pub use output::Raster;

use std::sync::Arc;

use slideglance_draw::{Affine, DisplayList, Item};
use slideglance_font::FontFace;

/// The most pixels a target or a filter's working area may hold:
/// 2^26, 8192 by 8192.
pub const MAX_PIXELS: u64 = 1 << 26;

/// The longest side a target may have, the engine's limit.
const MAX_SIDE: u32 = u16::MAX as u32;

/// `list` drawn at `scale` device pixels to the slide's px, its glyph runs
/// drawn from `faces` (`faces[i]` for the list's face `i`). The target is
/// the slide's size times `scale`, each side rounded to the nearest pixel
/// and at least one, transparent where nothing is drawn.
///
/// # Errors
///
/// [`RasterError::Invalid`] when the list breaks one of its own rules,
/// [`RasterError::Scale`] for a scale that is not a number above zero,
/// [`RasterError::TooLarge`] past [`MAX_PIXELS`], [`RasterError::NoFace`]
/// for a glyph run whose face `faces` does not hold, and
/// [`RasterError::Image`] for a picture that cannot be decoded.
pub fn render(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
    scale: f64,
) -> Result<Raster, RasterError> {
    if !scale.is_finite() || scale <= 0.0 {
        return Err(RasterError::Scale(scale));
    }
    let bounds = list.bounds();
    let side = |v: f64| {
        let px = (v * scale).round().max(1.0);
        if px > f64::from(MAX_SIDE) {
            u32::MAX
        } else {
            // Rounded and within the engine's side, so the cast is exact.
            px as u32
        }
    };
    let (width, height) = (side(bounds.width), side(bounds.height));
    render_items(
        list,
        faces,
        &list.items,
        Affine::scale(scale, scale),
        width,
        height,
    )
}

/// `items`, which name `list`'s faces and images, drawn through
/// `transform` (their space to device pixels) into a target `width` by
/// `height` pixels. What a PDF page draws as pixels (a filtered group)
/// goes through here, so it holds the same pixels a PNG of the slide does.
///
/// # Errors
///
/// The errors of [`render`], with [`RasterError::TooLarge`] for a target
/// with a side of zero or past the limits.
pub fn render_items(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
    items: &[Item],
    transform: Affine,
    width: u32,
    height: u32,
) -> Result<Raster, RasterError> {
    list.validate()?;
    let mut painter = canvas::Painter::new(faces);
    let mut target = canvas::Target::new(width, height)?;
    painter.items(&mut target, list, items, convert::affine(transform))?;
    let pixels = target.finish();
    let (losses, decoded) = painter.finish();
    Ok(Raster::new(
        u32::from(pixels.width()),
        u32::from(pixels.height()),
        pixels,
        losses,
        decoded,
    ))
}

#[cfg(test)]
mod tests;
