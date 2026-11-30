//! Building the ordered candidate list for a font family value.

use super::*;

/// Adds `name` to the chain once, under `step`.
pub(super) fn push(
    name: &str,
    step: FontStep,
    unique: &mut Vec<FontCandidate>,
    seen: &mut BTreeSet<String>,
) {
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
                run.lang,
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
