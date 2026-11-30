// Same rationale as in `mapping.rs` - OOXML / Adobe / Google product
// names are mixed-case proper nouns rather than code identifiers, and
// wrapping every one in backticks would litter the rustdoc tables.
#![allow(clippy::doc_markdown)]

//! Fallback font metrics keyed by OSS family name.
//!
//! [`get_font_metrics`] resolves a PPTX typeface by **first** running it
//! through [`crate::mapping::get_mapped_font`] (the single source of
//! truth for "PPTX name → OSS replacement") and **then** looking up the
//! resulting OSS family name in this module's metric table. This makes
//! mapping.rs the only place that defines name → OSS-name resolution;
//! adding a new key here only requires an entry in mapping.rs (or this
//! file as the OSS endpoint), never both.
//!
//! ## Coverage
//!
//! | OSS family | source | per-character widths |
//! |-----------|--------|----------------------|
//! | Carlito (Calibri-compatible) | extracted | full ASCII + Latin-1 |
//! | Liberation Sans (Arial / Helvetica-compatible) | extracted | full ASCII + Latin-1 |
//! | Liberation Serif (Times-compatible) | extracted | full ASCII + Latin-1 |
//! | Noto Sans JP | extracted | full ASCII + Latin-1 |
//! | Noto Serif JP, Noto Sans / Serif KR, SC, TC | [`crate::extracted_metrics`], from each face's own file | full ASCII + Latin-1 |
//!
//! The seven Noto CJK cells other than Noto Sans JP read the table
//! `data/extract-metrics.py` writes: vertical metrics, the advances of
//! U+0020..U+00FF, `default_width` as the mean ASCII advance and
//! `cjk_width` as the advance of U+4E00.
//!
//! Liberation Mono (Courier-compatible, monospace) ships scalar metrics plus a
//! single representative width - every ASCII glyph in a monospace face
//! shares the same advance, so a single `default_width` is exact for
//! `\\u{20}..\\u{7e}` and a `cjk_width` covers full-width CJK glyphs in
//! mixed runs. Caladea (Cambria-compatible) ships scalar metrics and a
//! representative `default_width` derived from PT Serif's average
//! advance; per-character widths land alongside the offline-extraction
//! pipeline upgrade.
//!
//! ## CJK Script Equality
//!
//! Every CJK script (Jpan / Hang / Hans / Hant) x style (sans / serif)
//! has an entry, mirroring the 8 cells declared in `mapping.rs`, and
//! every cell carries per-character widths extracted from its own font
//! file. Every CJK script falls through the same lookup and
//! measurer-heuristic chain.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::extracted_metrics::extracted_face;
use crate::mapping::{FontMapping, default_font_mapping, get_mapped_font};

mod accessors;
mod carlito;
mod liberation_sans;
mod liberation_serif;
mod noto_sans_jp;

use accessors::*;
use carlito::*;
use liberation_sans::*;
use liberation_serif::*;
use noto_sans_jp::*;

/// Per-font metric data, scalar + optional per-character widths.
///
/// Scalar fields are always populated. `widths` is per-character; a
/// character without an entry measures by `cjk_width` when it is CJK
/// and by `default_width` otherwise.
pub struct FontMetrics {
    /// Em square in font units.
    pub units_per_em: u16,
    /// Ascender height in font units (positive).
    pub ascender: i16,
    /// Descender depth in font units (negative).
    pub descender: i16,
    /// Width applied to characters with no entry in `widths` and which
    /// are not CJK.
    pub default_width: u16,
    /// Width applied to CJK characters that have no explicit width entry.
    pub cjk_width: u16,
    /// OSS font family name - *exactly* matches the corresponding
    /// `mapping.rs` mapping target. Adding the OSS family name to a
    /// SVG `font-family` chain therefore reflects what the renderer's
    /// resolver would have chosen anyway.
    pub fallback_name: &'static str,
    widths: &'static [(char, u16)],
}

impl FontMetrics {
    /// Returns the width of `c` in font units, if the table has an entry.
    ///
    /// `widths` is a sorted slice; lookup uses `binary_search_by_key`
    /// for O(log n) access without heap allocation.
    #[must_use]
    pub fn width_of(&self, c: char) -> Option<u16> {
        self.widths
            .binary_search_by_key(&c, |&(k, _)| k)
            .ok()
            .map(|i| self.widths[i].1)
    }

    /// Number of width entries - exposed for tests and parity audits.
    #[must_use]
    pub fn widths_len(&self) -> usize {
        self.widths.len()
    }

    /// Raw sorted slice - exposed for sort-order validation in tests.
    #[must_use]
    pub fn widths_slice(&self) -> &'static [(char, u16)] {
        self.widths
    }
}

// ---------------------------------------------------------------------------
// Public lookup
// ---------------------------------------------------------------------------

/// Resolves a PPTX font name to its fallback metrics, or `None` when
/// the name has no registered OSS endpoint.
///
/// Resolution order:
///
/// 1. Direct match against an OSS family name (`Carlito`, `Liberation Sans`,
///    `Noto Sans JP`, …) - useful for callers that already resolved
///    through [`crate::mapping::get_mapped_font`].
/// 2. Run the input through [`crate::mapping::get_mapped_font`] and
///    look up the resulting OSS family name.
///
/// Step 2 ensures every PPTX name registered in `mapping.rs` is
/// covered automatically - adding a new mapping entry there makes its
/// metrics available here without further plumbing.
#[must_use]
pub fn get_font_metrics(font_family: &str) -> Option<&'static FontMetrics> {
    if font_family.is_empty() {
        return None;
    }
    if let Some(m) = metrics_for_oss_name(font_family) {
        return Some(m);
    }
    let mapped = get_mapped_font(font_family, cached_mapping())?;
    metrics_for_oss_name(&mapped)
}

/// Returns the OSS family name that the renderer should put on the
/// SVG `font-family` fallback list for `font_family`, or `None` when
/// the input has no registered OSS endpoint.
///
/// The result is identical to
/// `get_font_metrics(font_family).map(|m| m.fallback_name)` - by
/// invariant the metric's `fallback_name` matches `mapping.rs`'s
/// resolution target.
#[must_use]
pub fn get_metrics_fallback_font(font_family: &str) -> Option<&'static str> {
    get_font_metrics(font_family).map(|m| m.fallback_name)
}

/// OSS family name → metrics dispatch. Single source of truth for
/// the OSS endpoint side; expand here whenever a new OSS face gets
/// metric data extracted.
fn metrics_for_oss_name(name: &str) -> Option<&'static FontMetrics> {
    match name {
        "Carlito" => Some(carlito()),
        "Liberation Sans" => Some(liberation_sans()),
        "Liberation Serif" => Some(liberation_serif()),
        "Liberation Mono" => Some(liberation_mono()),
        "Caladea" => Some(caladea()),
        "Noto Sans JP" => Some(noto_sans_jp()),
        "Noto Serif JP" => Some(noto_serif_jp()),
        "Noto Sans KR" => Some(noto_sans_kr()),
        "Noto Serif KR" => Some(noto_serif_kr()),
        "Noto Sans SC" => Some(noto_sans_sc()),
        "Noto Serif SC" => Some(noto_serif_sc()),
        "Noto Sans TC" => Some(noto_sans_tc()),
        "Noto Serif TC" => Some(noto_serif_tc()),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
