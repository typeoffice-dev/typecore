// OOXML / OpenType identifiers are mixed-case proper nouns rather
// than code identifiers - same rationale as `mapping.rs`.
#![allow(clippy::doc_markdown)]

//! Text → glyph outlines (path-mode rendering).
//!
//! Produces the outlines of a string of text in a typeface as path
//! commands ([`OutlineCommand`]), and an SVG `<path d="...">` data string
//! written from those commands. Used by the renderer's path-mode output where text
//! is rendered as outlined glyphs (not `<text>` elements) so the
//! result is portable to viewers without the original font installed.
//!
//! Uses `ttf-parser`'s native [`OutlineBuilder`] trait. cmap-based
//! glyph selection (no shaping); see "Shaping" section below for the
//! per-script accuracy matrix.
//!
//! ## Decimal precision rule
//!
//! [`DEFAULT_DECIMAL_PLACES`] = `2` ⇒ coordinates are formatted to
//! `±0.005` units. Why 2:
//!
//! - At a typical fontSize of 18pt (24px) and unitsPerEm 1000, one
//!   font-unit ≈ `24 / 1000 ≈ 0.024 px`. Rounding output to 0.01 px
//!   loses ~0.4% of a font-unit - well below sub-pixel rendering
//!   thresholds even on 4× retina displays.
//! - Each coordinate emits ~6 chars (`-XXX.XX`); per-glyph SVG path
//!   data is ~20-100 commands, so ~80-600 bytes per glyph at this
//!   precision. Going to `3` places (~700-byte glyphs) shows no
//!   measurable rendering improvement; going to `1` introduces
//!   visible jitter on Bezier curves at 200%+ zoom.
//! - Matches the spec's `Path.toPathData(decimalPlaces=2)`
//!   default, so existing snapshot tests carry over without retuning.
//!
//! Override via [`text_to_svg_path_with_precision`] when:
//! - **Higher (3-4)**: when the renderer is targeting a 1× display at
//!   very large font sizes (>200pt) where rounding artifacts become
//!   visible on Beziers.
//! - **Lower (0-1)**: when SVG byte size dominates (web prefetch,
//!   inline `<svg>` in HTML emails, etc.) and pixel-perfection is
//!   not required.
//!
//! ## Shaping accuracy by script (cmap-only, no rustybuzz)
//!
//! `text_to_svg_path` translates each codepoint independently via
//! `cmap`. This produces correct glyph outlines for scripts that do
//! **not** require glyph substitution / clustering / re-ordering:
//!
//! | script | accuracy with cmap-only | needs shaping |
//! |--------|-------------------------|---------------|
//! | Latin / Cyrillic / Greek (basic) | ✓ accurate | only for ligatures (`fi`/`fl`) - most fonts treat as optional GSUB |
//! | Hiragana / Katakana / Hangul / CJK ideographs | ✓ accurate | only for vertical writing or Japanese ruby - out of scope |
//! | Hebrew | ⚠ misses presentation forms | shaping required for combining marks |
//! | Arabic / Syriac | ✗ wrong (no contextual joining) | **shaping mandatory** - initial / medial / final / isolated forms |
//! | Devanagari / Bengali / Gujarati / Tamil / etc. (Indic) | ✗ wrong (no cluster reordering) | **shaping mandatory** |
//! | Thai / Lao / Khmer / Myanmar | ⚠ partial | shaping needed for vowel/tone re-ordering |
//! | Math / emoji-heavy text | ⚠ partial | depends on GSUB substitutions in the font |
//!
//! When the renderer needs accurate output for the ✗ / ⚠ scripts, it
//! should plug in `rustybuzz` to shape each run before invoking the
//! outline builder. That refactor adds shaping in
//! `crate::FontFace::shape_run` (follow-up) and changes
//! `text_to_svg_path` to walk shaped GlyphInfos instead of `chars()`.
//! Until then, the renderer should fall back to text-mode
//! (`<text>` + `<tspan>`) for runs containing Arabic / Indic
//! codepoints, letting the browser's text engine handle shaping.

use std::fmt::Write;

use ttf_parser::OutlineBuilder;

use crate::opentype::FontFace;
use crate::shaping::{MissingGlyphAdvance, ShapeOptions, ShapedGlyph, glyph_advance_px, shape};

mod commands;
mod horizontal;
mod upright;

pub use commands::*;
pub use horizontal::*;
pub use upright::*;

/// Decimal places used when formatting path coordinates.
///
/// Matches the spec's `Path.toPathData(decimalPlaces=2)` default
/// in. Higher precision wastes
/// SVG bytes; lower precision shows pixel-level rounding artifacts at
/// large font sizes.
pub const DEFAULT_DECIMAL_PLACES: u8 = 2;

/// Glyph id 0, which every OpenType face defines and most draw as a
/// hollow box. What a reader sees where the face carries no glyph for
/// the character, rather than a blank the layout has already reserved
/// space for; shaping answers it for such a character, so the constant
/// is what a test measures the box by.
#[cfg(test)]
const NOTDEF: ttf_parser::GlyphId = ttf_parser::GlyphId(0);

/// The advance a character the face does not carry takes, as a fraction
/// of the em, when the face states none for its own `.notdef`.
///
/// Drawing and measurement both step such a character by
/// [`FontFace::missing_glyph_advance`], which reads glyph 0's `hmtx`
/// entry; this is only the value behind it for a face whose `hmtx`
/// has no entry there. It is the heuristic measurer's `normal` ratio,
/// so a measurement stays continuous with the no-font case.
pub const MISSING_GLYPH_ADVANCE_EM: f64 = 0.6;

#[cfg(test)]
mod tests;
