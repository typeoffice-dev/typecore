//! [`TextMeasurer`] trait + heuristic / opentype-backed implementations.
//!
//! The trait abstracts the
//! `measure_text_width` / `get_line_height_ratio` / `get_ascender_ratio`
//! triplet so callers (e.g. [`crate::wrap_paragraph`]) stay backend-
//! agnostic.
//!
//! Two backends ship in the crate:
//!
//! - [`HeuristicTextMeasurer`] - delegates to [`crate::text_measure`]
//!   (heuristic + offline-extracted fallback metrics). Default for any
//!   environment without ttf data.
//! - [`OpentypeTextMeasurer`] - owns a [`FontResolver`] and queries it
//!   per-name. The resolver is responsible for `mapping` and CJK
//!   fallback walking; the measurer only knows `name → Arc<FontFace>`.
//!
//! ## Resolver responsibility (single source for name resolution)
//!
//! The measurer asks the resolver, and the resolver does **all** name
//! resolution: the mapping and CJK fallback walk is
//! [`crate::standard_resolver_chain`]'s alone, so no second statement of
//! the chain can drift from it. Construct with
//! [`OpentypeTextMeasurer::from_fonts`] for the standard
//! `Mapped(Cjk(Buffer))` chain, or [`OpentypeTextMeasurer::with_resolver`]
//! when you want to plug in a custom resolver (e.g.
//! [`crate::deck_resolver`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::candidates::{ChainOrder, FontChain};
use crate::cjk_fallback::CjkPlatform;
use crate::extracted_metrics::Face as ExtractedFace;
use crate::fallback::RunGlyphs;
use crate::font_resolver::{
    BufferFontResolver, CjkFallbackResolver, FontResolver, FontVariantResolver, MappedFontResolver,
};
use crate::mapping::FontMapping;
use crate::opentype::FontFace;
use crate::script_context::ScriptFontContext;
use crate::shaping::{
    AdvanceGrid, KernThreshold, MissingGlyphAdvance, ShapeOptions, VerticalForms, turned_glyph,
};
use crate::text_measure;
use crate::text_model::RunProperties;
use ttf_parser::{GlyphId, Tag};
use typecore_units::Pt;

mod column;
mod heuristic;
mod ideographic;
mod kumimoji;
mod line_height;
mod measurer;
mod opentype_measurer;
mod opentype_runs;
mod paired;
mod upright;

pub use column::*;
pub use heuristic::*;
pub use kumimoji::*;
pub use line_height::*;
pub use measurer::*;
pub use opentype_measurer::*;
pub use paired::*;

/// Variable-font axis tag for weight (`wght`).
const AXIS_WGHT: Tag = Tag::from_bytes(b"wght");
/// Variable-font axis tag for italic (`ital`).
const AXIS_ITAL: Tag = Tag::from_bytes(b"ital");

/// Apply style-driven variation axes (`wght`, `ital`) when the face is
/// a variable font. For static faces or default style, returns the
/// original `Arc<FontFace>` unchanged. KDD-13 implementation.
fn apply_style_variations(face: Option<Arc<FontFace>>, style: FontStyle) -> Option<Arc<FontFace>> {
    let arc = face?;
    if !arc.is_variable() || (!style.bold && !style.italic) {
        return Some(arc);
    }
    let mut owned: FontFace = (*arc).clone();
    if style.bold {
        owned.set_variation(AXIS_WGHT, 700.0);
    }
    if style.italic {
        owned.set_variation(AXIS_ITAL, 1.0);
    }
    Some(Arc::new(owned))
}

const DEFAULT_LINE_HEIGHT_RATIO: f64 = 1.2;
const DEFAULT_ASCENDER_RATIO: f64 = 1.0;

/// Combined bold + italic state passed to text measurement.
///
/// Replaces the previous `bold: bool` parameter on
/// [`TextMeasurer::measure_text_width`]. Italic is plumbed through D0;
/// italic-aware advance computation lands in D3 (KDD-13) - until then
/// implementations may treat `italic` as informational.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct FontStyle {
    /// Bold weight signal - equivalent to `<a:rPr b="1">`.
    pub bold: bool,
    /// Italic posture signal - equivalent to `<a:rPr i="1">`.
    pub italic: bool,
}

/// The box a run occupies when the run's own content, and not the
/// characters it carries, decides how much room it takes.
///
/// A run that answers one of these is drawn as a single unit: it never
/// breaks across lines, its advance is not a measurement of its text,
/// and its height is not its font size times a line-height ratio. Every
/// figure is in pixels, and the ascent and descent are both positive,
/// measured from the baseline the run sits on.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct AtomicRunBox {
    /// The advance width the run takes on its line.
    pub advance: f64,
    /// How far the run reaches above its baseline.
    pub ascent: f64,
    /// How far it reaches below.
    pub descent: f64,
}

impl AtomicRunBox {
    /// Ascent plus descent: how tall a line holding the run has to be.
    #[must_use]
    pub fn height(&self) -> f64 {
        self.ascent + self.descent
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod kumimoji_tests;
