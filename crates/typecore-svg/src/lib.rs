//! The SVG backend: a display list written as one SVG document.
//!
//! The writer reads only the display list (`typecore-draw`), so the SVG
//! draws what the screen, PNG and PDF draw. Every item maps onto one SVG
//! construct: a path onto `<path>`, a group onto `<g>` with its transform,
//! filter, clip, mask and opacity (the order SVG applies them in is the
//! order the display list states), a picture onto a nested viewport over
//! the image, and a group's link onto `<a>`. A move inside the document is
//! written as the fragment its product names it by ([`JumpFragments`]). Gradients, patterns, clips,
//! masks, filters and images are gathered in one `<defs>`, every one in
//! `userSpaceOnUse` units, with ids minted in writing order so the same
//! list always gives the same bytes.
//!
//! A glyph run is written as the outlines of its glyphs, drawn from the
//! faces the caller hands beside the list (the renderer's
//! `Rendered::faces`, index for index with the list's face table), with its
//! characters in `aria-label`. `<text>` is not written: a viewer would draw
//! it in whatever fonts it holds, and the same list would not give the same
//! picture everywhere.
//!
//! A solid ([`Surface::Solid`](typecore_draw::Surface)) is the one item written as pixels: SVG has
//! no way to tell which of its planes is nearest the viewer, so `typecore-raster` draws it and the
//! document holds the picture.

mod error;
mod filter;
mod fmt;
mod glyphs;
mod image;
mod paint;
mod writer;

pub use error::SvgError;

use std::sync::Arc;

use typecore_draw::{DisplayList, Jump};
use typecore_font::FontFace;

/// How a product names a move inside its document as the fragment of an
/// `href`, which the page holding the SVG answers.
pub trait JumpFragments {
    /// The fragment `jump` is written as, without its `#`; `None` writes no
    /// link for it.
    fn fragment(&self, jump: &Jump) -> Option<String>;
}

impl<F: Fn(&Jump) -> Option<String>> JumpFragments for F {
    fn fragment(&self, jump: &Jump) -> Option<String> {
        self(jump)
    }
}

/// `list` as an SVG document, the page's size in px as its width, height
/// and view box, its glyph runs drawn from `faces` (`faces[i]` for the
/// list's face `i`), its moves inside the document written as `fragments`
/// names them.
///
/// # Errors
///
/// [`SvgError::Invalid`] when the list breaks one of its own rules
/// (`DisplayList::validate`), [`SvgError::NoFace`] for a glyph run whose
/// face `faces` does not hold,
/// [`SvgError::Png`] when decoded pixels cannot be encoded,
/// [`SvgError::Raster`] when a solid cannot be drawn into pixels, and
/// [`SvgError::UnsafeLink`] for a link that would run code.
pub fn write_svg(
    list: &DisplayList,
    faces: &[Arc<FontFace>],
    fragments: &dyn JumpFragments,
) -> Result<String, SvgError> {
    list.validate()?;
    writer::Writer::new(list, faces, fragments).document()
}

#[cfg(test)]
mod tests;
