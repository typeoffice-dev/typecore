//! The CSS-style font-family value a candidate list is written as.

use super::*;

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
