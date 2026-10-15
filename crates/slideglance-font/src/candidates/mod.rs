//! The families a run may draw in, in the order the renderer tries
//! them, and the `font-family` value text mode writes from that list.
//!
//! Both halves of a render build this list: path mode walks it to find
//! the face it draws with, and the measurer that sizes the line walks
//! the same list through the same resolver, which is what keeps a line
//! laid out in the face it is drawn in. The list is built here, below
//! both, so neither can drift from the other.
//!
//! The order is: the run's own families, each with its OSS mapping, its
//! metric-compatible fallback and its platform CJK chain; then the
//! platform's Latin defaults; then the theme's `<a:font script="…">`
//! entries.

use std::collections::BTreeSet;

use crate::cjk_fallback::{CjkPlatform, get_cjk_fallback_fonts};
use crate::fallback_metrics::get_metrics_fallback_font;
use crate::font_metric::{metric_distance, metric_for_family, metric_siblings_of};
use crate::font_report::FontStep;
use crate::latin_defaults::{get_latin_os_defaults, get_missing_face_substitutes};
use crate::mapping::{FontMapping, get_mapped_font};
use std::sync::Arc;

use crate::font_resolver::FontResolver;
use crate::opentype::FontFace;
use crate::script_context::ScriptFontContext;
use crate::shaping::{KernThreshold, MissingGlyphAdvance};
use crate::text_measure::{Script, TextPart};
use crate::text_measurer::{FontStyle, OpentypeTextMeasurer};
use crate::text_model::RunProperties;

mod build;
mod chain;
mod family_value;
mod script_slots;

pub use build::*;
pub use chain::*;
pub use family_value::*;
pub use script_slots::*;

/// Return up to `top_n` typefaces from the static metric catalogue whose
/// PANOSE / OS/2 vector is closest to `family`'s vector.
///
/// "Static" means the catalogue is compiled in - there is no host font
/// scan, no network call, and no OS-specific data path. The same input
/// produces the same output in every target environment:
///
/// - Browsers (Chrome / Safari / Firefox / Edge) running the WASM build
/// - Node.js, Deno, Bun running the WASM build
/// - The native CLI on macOS / Windows / Linux
/// - Air-gapped / offline machines
fn static_metric_siblings(family: &str, top_n: usize) -> Vec<&'static str> {
    let Some(target) = metric_for_family(family) else {
        return Vec::new();
    };
    // The pool is the faces cut for the same script, not the whole
    // catalogue: proportions cannot tell a Latin text face from the
    // Latin in a face cut for Hangul, and putting the second in this
    // chain sends a deck's Latin to a Korean face.
    let mut scored: Vec<(&'static str, f32)> = metric_siblings_of(family)
        .map(|(name, vec)| (name, metric_distance(&target, vec)))
        .collect();
    scored.sort_by(|a, b| {
        a.1.partial_cmp(&b.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(b.0))
    });
    scored
        .into_iter()
        .take(top_n)
        .map(|(name, _)| name)
        .collect()
}

/// Build the ordered list of font-family names that the SVG would emit
/// for the given OOXML typeface inputs, *without* the surrounding
/// `font-family="..."` formatting and without the trailing generic
/// (`sans-serif` / `serif`).
///
/// Used by [`build_font_family_value`] to compose the final attribute
/// string and by `slideglance::font_usage` to expose the same chain to host
/// UIs (so a viewer can probe `document.fonts.check()` against each
/// entry to identify the actually-rendered font).
///
/// Returns an empty `Vec` when every supplied entry is `None` or empty.
#[must_use]
pub fn build_font_family_chain(
    fonts: &[Option<&str>],
    mapping: &FontMapping,
    cjk_platform: CjkPlatform,
    script_fonts: &ScriptFontContext,
) -> Vec<String> {
    build_font_family_candidates(fonts, mapping, cjk_platform, script_fonts)
        .into_iter()
        .map(|candidate| candidate.name)
        .collect()
}

/// One entry of the chain, and why it is in it.
///
/// The name alone cannot say what a substitution row should call the
/// step: `Hiragino Sans` is a CJK fallback when it follows `Yu Gothic`
/// and a theme font when the deck's `<a:fontScheme>` named it. The
/// builder knows which at the moment it pushes, so it records it there
/// rather than leaving a later reader to guess.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontCandidate {
    /// The family name to look up.
    pub name: String,
    /// The step a substitution through this entry is reported as.
    pub step: FontStep,
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod styled_candidate_tests;
