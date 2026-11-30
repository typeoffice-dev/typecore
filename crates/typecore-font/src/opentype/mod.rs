//! `ttf-parser`-backed glyph metrics and family-name extraction.
//!
//! Replaces the `opentype.js` runtime from
//! /
//! . Provides the same surface needed by
//! the renderer: scalar metrics (`units_per_em`, ascender / descender,
//! cap- and x-height), glyph index lookup via `cmap`, horizontal
//! advance, and the OS/2-derived `font-family` name string.
//!
//! ## Self-borrow
//!
//! [`ttf_parser::Face`] borrows from its source `&[u8]`, so a `Face`
//! cannot be stored alongside the buffer it parses without a
//! self-referential structure. [`FontFace`] holds the bytes behind an
//! `Arc` and keeps the parsed face and its shaper beside them in one
//! (`crate::shaper`), made on first use; its scalar and per-glyph
//! helpers read a copy of the kept face.
//!
//! Higher layers (e.g. [`crate::OpentypeTextMeasurer`]) keep a
//! `FontFace` per loaded family and call its measurement helpers.

use std::fmt;
use std::sync::Arc;

use ttf_parser::{Face, FaceParsingError, GlyphId, Tag};

use crate::font_file::FontFile;
use crate::name_table::name_record_text;
use crate::shaper::{PlanKey, ShaperCache};
use crate::shaping::MissingGlyphAdvance;
use crate::text_path::MISSING_GLYPH_ADVANCE_EM;

mod face;
mod names;

pub use names::*;

/// Errors produced while constructing a [`FontFace`].
#[derive(Debug)]
pub enum FontError {
    /// `ttf-parser` rejected the bytes (truncated / unsupported tables).
    Parse(FaceParsingError),
}

impl fmt::Display for FontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(err) => write!(f, "failed to parse font: {err}"),
        }
    }
}

impl std::error::Error for FontError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Parse(_) => None,
        }
    }
}

impl From<FaceParsingError> for FontError {
    fn from(value: FaceParsingError) -> Self {
        Self::Parse(value)
    }
}

/// Shared font bytes + face index.
///
/// Holds the raw font data behind an `Arc` so it can be moved between
/// threads, cached, and serialized to disk. Construct with
/// [`FontFace::from_bytes`] which validates that the data parses;
/// subsequent metric / glyph queries read the face parsed once and kept.
///
/// The buffer is shared rather than owned because callers hold one
/// face per family-name alias and one per face of a collection. A
/// deep copy at either point multiplies the file: a host font walk
/// that reaches a 162 MB CJK collection with 35 faces produces
/// gigabytes of identical bytes. Cloning a `FontFace`, and building
/// several faces from one buffer via [`FontFace::from_shared`], cost
/// a reference count.
///
/// `face_index` is 0 for plain TTF / OTF; TTC containers use higher
/// indices. Use [`crate::ttc`] to enumerate TTC faces.
///
/// Variable font axes (e.g. `wght`, `wdth`) are stored via
/// [`FontFace::set_variation`] and applied when [`FontFace::face`]
/// parses the face; setting one discards the face kept for the axes
/// before.
#[derive(Clone, Debug)]
pub struct FontFace {
    source: FaceSource,
    face_index: u32,
    /// Variation axis settings: `(tag, value)` pairs accumulated via
    /// [`Self::set_variation`]. Empty for non-variable faces.
    variations: Vec<(Tag, f32)>,
    /// `head.unitsPerEm`, read once when the face is made: no variation
    /// moves it, and a measurer asks for it once per character, where
    /// reading it again meant parsing the face again.
    units_per_em: u16,
    /// Whether the face carries an `fvar` table, read once for the same
    /// reason.
    variable: bool,
    /// The face parsed, its shaper and its shaping plans, made on first
    /// use and shared by its clones ([`crate::shaper`]); a new axis
    /// starts a new one.
    shaper: Arc<ShaperCache>,
}

/// Where a face's bytes come from: a buffer the caller read, or a file
/// read the first time a face of it is asked about a glyph.
#[derive(Clone, Debug)]
enum FaceSource {
    Bytes(Arc<Vec<u8>>),
    File(Arc<FontFile>),
}

#[cfg(test)]
mod tests;
