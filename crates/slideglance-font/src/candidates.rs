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

/// One step of the chain: where a candidate comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChainStep {
    /// The typeface the run itself names, with its platform CJK chain.
    Supplied,
    /// The OSS-mapped name of that typeface, with its own CJK chain.
    Mapped,
    /// The metric-compatible fallback of that typeface: the built-in
    /// table's target where this crate holds metrics for it
    /// ([`crate::fallback_metrics::get_metrics_fallback_font`]).
    ///
    /// It maps through [`crate::mapping::DEFAULT_FONT_MAPPING`] and not
    /// through the table the chain is built with, so a caller that empties
    /// or overrides the table still finds the built-in target here, pushed
    /// without the CJK chain the mapped step gives it. This step, not
    /// [`Self::Siblings`], is why an empty table leaves the built-in
    /// targets in the chain. The caller's table is deliberately ignored
    /// here: this step reads its own fixed table beside the caller's
    /// mapping, so a caller that empties or overrides that mapping cannot
    /// also remove the metric-compatible fallback.
    MetricsFallback,
    /// Up to two static-catalogue siblings closest in proportion.
    ///
    /// A rule of its own rather than a second copy of the mapping table:
    /// the pool is the catalogue's faces cut for the same script with the
    /// same letterform, ranked by
    /// [`crate::font_metric::metric_distance`] over PANOSE and OS/2
    /// proportions, and a family the catalogue does not hold has no
    /// siblings. It often names the table's target anyway, because a
    /// target is either a metric clone of its source (`Calibri` →
    /// `Carlito`, `Arial` → `Arimo`) or the one Noto face of the source's
    /// script and style (`Source Han Sans JP` → `Noto Sans JP`,
    /// `Source Han Sans KR` → `Noto Sans KR`, `PingFang SC` →
    /// `Noto Sans SC`, `PingFang TC` → `Noto Sans TC`), and either sits
    /// nearest in proportion. Where the catalogue holds a closer face the
    /// two part: `Times New Roman` gives `Liberation Serif` and `Times`,
    /// `Dotum` gives `Gulim` and `NanumGothic`. A sibling already in the
    /// chain is not pushed again, so an overlap adds nothing to it.
    Siblings,
    /// The platform's Latin defaults, once, after every typeface.
    LatinDefaults,
    /// The theme's `<a:font script="…">` faces, once, after the
    /// defaults, each with its CJK chain and its mapped name.
    ThemeScript,
}

impl ChainStep {
    /// The step's name, as a condition file writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Supplied => "supplied",
            Self::Mapped => "mapped",
            Self::MetricsFallback => "metrics_fallback",
            Self::Siblings => "siblings",
            Self::LatinDefaults => "latin_defaults",
            Self::ThemeScript => "theme_script",
        }
    }

    /// The step with that name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        ChainOrder::DEFAULT
            .steps()
            .iter()
            .copied()
            .find(|step| step.name() == name)
    }

    /// Whether the step runs once per typeface the run names, rather
    /// than once for the whole chain.
    const fn per_typeface(self) -> bool {
        matches!(
            self,
            Self::Supplied | Self::Mapped | Self::MetricsFallback | Self::Siblings
        )
    }
}

/// The order the six steps are walked in: every step exactly once.
///
/// The per-typeface steps run for each typeface in the order they
/// appear here, and the two whole-chain steps run after them in the
/// order they appear here. [`ChainOrder::DEFAULT`] is the order the
/// chain has always had, and a chain built with it is the same list a
/// chain built before the order existed was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainOrder([ChainStep; 6]);

impl ChainOrder {
    /// The order: the run's own families, each with its mapping, its
    /// metric-compatible fallback and its siblings; then the platform's
    /// Latin defaults; then the theme's script entries.
    pub const DEFAULT: Self = Self([
        ChainStep::Supplied,
        ChainStep::Mapped,
        ChainStep::MetricsFallback,
        ChainStep::Siblings,
        ChainStep::LatinDefaults,
        ChainStep::ThemeScript,
    ]);

    /// An order, refused when a step is missing or repeated.
    ///
    /// # Errors
    ///
    /// When the six are not each there once.
    pub fn new(steps: [ChainStep; 6]) -> Result<Self, String> {
        for expected in Self::DEFAULT.0 {
            let count = steps.iter().filter(|s| **s == expected).count();
            if count != 1 {
                return Err(format!(
                    "chain order names `{}` {count} times; each of the six steps goes once",
                    expected.name()
                ));
            }
        }
        Ok(Self(steps))
    }

    /// The steps, in order.
    #[must_use]
    pub const fn steps(&self) -> &[ChainStep; 6] {
        &self.0
    }
}

impl Default for ChainOrder {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// What a chain is built with: the substitution table, the platform
/// whose Latin defaults and CJK fallbacks join it, and the order its
/// steps are walked in. Passed as one value wherever the three travel,
/// so a fourth would join it here and not one more positional argument
/// through every renderer.
#[derive(Debug, Clone, Copy)]
pub struct FontChain<'a> {
    /// The PPTX family to OSS family table.
    pub mapping: &'a FontMapping,
    /// The platform's Latin defaults and CJK fallback tables.
    pub cjk_platform: CjkPlatform,
    /// The order the steps are walked in.
    pub order: &'a ChainOrder,
    /// How far a character the face the chain ends in lacks steps.
    /// Not a step of the chain, but a decision the face's user makes
    /// at the same moment, and it travels here so it is not one more
    /// positional argument through every renderer.
    pub missing_glyph: MissingGlyphAdvance,
    /// When a run drawn in the face is kerned. Travels here for the
    /// same reason.
    pub kern_threshold: KernThreshold,
    /// The measurer the lines were measured with, when it holds fallback
    /// faces a host fetched: the family
    /// [`OpentypeTextMeasurer::handed_family`] names for a run's slots
    /// leads that run's chain, so the page paints in the face the line
    /// was measured in. `None` leaves the chain as the steps build it.
    pub measured_in: Option<&'a OpentypeTextMeasurer>,
    /// The run the chain is written for, when the writer knows its text:
    /// with [`Self::measured_in`], every face that measurer takes one of
    /// the run's characters from because the run's own face lacks it is
    /// named right after the run's own face, so the page draws those
    /// characters in the face the line was measured in. `None` leaves
    /// the chain as the steps and the handed faces build it.
    pub run: Option<MeasuredRun<'a>>,
}

/// The text and the question a run's line was measured with: its style
/// and its two families, as [`OpentypeTextMeasurer::faced_segments`]
/// takes them.
#[derive(Debug, Clone, Copy)]
pub struct MeasuredRun<'a> {
    /// The characters the chain is written for.
    pub text: &'a str,
    /// The run's weight and slant.
    pub style: FontStyle,
    /// The run's Latin family.
    pub font_family: Option<&'a str>,
    /// The run's East Asian family.
    pub font_family_ea: Option<&'a str>,
}

impl<'a> FontChain<'a> {
    /// The chain as it has always been built: the default order, the
    /// face's own missing-glyph advance, the deck's kerning.
    #[must_use]
    pub const fn new(mapping: &'a FontMapping, cjk_platform: CjkPlatform) -> Self {
        Self {
            mapping,
            cjk_platform,
            order: &ChainOrder::DEFAULT,
            missing_glyph: MissingGlyphAdvance::Face,
            kern_threshold: KernThreshold::Deck,
            measured_in: None,
            run: None,
        }
    }

    /// The same chain written for `run`: see [`Self::run`].
    #[must_use]
    pub const fn with_run(self, run: MeasuredRun<'a>) -> Self {
        Self {
            run: Some(run),
            ..self
        }
    }

    /// The same chain led, for each run, by the handed fallback face
    /// `measurer` measures that run in.
    #[must_use]
    pub const fn with_measured_in(self, measurer: &'a OpentypeTextMeasurer) -> Self {
        Self {
            measured_in: Some(measurer),
            ..self
        }
    }

    /// The same chain walked in `order`.
    #[must_use]
    pub const fn with_order(self, order: &'a ChainOrder) -> Self {
        Self { order, ..self }
    }

    /// The same chain stepping a missing character by `missing_glyph`.
    #[must_use]
    pub const fn with_missing_glyph(self, missing_glyph: MissingGlyphAdvance) -> Self {
        Self {
            missing_glyph,
            ..self
        }
    }

    /// The same chain kerning as `kern_threshold` says.
    #[must_use]
    pub const fn with_kern_threshold(self, kern_threshold: KernThreshold) -> Self {
        Self {
            kern_threshold,
            ..self
        }
    }
}

/// Adds `name` to the chain once, under `step`.
fn push(name: &str, step: FontStep, unique: &mut Vec<FontCandidate>, seen: &mut BTreeSet<String>) {
    if seen.insert(name.to_string()) {
        unique.push(FontCandidate {
            name: name.to_string(),
            step,
        });
    }
}

/// [`build_font_family_chain`], with each entry's provenance kept.
///
/// Path mode walks this rather than the bare names so a run drawn in
/// something other than the family the deck asked for produces a row
/// naming the step that answered.
#[must_use]
pub fn build_font_family_candidates(
    fonts: &[Option<&str>],
    mapping: &FontMapping,
    cjk_platform: CjkPlatform,
    script_fonts: &ScriptFontContext,
) -> Vec<FontCandidate> {
    build_font_family_candidates_with(fonts, FontChain::new(mapping, cjk_platform), script_fonts)
}

/// [`build_font_family_candidates`] walked in the order `chain` names.
#[must_use]
#[allow(clippy::too_many_lines)] // One arm per chain step is the point of the walk.
pub fn build_font_family_candidates_with(
    fonts: &[Option<&str>],
    chain: FontChain<'_>,
    script_fonts: &ScriptFontContext,
) -> Vec<FontCandidate> {
    let FontChain {
        mapping,
        cjk_platform,
        order,
        measured_in,
        run,
        ..
    } = chain;
    let mut unique: Vec<FontCandidate> = Vec::new();
    let mut seen: BTreeSet<String> = std::collections::BTreeSet::new();
    let push_with_cjk_fallbacks = |name: &str,
                                   step: FontStep,
                                   unique: &mut Vec<FontCandidate>,
                                   seen: &mut BTreeSet<String>| {
        push(name, step, unique, seen);
        for cjk in get_cjk_fallback_fonts(cjk_platform, name) {
            push(cjk, FontStep::CjkFallback, unique, seen);
        }
    };

    let mut leading = true;
    for entry in fonts {
        let Some(font) = entry else { continue };
        if font.is_empty() {
            continue;
        }
        if seen.contains(*font) {
            continue;
        }
        for step in order.steps().iter().filter(|s| s.per_typeface()) {
            match step {
                // The typeface the run itself names. A later entry
                // replaces it; this one is the deck's own word and is
                // never a substitution.
                ChainStep::Supplied => {
                    push_with_cjk_fallbacks(font, FontStep::Supplied, &mut unique, &mut seen);
                }
                // OOXML name -> OSS-mapped name (e.g. Calibri ->
                // Carlito), with that mapped name's own CJK fallbacks.
                ChainStep::Mapped => {
                    if let Some(mapped) = get_mapped_font(font, mapping)
                        && !seen.contains(&mapped)
                    {
                        push_with_cjk_fallbacks(&mapped, FontStep::Mapped, &mut unique, &mut seen);
                    }
                }
                // The built-in table's metric-compatible target (Carlito
                // for Calibri, Noto Sans KR for Dotum), read from the
                // built-in table whatever table the chain was given, and
                // pushed with no CJK chain of its own.
                ChainStep::MetricsFallback => {
                    if let Some(fallback) = get_metrics_fallback_font(font) {
                        push(fallback, FontStep::Mapped, &mut unique, &mut seen);
                    }
                }
                // Static-catalogue metric siblings, accuracy-first and
                // environment-independent: up to two visually-closest
                // typefaces from the compile-time catalogue, so the
                // browser / resvg / native PDF pipeline has a
                // deterministic chance of landing on a similarly
                // proportioned face when neither the original typeface
                // nor its OSS / metric mapping is installed. Top_n=2
                // keeps the chain short; the seen-set dedups against
                // earlier entries.
                ChainStep::Siblings => {
                    for sibling in static_metric_siblings(font, 2) {
                        push(sibling, FontStep::Mapped, &mut unique, &mut seen);
                    }
                }
                ChainStep::LatinDefaults | ChainStep::ThemeScript => {}
            }
        }
        // The leading slot's face, when the machine has none of the names
        // above, is replaced by the platform's substitute before the next
        // slot is asked: PowerPoint drew a Latin run naming an absent face
        // in Calibri even where the run's East Asian slot named Malgun
        // Gothic ([`get_missing_face_substitutes`] cites the probe). A
        // substitute already in the chain is not pushed again.
        if leading {
            leading = false;
            for substitute in get_missing_face_substitutes(cjk_platform) {
                push(substitute, FontStep::System, &mut unique, &mut seen);
            }
        }
    }

    for step in order.steps().iter().filter(|s| !s.per_typeface()) {
        match step {
            // OS-default Latin sans-serif fallbacks. Inserted before the
            // theme `<a:font script="…">` CJK fonts so a Latin run on a
            // deck whose theme declares e.g. `Hang typeface="맑은 고딕"`
            // falls through to a Latin face (`Helvetica Neue` on macOS,
            // `Segoe UI` on Windows, `Liberation Sans` on Linux) instead
            // of the CJK font's bare-bones Latin glyph subset. See
            // `crate::latin_defaults` for the rationale and per-OS
            // lists. Browsers' per-glyph fallback semantics still let
            // any CJK characters embedded in the run drop through to
            // the script fonts, so this insert improves Latin coverage
            // without losing CJK coverage.
            //
            // Gated on `!unique.is_empty()` so the no-text-input path
            // (`fonts = [None, None]` and similar) still returns an
            // empty chain; `build_font_family_value` relies on this to
            // decide whether to emit the `font-family` attribute at all.
            ChainStep::LatinDefaults => {
                if !unique.is_empty() {
                    for default in get_latin_os_defaults(cjk_platform) {
                        push(default, FontStep::System, &mut unique, &mut seen);
                    }
                }
            }
            // Theme `<a:font script="…">` fallbacks, appended after the
            // per-typeface chains so the run's authored typeface wins
            // when present, but the deck's CJK faces still get a shot
            // before the generic CSS family. Each script font also
            // drags its own platform CJK chain (e.g. "Yu Gothic" ->
            // "Yu Gothic Medium", "Yu Gothic UI" on Windows; "Hiragino
            // Sans" on macOS).
            ChainStep::ThemeScript => {
                for (_code, name) in script_fonts.cjk_fallbacks() {
                    if seen.contains(name) {
                        continue;
                    }
                    push_with_cjk_fallbacks(name, FontStep::ThemeScript, &mut unique, &mut seen);
                    // Script fonts may themselves have an OSS mapping
                    // target.
                    if let Some(mapped) = get_mapped_font(name, mapping)
                        && !seen.contains(&mapped)
                    {
                        push_with_cjk_fallbacks(&mapped, FontStep::Mapped, &mut unique, &mut seen);
                    }
                }
            }
            ChainStep::Supplied
            | ChainStep::Mapped
            | ChainStep::MetricsFallback
            | ChainStep::Siblings => {}
        }
    }

    if let Some(measurer) = measured_in {
        lead_with_handed_faces(&mut unique, measurer, fonts, run);
    }
    unique
}

/// Puts the handed fallback face a run was measured in first in its
/// chain, and the handed script fallbacks after it: see
/// [`FontChain::measured_in`].
fn lead_with_handed_faces(
    unique: &mut Vec<FontCandidate>,
    measurer: &OpentypeTextMeasurer,
    fonts: &[Option<&str>],
    run: Option<MeasuredRun<'_>>,
) {
    // The face the run was measured in leads when it is a fallback the
    // host handed over, whatever the steps put before it: the page
    // registers that file under this family, and an earlier name the
    // machine happens to have would paint in another face. It moves to
    // the front and everything else keeps its place.
    //
    // The handed script fallbacks follow it (or the first entry, where
    // no handed face leads): a character the run's face lacks, Arabic
    // under Carlito, is measured in the one that carries it, and the page
    // registers each for its script's characters alone, so naming them
    // early changes nothing for any other character.
    //
    // Where the writer knows the run's text, the faces the measurer took
    // a character the run's own face lacks from come first among those,
    // in the order the measurer looked for them: a family that is no
    // step of the chain (a face the deck declared, NotoSansCJKJP under
    // Pretendard) is otherwise not named at all, and the page draws those
    // characters in a system face while the line was measured in this
    // one. This holds alike for Hangul, Japanese, simplified and
    // traditional Chinese characters, the measurer's fallback naming no
    // script (CJK equality: Hang, Jpan, Hans and Hant are covered).
    if !unique.is_empty() {
        let lead = measurer.handed_family(fonts);
        let mut scripts = run.map_or_else(Vec::new, |run| {
            measurer.measured_fallback_families(
                run.text,
                run.style,
                run.font_family,
                run.font_family_ea,
            )
        });
        // A family the run names itself keeps its place: the run's bold
        // file lacking a character its regular file carries, or a family
        // shipped as several files, answers with the run's own family,
        // and moving it would put another family ahead of it.
        scripts.retain(|name| {
            Some(name) != lead.as_ref()
                && !fonts
                    .iter()
                    .flatten()
                    .any(|own| own.eq_ignore_ascii_case(name))
        });
        for name in measurer.script_fallback_families() {
            if !scripts.contains(&name) {
                scripts.push(name);
            }
        }
        unique.retain(|c| Some(&c.name) != lead.as_ref() && !scripts.contains(&c.name));
        let at = match lead {
            Some(family) => {
                unique.insert(
                    0,
                    FontCandidate {
                        name: family,
                        step: FontStep::Mapped,
                    },
                );
                1
            }
            None => unique.len().min(1),
        };
        for (i, name) in scripts.into_iter().enumerate() {
            unique.insert(
                at + i,
                FontCandidate {
                    name,
                    step: FontStep::Mapped,
                },
            );
        }
    }
}

/// Build the `font-family="..."` value list for one or more OOXML
/// typefaces in priority order (Latin first, EA second is the typical
/// caller pattern, which is the renderer's text-mode segment writer).
///
/// `mapping` selects the PPTX -> OSS mapping table to consult. Pass
/// [`crate::mapping::default_font_mapping`] for the standard mapping.
/// `cjk_platform` selects which CJK preinstalled-fonts table the helper
/// adds as fallbacks for each candidate.
///
/// `script_fonts`, when non-empty, appends the deck's theme `<a:font
/// script="…">` typefaces (Jpan / Hang / Hans / Hant - every CJK script
/// in `crate::CJK_SCRIPT_CODES`) to the fallback chain after the
/// per-typeface CJK platform fallbacks. This guarantees that browsers
/// rendering the SVG pick the deck's authored CJK face when it's
/// installed locally - even when the run only declares a Latin
/// `<a:latin typeface="…"/>`. `PowerPoint` applies the same fallback
/// implicitly; making it explicit in the SVG `font-family` chain
/// removes the silent divergence the spec exhibits when CJK
/// script fonts are present in the theme but missing from runs.
///
/// Returns `None` when every supplied entry is `None` or empty.
#[must_use]
pub fn build_font_family_value(
    fonts: &[Option<&str>],
    mapping: &FontMapping,
    cjk_platform: CjkPlatform,
    script_fonts: &ScriptFontContext,
) -> Option<String> {
    build_font_family_value_with(fonts, FontChain::new(mapping, cjk_platform), script_fonts)
}

/// [`build_font_family_value`] walked in the order `chain` names.
#[must_use]
pub fn build_font_family_value_with(
    fonts: &[Option<&str>],
    chain: FontChain<'_>,
    script_fonts: &ScriptFontContext,
) -> Option<String> {
    let unique: Vec<String> = build_font_family_candidates_with(fonts, chain, script_fonts)
        .into_iter()
        .map(|candidate| candidate.name)
        .collect();
    if unique.is_empty() {
        return None;
    }

    let generic = generic_family(&unique[0]);
    let mut parts: Vec<String> = unique
        .iter()
        .map(|f| {
            let escaped = escape_font_name(f);
            if f.contains(' ') {
                format!("'{escaped}'")
            } else {
                escaped
            }
        })
        .collect();
    parts.push(generic.to_string());
    Some(parts.join(", "))
}

/// Decide the generic CSS family suffix (`serif` vs `sans-serif`) that
/// should close the `font-family` list. The spec uses a small
/// allowlist of serif names plus a `serif` substring check.
fn generic_family(font_family: &str) -> &'static str {
    let lower = font_family.to_lowercase();
    if lower.contains("mincho")
        || lower.contains("明朝")
        || lower == "times new roman"
        || lower == "georgia"
        || lower == "cambria"
        || (lower.contains("serif") && !lower.contains("sans"))
    {
        "serif"
    } else {
        "sans-serif"
    }
}

/// XML-attribute-escape a font name for inclusion in `font-family="..."`.
/// Escapes `&`, `<`, `>`, `"`.
#[must_use]
pub fn escape_font_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            other => out.push(other),
        }
    }
    out
}

/// Whether a run's parts can draw in different faces, so each part has
/// to find its own.
///
/// A run whose Latin and East Asian families differ always can. A run
/// holding a complex-script part can when it names a complex-script
/// family, `<a:cs>`, other than its Latin one, or when the deck's theme
/// declares an entry for that part's script; a run holding a
/// Symbol-range part can when it names a symbol family. Those slots
/// lead their own kind of segment and are never consulted for a run
/// drawn whole.
pub fn needs_script_split(
    props: &RunProperties,
    parts: &[TextPart],
    script_fonts: &ScriptFontContext,
) -> bool {
    let latin = props.font_family.as_deref();
    if matches!((latin, props.font_family_ea.as_deref()), (Some(l), Some(ea)) if l != ea) {
        return true;
    }
    // A run naming no East Asian family draws its East Asian parts in the
    // theme's entry for their script and every other part in its Latin
    // family, so a run mixing the two splits as one naming both does.
    // Measured in PowerPoint 16.113.4 for Mac: in a `ko-KR` run inheriting
    // Calibri and an empty `+mn-ea`, the digits of `1446년에` and the `,`
    // and `.` among the Hangul were drawn in Calibri and the Hangul in the
    // theme's `Hang` entry, Malgun Gothic (corpus
    // `generated/inherit-korean` slide 1). The rule reads the parts' kind,
    // not their script, so kana, Hangul and Han split alike (CJK
    // equality).
    if latin.is_some()
        && props.font_family_ea.is_none()
        && parts.iter().any(|part| part.script.is_ea())
        && parts.iter().any(|part| !part.script.is_ea())
    {
        return true;
    }
    let cs_differs = props
        .font_family_cs
        .as_deref()
        .is_some_and(|cs| Some(cs) != latin);
    let sym_named = props.font_family_sym.is_some();
    parts.iter().any(|part| {
        let complex_with_a_face = part.script.is_complex()
            && (cs_differs
                || part
                    .script
                    .code()
                    .is_some_and(|code| script_fonts.fallback_font(code).is_some()));
        complex_with_a_face || (sym_named && part.script == Script::Symbol)
    })
}

/// The families a segment of `script` may draw in, in the order the
/// standard puts them.
///
/// An East Asian segment takes the run's East Asian family, then
/// `theme_fallback`, then its Latin family. A complex-script segment,
/// Arabic, Hebrew, Thai or an Indic script, takes the run's
/// complex-script family, `<a:cs>`, then `theme_fallback`, then its
/// Latin family: `<a:cs>` is the standard's slot for those characters
/// and not a fallback for Latin, so it leads its own kind of segment
/// and never trails another's. A segment of the Symbol and Wingdings
/// Private Use range takes the run's symbol family first, since those
/// codepoints mean nothing in any other face. A Latin one takes the
/// Latin family and then the East Asian.
///
/// `theme_fallback` is passed in rather than read here because the
/// caller holds the run, and both modes hand over the same thing: the
/// entry for the script the whole run is written in, which
/// [`crate::ScriptFontContext::fallback_for_run`] answers. A Han
/// segment cannot say which of the three Han-writing languages it
/// belongs to, and the run still can, in its kana, its Hangul or its
/// `@altLang`, so a segment is never asked a question only the run can
/// answer.
#[must_use]
pub fn script_font_slots<'a>(
    script: Script,
    text: &str,
    props: &'a RunProperties,
    theme_fallback: Option<&'a str>,
) -> Vec<Option<&'a str>> {
    if script.is_ea() {
        return vec![
            props.font_family_ea.as_deref(),
            theme_fallback,
            props.font_family.as_deref(),
        ];
    }
    if script.is_complex() {
        return vec![
            props.font_family_cs.as_deref(),
            theme_fallback,
            props.font_family.as_deref(),
        ];
    }
    // The classifier makes a segment of the Symbol range on its own;
    // the character test remains for a caller that splits differently.
    if props.font_family_sym.is_some()
        && (script == Script::Symbol
            || text
                .chars()
                .all(|c| crate::text_measure::is_sym_pua_codepoint(c as u32)))
    {
        return vec![
            props.font_family_sym.as_deref(),
            props.font_family.as_deref(),
        ];
    }
    vec![
        props.font_family.as_deref(),
        props.font_family_ea.as_deref(),
    ]
}

/// The face a segment draws with, and whether a real italic face took
/// the place of the skew.
///
/// Both the renderer's path mode and the measurer that sizes its lines
/// come here with the same resolver and the same `candidates`, which is
/// what makes a line laid out in the face it is drawn in.
///
/// `candidates` is the list text mode builds its `font-family`
/// attribute from, so a run reaches the same faces in the same order
/// whichever mode draws it. The deck's own `<a:fontScheme>` entry is
/// among them and is asked through [`FontResolver::resolve_theme`], so
/// the replacement is recorded against the family the run named.
///
/// Last comes [`FontResolver::last_resort_for_text`], which takes the
/// segment's text and so can hand a Hangul segment the bundled face
/// that draws Hangul. The answer is never `None` on a resolver that has
/// one: a segment reaching the end draws in a face the deck did not
/// name, and never draws nothing.
pub fn resolve_run_face(
    resolver: &dyn FontResolver,
    props: &RunProperties,
    font_family: Option<&str>,
    font_family_ea: Option<&str>,
    theme_fallback: Option<&str>,
    candidates: &[FontCandidate],
    text: &str,
) -> (Option<Arc<FontFace>>, bool) {
    let style = crate::text_measurer::FontStyle {
        bold: props.bold.unwrap_or(false),
        italic: props.italic.unwrap_or(false),
    };
    // A face that draws the style itself, the run's Latin family first
    // and its East Asian family second, answers before any candidate:
    // the run asked for that face, and a bold face supplied under the
    // family's name is the deck's own word.
    if style.bold || style.italic {
        for family in [font_family, font_family_ea].into_iter().flatten() {
            if let Some(face) = crate::variants::resolve_styled(resolver, family, style) {
                let italic_drawn = face.draws_italic();
                return (Some(face), italic_drawn);
            }
        }
    }
    // The name the deck asked for, which is what a substitution is
    // recorded against. An empty string stands for a run that names no
    // family at all, so the row still says a face was replaced.
    let requested = font_family.or(font_family_ea).unwrap_or_default();
    let mut face = None;
    let mut hit_name: Option<&str> = None;
    for candidate in candidates {
        // The deck's own theme entry is recorded as the replacement it
        // is; every other candidate carries the step the chain builder
        // put it there for, so a hit on any of them is reported too.
        let hit = if Some(candidate.name.as_str()) == theme_fallback {
            resolver.resolve_theme(requested, &candidate.name)
        } else {
            resolver.resolve_candidate(requested, &candidate.name, candidate.step)
        };
        if hit.is_some() {
            face = hit;
            hit_name = Some(candidate.name.as_str());
            break;
        }
    }
    // A bold or italic run drawn in a candidate face draws in that
    // family's own styled face where one is installed, as it does in the
    // family it names: PowerPoint draws a bold run whose Hangul, kana or
    // Han falls to the theme's script font in MalgunGothicBold,
    // YuGothic-Bold, MicrosoftYaHei-Bold or MicrosoftJhengHeiBold, and a
    // bold Latin run reaching Calibri or Century Gothic through the theme
    // in Calibri-Bold or CenturyGothic-Bold (usecases `product-plan-ko`,
    // `-ja`, `-zh-hans`, `-zh-hant` slide 3, `investor-pitch` slide 7).
    // The styled face is asked under the candidate's name and under the
    // family the hit face reports, so a localized name (`맑은 고딕`) finds
    // the bold face registered under the English one. Every script is
    // asked alike (CJK equality: Hang, Jpan, Hans, Hant).
    if let (Some(found), true) = (face.as_ref(), style.bold || style.italic) {
        let already = (!style.bold || found.effective_weight() >= 600)
            && (!style.italic || found.draws_italic());
        if !already {
            let family = found.family_name();
            let styled = hit_name
                .into_iter()
                .chain(family.as_deref())
                .find_map(|name| crate::variants::resolve_styled(resolver, name, style))
                // The styled face takes over only where it draws every
                // character the face it replaces draws.
                .filter(|styled| {
                    text.chars()
                        .filter(|&c| found.glyph_index(c).is_some())
                        .all(|c| styled.glyph_index(c).is_some())
                });
            if let Some(styled) = styled {
                face = Some(styled);
            }
        }
    }
    let face = face
        .or_else(|| resolver.last_resort_for_text(requested, text))
        // A variable face pinned to the style's axes is the styled face;
        // a static one comes back as it is and its weight tells the
        // renderer to embolden or skew.
        .map(|face| crate::variants::pin_axes(face, style));
    let italic_drawn = face.as_ref().is_some_and(|f| f.draws_italic());
    (face, italic_drawn)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_mapping() -> FontMapping {
        FontMapping::new()
    }

    /// The default order reproduces the chain as it was before the
    /// order existed, on a run that reaches all six steps: `Calibri`
    /// (mapped to Carlito, metrics fallback Carlito, sibling Karla),
    /// `Yu Gothic` (a platform CJK chain), the macOS Latin defaults
    /// and a theme `Hang` entry with its own chain. The expected list
    /// is the chain built by the function before this order was
    /// added, on the same input.
    #[test]
    fn the_default_order_is_the_chain_as_it_was() {
        let mut major = std::collections::BTreeMap::new();
        major.insert(String::from("Hang"), String::from("맑은 고딕"));
        let script_fonts = ScriptFontContext::new(major, std::collections::BTreeMap::new());
        let mapping = crate::mapping::default_font_mapping();
        let fonts = [Some("Calibri"), Some("Yu Gothic")];
        let expected = [
            "Calibri",
            "Carlito",
            "Karla",
            "Yu Gothic",
            "Yu Gothic UI",
            "Yu Gothic Medium",
            "Meiryo",
            "MS Gothic",
            "Hiragino Sans",
            "Hiragino Kaku Gothic ProN",
            "Hiragino Kaku Gothic Pro",
            "Noto Sans CJK JP",
            "Source Han Sans JP",
            "IPAGothic",
            "Noto Sans JP",
            "IPAexGothic",
            "Helvetica Neue",
            "Helvetica",
            "Arial",
            "맑은 고딕",
            "Malgun Gothic",
            "MalgunGothic",
            "Dotum",
            "Gulim",
            "Apple SD Gothic Neo",
            "AppleSDGothicNeo",
            "AppleGothic",
            "Noto Sans CJK KR",
            "Source Han Sans KR",
            "NanumGothic",
            "Noto Sans KR",
            "Pretendard",
            "Pretendard Variable",
            "NanumBarunGothic",
        ];
        let plain = build_font_family_chain(&fonts, &mapping, CjkPlatform::MacOs, &script_fonts);
        assert_eq!(
            plain, expected,
            "the four-argument form is the chain as it was"
        );
        let explicit = build_font_family_candidates_with(
            &fonts,
            FontChain::new(&mapping, CjkPlatform::MacOs).with_order(&ChainOrder::DEFAULT),
            &script_fonts,
        );
        let explicit: Vec<String> = explicit.into_iter().map(|c| c.name).collect();
        assert_eq!(explicit, expected, "the default order is the same list");
    }

    /// An order with the Latin defaults ahead of the theme's entries
    /// swapped puts the theme's faces before them, and nothing else
    /// moves.
    #[test]
    fn a_swapped_order_moves_the_whole_chain_steps() {
        let mut major = std::collections::BTreeMap::new();
        major.insert(String::from("Hang"), String::from("맑은 고딕"));
        let script_fonts = ScriptFontContext::new(major, std::collections::BTreeMap::new());
        let mapping = crate::mapping::default_font_mapping();
        let order = ChainOrder::new([
            ChainStep::Supplied,
            ChainStep::Mapped,
            ChainStep::MetricsFallback,
            ChainStep::Siblings,
            ChainStep::ThemeScript,
            ChainStep::LatinDefaults,
        ])
        .expect("each step once");
        let chain = build_font_family_candidates_with(
            &[Some("Calibri")],
            FontChain::new(&mapping, CjkPlatform::MacOs).with_order(&order),
            &script_fonts,
        );
        let names: Vec<&str> = chain.iter().map(|c| c.name.as_str()).collect();
        let theme_at = names.iter().position(|n| *n == "맑은 고딕").expect("theme");
        let defaults_at = names
            .iter()
            .position(|n| *n == "Helvetica Neue")
            .expect("defaults");
        assert!(theme_at < defaults_at, "{names:?}");
        assert_eq!(names[..3], ["Calibri", "Carlito", "Karla"]);
    }

    #[test]
    fn an_order_with_a_step_twice_or_missing_is_refused() {
        assert!(
            ChainOrder::new([
                ChainStep::Supplied,
                ChainStep::Supplied,
                ChainStep::MetricsFallback,
                ChainStep::Siblings,
                ChainStep::LatinDefaults,
                ChainStep::ThemeScript,
            ])
            .is_err()
        );
        assert_eq!(
            ChainStep::from_name("latin_defaults"),
            Some(ChainStep::LatinDefaults)
        );
        assert_eq!(ChainStep::from_name("kerning"), None);
    }

    #[test]
    fn null_only_returns_none() {
        let m = empty_mapping();
        assert_eq!(
            build_font_family_value(
                &[None, None],
                &m,
                CjkPlatform::Other,
                &ScriptFontContext::empty()
            ),
            None
        );
    }

    #[test]
    fn single_latin_font_appends_generic() {
        let m = empty_mapping();
        let s = build_font_family_value(
            &[Some("Calibri")],
            &m,
            CjkPlatform::Other,
            &ScriptFontContext::empty(),
        )
        .unwrap();
        // No CJK fallbacks for Calibri on the synthetic Other platform; the
        // empty mapping leaves it without an OSS replacement either; the
        // metric fallback table maps Calibri -> Carlito.
        assert!(s.contains("Calibri"));
        assert!(s.ends_with(", sans-serif"));
        assert!(s.contains("Carlito"));
    }

    #[test]
    fn font_with_space_is_quoted() {
        let m = empty_mapping();
        let s = build_font_family_value(
            &[Some("Times New Roman")],
            &m,
            CjkPlatform::Other,
            &ScriptFontContext::empty(),
        )
        .unwrap();
        assert!(s.contains("'Times New Roman'"));
        assert!(s.ends_with(", serif"));
    }

    #[test]
    fn duplicates_are_collapsed() {
        let m = empty_mapping();
        let s = build_font_family_value(
            &[Some("Arial"), Some("Arial")],
            &m,
            CjkPlatform::Other,
            &ScriptFontContext::empty(),
        )
        .unwrap();
        assert_eq!(s.matches("Arial").count(), 1);
    }

    #[test]
    fn empty_string_entries_are_skipped() {
        let m = empty_mapping();
        let s = build_font_family_value(
            &[Some("")],
            &m,
            CjkPlatform::Other,
            &ScriptFontContext::empty(),
        );
        assert_eq!(s, None);
    }

    #[test]
    fn mincho_classifies_as_serif() {
        let m = empty_mapping();
        let s = build_font_family_value(
            &[Some("MS Mincho")],
            &m,
            CjkPlatform::Other,
            &ScriptFontContext::empty(),
        )
        .unwrap();
        assert!(s.ends_with(", serif"));
    }

    #[test]
    fn ko_cjk_fallbacks_added_on_macos() {
        let m = empty_mapping();
        // "Noto Sans KR" is the canonical mapped Korean sans face.
        let s = build_font_family_value(
            &[Some("Noto Sans KR")],
            &m,
            CjkPlatform::MacOs,
            &ScriptFontContext::empty(),
        )
        .unwrap();
        // The macOS preinstalled Korean fallback chain should be present.
        // Existence of the entry is enough - exact ordering is verified in
        // slideglance-font's own tests.
        assert!(s.contains("Noto Sans KR"));
    }

    #[test]
    fn font_name_with_xml_unsafe_chars_is_escaped() {
        let escaped = escape_font_name("Big & Bold \"Family\"");
        assert_eq!(escaped, "Big &amp; Bold &quot;Family&quot;");
    }

    fn run_with(latin: &str, ea: &str, cs: Option<&str>, sym: Option<&str>) -> RunProperties {
        RunProperties {
            font_family: Some(latin.to_owned()),
            font_family_ea: Some(ea.to_owned()),
            font_family_cs: cs.map(str::to_owned),
            font_family_sym: sym.map(str::to_owned),
            ..RunProperties::default()
        }
    }

    /// A complex-script segment leads with the run's `<a:cs>` family, the
    /// slot the standard keeps for those characters, then the theme's
    /// entry for the script, then the Latin family.
    #[test]
    fn a_complex_script_segment_takes_the_cs_slot_first() {
        let props = run_with("Calibri", "Malgun Gothic", Some("Nowhere Arab"), None);
        for script in [
            Script::Arabic,
            Script::Hebrew,
            Script::Thai,
            Script::Devanagari,
        ] {
            let slots = script_font_slots(script, "x", &props, Some("Theme Cs"));
            assert_eq!(
                slots,
                vec![Some("Nowhere Arab"), Some("Theme Cs"), Some("Calibri")],
                "{script:?}"
            );
        }
    }

    /// A run naming a Latin family and no East Asian one splits where it
    /// mixes East Asian and other parts, so its digits and punctuation
    /// draw in the Latin family: kana, Hangul, Simplified and Traditional
    /// Han beside digits each split (CJK equality). A run of one kind, or
    /// one naming no Latin family, is drawn whole.
    #[test]
    fn a_run_without_an_east_asian_family_splits_its_mixed_parts() {
        let none = ScriptFontContext::empty();
        let latin_only = RunProperties {
            font_family: Some("Calibri".to_owned()),
            ..RunProperties::default()
        };
        for text in ["かな1446", "한글1446", "简化1446", "正體1446"] {
            let parts = crate::text_measure::split_by_script(text);
            assert!(needs_script_split(&latin_only, &parts, &none), "{text}");
            assert!(
                !needs_script_split(&RunProperties::default(), &parts, &none),
                "{text} with no family"
            );
        }
        for text in ["한글", "1446."] {
            let parts = crate::text_measure::split_by_script(text);
            assert!(!needs_script_split(&latin_only, &parts, &none), "{text}");
        }
    }

    /// On macOS the leading slot's face is followed by Calibri before the
    /// next slot, so a Latin run naming an absent face draws in Calibri
    /// rather than in its East Asian face; a platform with no measured
    /// substitute goes straight on to the next slot.
    #[test]
    fn an_absent_leading_face_is_followed_by_the_platform_substitute() {
        let none = ScriptFontContext::empty();
        let mapping = empty_mapping();
        let fonts = [Some("Slideglance Absent"), Some("Malgun Gothic")];
        let names = |platform| build_font_family_chain(&fonts, &mapping, platform, &none);
        let mac = names(CjkPlatform::MacOs);
        let at = |chain: &[String], name: &str| chain.iter().position(|n| n == name);
        assert_eq!(at(&mac, "Slideglance Absent"), Some(0));
        assert_eq!(at(&mac, "Calibri"), Some(1));
        assert!(at(&mac, "Malgun Gothic") > Some(1));
        let windows = names(CjkPlatform::Windows);
        assert_eq!(at(&windows, "Malgun Gothic"), Some(1));
    }

    /// A Symbol-range segment leads with the run's `<a:sym>` family.
    #[test]
    fn a_symbol_segment_takes_the_sym_slot_first() {
        let props = run_with("Calibri", "Malgun Gothic", None, Some("Wingdings"));
        assert_eq!(
            script_font_slots(Script::Symbol, "\u{F0FC}", &props, None),
            vec![Some("Wingdings"), Some("Calibri")]
        );
    }

    /// A run is split for its parts exactly when a part can draw in a
    /// family other than the run's Latin one: differing East Asian and
    /// Latin families, a complex-script part beside a `<a:cs>` other than
    /// the Latin family or beside a theme entry for its script, or a
    /// Symbol part beside a `<a:sym>`.
    #[test]
    fn a_run_splits_when_a_part_has_a_family_of_its_own() {
        let none = ScriptFontContext::empty();
        let mut minor = std::collections::BTreeMap::new();
        minor.insert("Arab".to_owned(), "Theme Arab".to_owned());
        let arab = ScriptFontContext::new(std::collections::BTreeMap::new(), minor);
        let arabic = crate::text_measure::split_by_script("Latin \u{0639}\u{0631}\u{0628}\u{064A}");
        let same_cs = run_with("Arial", "Arial", Some("Arial"), None);
        assert!(
            !needs_script_split(&same_cs, &arabic, &none),
            "cs is the Latin family and the theme names nothing"
        );
        assert!(
            needs_script_split(&same_cs, &arabic, &arab),
            "the theme names an Arabic face"
        );
        let own_cs = run_with("Arial", "Arial", Some("Nowhere Arab"), None);
        assert!(
            needs_script_split(&own_cs, &arabic, &none),
            "cs is its own family"
        );
        let no_cs = run_with("Arial", "Arial", None, None);
        assert!(
            !needs_script_split(&no_cs, &arabic, &none),
            "no cs and no theme entry"
        );
        let symbols = crate::text_measure::split_by_script("a\u{F0FC}");
        assert!(needs_script_split(
            &run_with("Arial", "Arial", None, Some("Wingdings")),
            &symbols,
            &none
        ));
        assert!(!needs_script_split(
            &run_with("Arial", "Arial", None, None),
            &symbols,
            &none
        ));
        let latin = crate::text_measure::split_by_script("Latin only");
        assert!(
            !needs_script_split(&own_cs, &latin, &arab),
            "no complex part to split for"
        );
    }

    const DEJAVU: &[u8] = include_bytes!("../../../testing/fixtures/fonts/DejaVuSans.ttf");

    /// A measurer holding one file handed over as `family` under each of
    /// `names`, and one file of its own under `own`.
    fn handed_measurer(family: &str, names: &[&str], own: &str) -> OpentypeTextMeasurer {
        let handed = Arc::new(DEJAVU.to_vec());
        let mine = Arc::new(DEJAVU.to_vec());
        let mut fonts = std::collections::BTreeMap::new();
        for name in names {
            let face = FontFace::from_shared(Arc::clone(&handed), 0).expect("DejaVu parses");
            fonts.insert((*name).to_string(), face);
        }
        let face = FontFace::from_shared(Arc::clone(&mine), 0).expect("DejaVu parses");
        fonts.insert(own.to_string(), face);
        OpentypeTextMeasurer::from_fonts(fonts, Vec::new(), FontMapping::new(), CjkPlatform::MacOs)
            .with_handed_faces([crate::HandedFace {
                bytes: handed,
                family: family.to_string(),
                script_fallback: false,
            }])
    }

    fn names(candidates: &[FontCandidate]) -> Vec<String> {
        candidates.iter().map(|c| c.name.clone()).collect()
    }

    /// CJK equality: for each of the four scripts, a run naming the
    /// Windows family whose measurement landed in the handed Noto file
    /// is given that file's family first, ahead of the macOS face the
    /// platform chain names (Hiragino, Apple SD Gothic Neo, PingFang),
    /// which a page on macOS would otherwise paint in.
    #[test]
    fn a_run_measured_in_a_handed_face_names_it_first_in_every_cjk_script() {
        let mapping = crate::mapping::default_font_mapping();
        for (named, family) in [
            ("Yu Gothic", "Noto Sans JP"),
            ("맑은 고딕", "Noto Sans KR"),
            ("Microsoft YaHei", "Noto Sans SC"),
            ("Microsoft JhengHei", "Noto Sans TC"),
        ] {
            let measurer = handed_measurer(family, &[named, family], "Own Face");
            let fonts = [Some(named), Some("Calibri")];
            let plain = build_font_family_candidates_with(
                &fonts,
                FontChain::new(&mapping, CjkPlatform::MacOs),
                &ScriptFontContext::empty(),
            );
            let led = build_font_family_candidates_with(
                &fonts,
                FontChain::new(&mapping, CjkPlatform::MacOs).with_measured_in(&measurer),
                &ScriptFontContext::empty(),
            );
            assert_eq!(
                plain[0].name, named,
                "{named}: the chain as the steps build it"
            );
            assert_eq!(names(&led)[0], family, "{named}: {:?}", names(&led));
            // The rest keeps its order, with the leading name not repeated.
            let rest: Vec<String> = names(&plain).into_iter().filter(|n| n != family).collect();
            assert_eq!(names(&led)[1..], rest[..], "{named}");
        }
    }

    /// A run whose first slot resolves to a face the host supplied
    /// itself keeps its chain: that face measured it, and the page has
    /// it under the run's own name. A later slot resolving to the handed
    /// file does not reach past it, and a run naming nothing the
    /// measurer holds is not led either.
    #[test]
    fn a_run_measured_in_its_own_face_keeps_its_chain() {
        let mapping = crate::mapping::default_font_mapping();
        let measurer = handed_measurer("Noto Sans KR", &["맑은 고딕"], "Own Face");
        for fonts in [
            [Some("Own Face"), Some("맑은 고딕")],
            [Some("Nothing Here"), None],
        ] {
            let led = build_font_family_candidates_with(
                &fonts,
                FontChain::new(&mapping, CjkPlatform::MacOs).with_measured_in(&measurer),
                &ScriptFontContext::empty(),
            );
            let plain = build_font_family_candidates_with(
                &fonts,
                FontChain::new(&mapping, CjkPlatform::MacOs),
                &ScriptFontContext::empty(),
            );
            assert_eq!(names(&led), names(&plain), "{fonts:?}");
        }
    }
}

#[cfg(test)]
mod styled_candidate_tests {
    use std::sync::Arc;

    use crate::text_model::RunProperties;

    use super::{FontCandidate, resolve_run_face};
    use crate::font_report::FontStep;
    use crate::{BufferFontResolver, FontResolver};

    fn faces() -> BufferFontResolver {
        let files: Vec<Arc<Vec<u8>>> = [
            "MalgunGothic-Regular",
            "MalgunGothic-Bold",
            "YuGothic-Regular",
            "YuGothic-Bold",
            "MicrosoftYaHei-Regular",
            "MicrosoftYaHei-Bold",
            "MicrosoftJhengHei-Regular",
            "MicrosoftJhengHei-Bold",
            "Calibri-Regular",
            "Calibri-Bold",
        ]
        .iter()
        .map(|stem| {
            Arc::new(
                std::fs::read(format!(
                    "{}/../../testing/fixtures/fonts/SlideglanceTest-Shape-{stem}.ttf",
                    env!("CARGO_MANIFEST_DIR")
                ))
                .expect("font fixture"),
            )
        })
        .collect();
        let (resolver, refused) = BufferFontResolver::from_files(files.iter());
        assert!(refused.is_empty());
        resolver
    }

    /// A bold run that names no family of its own and reaches a family
    /// through the theme's candidate draws in that family's bold face,
    /// for every CJK script's family and for Latin alike (CJK equality:
    /// Hang, Jpan, Hans, Hant). PowerPoint draws such runs in
    /// MalgunGothicBold, YuGothic-Bold, MicrosoftYaHei-Bold,
    /// MicrosoftJhengHeiBold and Calibri-Bold (usecases `product-plan-*`
    /// slide 3 and slide 6).
    #[test]
    fn a_bold_run_reaching_a_candidate_draws_in_its_bold_face() {
        let resolver = faces();
        let bold = RunProperties {
            bold: Some(true),
            ..RunProperties::default()
        };
        let plain = RunProperties::default();
        for family in [
            "Malgun Gothic",
            "맑은 고딕",
            "Yu Gothic",
            "游ゴシック",
            "Microsoft YaHei",
            "微软雅黑",
            "Microsoft JhengHei",
            "微軟正黑體",
            "Calibri",
        ] {
            let candidates = [FontCandidate {
                name: family.to_owned(),
                step: FontStep::ThemeScript,
            }];
            let (face, _) = resolve_run_face(
                &resolver as &dyn FontResolver,
                &bold,
                None,
                None,
                Some(family),
                &candidates,
                "Ab",
            );
            assert_eq!(face.map(|f| f.weight()), Some(700), "{family}");
            let (face, _) = resolve_run_face(
                &resolver as &dyn FontResolver,
                &plain,
                None,
                None,
                Some(family),
                &candidates,
                "Ab",
            );
            assert_eq!(face.map(|f| f.weight()), Some(400), "{family}");
        }
    }
}
