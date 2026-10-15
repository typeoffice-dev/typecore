//! The SVG backend: a display list written as one SVG document.
//!
//! The writer reads only the display list (`slideglance-draw`), so the SVG
//! draws what the screen, PNG and PDF draw. Every item maps onto one SVG
//! construct: a path onto `<path>`, a group onto `<g>` with its transform,
//! filter, clip, mask and opacity (the order SVG applies them in is the
//! order the display list states), a picture onto a nested viewport over
//! the image, and a group's link onto `<a>`. Gradients, patterns, clips,
//! masks, filters and images are gathered in one `<defs>`, every one in
//! `userSpaceOnUse` units, with ids minted in writing order so the same
//! list always gives the same bytes.
//!
//! Glyph runs are not written yet: how text is carried into SVG (outlines
//! or positioned characters) is the text group's decision, and a list
//! holding one is refused with [`SvgError::NotImplemented`].

mod bounds;
mod error;
mod filter;
mod fmt;
mod image;
mod paint;
mod writer;

pub use error::SvgError;

use slideglance_draw::DisplayList;

/// `list` as an SVG document, the slide's size in px as its width, height
/// and view box.
///
/// # Errors
///
/// [`SvgError::Invalid`] when the list breaks one of its own rules
/// (`DisplayList::validate`), [`SvgError::NotImplemented`] for a glyph run,
/// [`SvgError::UnsupportedImage`] for a BMP or TIFF picture,
/// [`SvgError::Png`] when decoded pixels cannot be encoded, and
/// [`SvgError::UnsafeLink`] for a link that would run code.
pub fn write_svg(list: &DisplayList) -> Result<String, SvgError> {
    list.validate()?;
    writer::Writer::new(list).document()
}

#[cfg(test)]
mod tests;
