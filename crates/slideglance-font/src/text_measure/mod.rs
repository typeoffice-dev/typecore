//! Text width / line-height estimation.
//!
//! Uses the offline-extracted character width tables from
//! [`crate::fallback_metrics`] when the requested font has them, and
//! falls back to a category-based heuristic otherwise.
//!
//! ## Heuristic ratios (no metrics available)
//!
//! | category | ratio (× fontSize) | members |
//! |----------|-------------------|---------|
//! | narrow   | 0.30 | space, `! , . : ; i j l 1 \| ' ( ) [ ] { }` |
//! | normal   | 0.60 | every other Latin / non-CJK code point |
//! | wide     | 1.00 | every CJK code point per [`is_cjk_codepoint`] |
//!
//! Bold faces multiply Latin widths by `1.05` (`BOLD_FACTOR`); CJK
//! characters are not widened.
//!
//! ## CJK detection
//!
//! [`is_cjk_codepoint`] covers CJK ideographs, Hiragana / Katakana,
//! full-width Latin / symbols, CJK Compatibility Ideographs, CJK
//! Unified Ideographs Extension B, and the full Hangul ranges. Used
//! both for category assignment and for [`crate::text_wrap`]'s
//! segmentation heuristic.

use crate::fallback_metrics::{FontMetrics, get_font_metrics};
use crate::font_metric::metric_for_family;

mod codepoints;
mod measure;
mod orientation;
mod script;

pub use codepoints::*;
pub use measure::*;
pub use orientation::*;
pub use script::*;

/// `96 / 72` - pixel per typographic point (CSS reference DPI).
const PX_PER_PT: f64 = 96.0 / 72.0;
/// Latin width multiplier applied when the run is bold.
pub(crate) const BOLD_FACTOR: f64 = 1.05;
/// Heuristic line-height ratio when no font metrics are available
/// (matches CSS `normal` line-height for default UA fonts).
const DEFAULT_LINE_HEIGHT_RATIO: f64 = 1.2;
/// Heuristic ascender ratio when no font metrics are available.
const DEFAULT_ASCENDER_RATIO: f64 = 1.0;

/// Heuristic width ratio for narrow Latin glyphs (× fontSize).
const NARROW_RATIO: f64 = 0.3;
/// Heuristic width ratio for normal Latin glyphs (× fontSize).
const NORMAL_RATIO: f64 = 0.6;
/// Heuristic width ratio for wide / CJK glyphs (× fontSize).
///
/// `PowerPoint`'s actual rendered advance for CJK ideographs is roughly
/// `0.95 em` for the common KR / SC / TC / JP sans-serif faces (the
/// remaining 0.05 em is glyph side-bearing inside the em-square). Using
/// `1.0` here over-measures Korean / Chinese / Japanese paragraphs by
/// ~5 % and triggers wraps on lines that fit in `PowerPoint` - most
/// visibly on layout placeholders that pack glyphs into a tight box
/// (e.g. Korean `정 성 제 안 서` in a 113 px badge).
const WIDE_RATIO: f64 = 0.95;
/// Width ratio for halfwidth CJK glyphs (U+FF61-FF9F Halfwidth Katakana,
/// U+FFA0-FFDC Halfwidth Hangul). These are half the em-square wide, so
/// they measure more like Latin glyphs than full-width CJK.
pub const HALFWIDTH_RATIO: f64 = 0.5;

#[cfg(test)]
mod tests;
