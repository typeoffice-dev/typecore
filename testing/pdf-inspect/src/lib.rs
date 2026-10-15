//! What a test reads out of a PDF the exporter wrote: byte searches over
//! the file, its objects and streams inflated, its syntax as tokens, the
//! text objects of a page, and the text they read back to through the
//! `ToUnicode` map.
//!
//! Most of it reads the files `slideglance-pdf` writes and no others:
//! enough of the grammar for those streams and dictionaries, not a PDF
//! parser. [`read_glyphs`] is the exception: it reads any page's glyphs
//! (PowerPoint's Quartz export as well as ours) through a lexer that
//! reports malformed input as a [`GlyphError`] instead of panicking. It
//! is test support, taken as a dev-dependency by the crates that write
//! PDFs and assert on them, so one reader stands behind every assertion
//! rather than a copy per crate.

#![deny(missing_docs)]

mod bytes;
mod cmap;
mod document;
mod font;
mod glyph_error;
mod glyphs;
mod objects;
mod paint;
mod streams;
mod syntax;
mod text;
mod text_state;
mod tokens;

pub use bytes::{contains, count, find};
pub use font::strip_subset_tag;
pub use glyph_error::GlyphError;
pub use glyphs::{Glyph, GlyphPage, read_glyphs};
pub use objects::{Object, object_with, objects, objects_with, page_stream};
pub use paint::ShadedClip;
pub use streams::{inflated_streams, page_content};
pub use text::{
    Item, TextObject, document_text, shown_text, text_objects, to_unicode, vertical_metrics, widths,
};
pub use tokens::{
    Token, array_after, names, numbers_after, ref_after, text_after, tokens, utf16be,
};
