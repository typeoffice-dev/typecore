//! Theme script-font context for CJK fallback during text rendering.
//!
//! Holds the script-keyed entries of the theme's major and minor font
//! schemes (`<a:majorFont>` / `<a:minorFont>`) in a form the renderer
//! can consult per shaped run. The renderer asks "for this CJK
//! codepoint, which theme font should I prefer?" and gets back the
//! name(s) declared in the slide master's theme.
//!
//! ## CJK Script Equality
//!
//! Per the project rule "CJK Script Equality" (`CLAUDE.md`), this
//! context stores **every** script the theme XML declares: Jpan, Hang,
//! Hans, Hant, plus any other ISO 15924 code (Arab, Thai, ...), and
//! exposes symmetric `jpan_fallback` / `hang_fallback` / `hans_fallback`
//! / `hant_fallback` helpers along with a generic
//! [`ScriptFontContext::fallback_font`] for arbitrary script codes. No
//! script's theme fallback is silently dropped.
//!
//! No global mutable state: callers thread a `ScriptFontContext`
//! through render calls, which suits Rust's threading guarantees and
//! the renderer's per-conversion options.

use std::collections::BTreeMap;

use crate::text_measure::{Script, split_run_by_script};

/// Canonical ISO 15924 codes for the four CJK scripts the project's CJK
/// Script Equality rule requires equal treatment for.
///
/// Iteration order: Japanese, Korean, Simplified Chinese, Traditional
/// Chinese. Used by [`ScriptFontContext::cjk_fallbacks`] for deterministic
/// snapshot output.
pub const CJK_SCRIPT_CODES: [&str; 4] = ["Hang", "Hans", "Hant", "Jpan"];

/// Per-render theme script-font context.
///
/// Constructed from a parsed `<a:fontScheme>`. Holds the major / minor
/// script-keyed font names; [`ScriptFontContext::fallback_font`] prefers
/// the major font and falls back to the minor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScriptFontContext {
    major: BTreeMap<String, String>,
    minor: BTreeMap<String, String>,
}

impl ScriptFontContext {
    /// Builds a context from explicit major / minor script-font tables.
    ///
    /// Keys are ISO 15924 script codes (`"Jpan"`, `"Hang"`, `"Hans"`,
    /// `"Hant"`, `"Arab"`, …). Values are the typeface strings from the
    /// theme XML.
    #[must_use]
    pub fn new(major: BTreeMap<String, String>, minor: BTreeMap<String, String>) -> Self {
        Self { major, minor }
    }

    /// An empty context - all lookups return `None`.
    #[must_use]
    pub fn empty() -> Self {
        Self::default()
    }

    /// Returns the major-font typeface for ISO 15924 script `code`.
    #[must_use]
    pub fn major_font(&self, code: &str) -> Option<&str> {
        self.major.get(code).map(String::as_str)
    }

    /// Returns the minor-font typeface for ISO 15924 script `code`.
    #[must_use]
    pub fn minor_font(&self, code: &str) -> Option<&str> {
        self.minor.get(code).map(String::as_str)
    }

    /// Returns the renderer's fallback typeface for ISO 15924 script
    /// `code`: the major font if present, otherwise the minor font.
    ///
    /// The major font takes precedence over the minor font, for every
    /// script equally.
    #[must_use]
    pub fn fallback_font(&self, code: &str) -> Option<&str> {
        self.major_font(code).or_else(|| self.minor_font(code))
    }

    /// Japanese (Jpan) fallback.
    #[must_use]
    pub fn jpan_fallback(&self) -> Option<&str> {
        self.fallback_font("Jpan")
    }

    /// Korean (Hang) fallback, per CJK Script Equality.
    #[must_use]
    pub fn hang_fallback(&self) -> Option<&str> {
        self.fallback_font("Hang")
    }

    /// Simplified Chinese (Hans) fallback, per CJK Script Equality.
    #[must_use]
    pub fn hans_fallback(&self) -> Option<&str> {
        self.fallback_font("Hans")
    }

    /// Traditional Chinese (Hant) fallback, per CJK Script Equality.
    #[must_use]
    pub fn hant_fallback(&self) -> Option<&str> {
        self.fallback_font("Hant")
    }

    /// Iterator over `(script_code, fallback_font)` for every CJK script
    /// in [`CJK_SCRIPT_CODES`] order whose entry is present.
    ///
    /// Skips scripts with no major / minor font.
    pub fn cjk_fallbacks(&self) -> impl Iterator<Item = (&'static str, &str)> + '_ {
        CJK_SCRIPT_CODES
            .iter()
            .filter_map(|code| self.fallback_font(code).map(|f| (*code, f)))
    }

    /// Returns `true` if the context has no major or minor entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.major.is_empty() && self.minor.is_empty()
    }

    /// Major-font script entries. Use [`ScriptFontContext::major_font`]
    /// for single-key lookup; this borrow exists for callers that need
    /// to iterate or merge.
    #[must_use]
    pub fn major_table(&self) -> &BTreeMap<String, String> {
        &self.major
    }

    /// Minor-font script entries.
    #[must_use]
    pub fn minor_table(&self) -> &BTreeMap<String, String> {
        &self.minor
    }

    /// The ISO 15924 code for a [`Script`], or `None` for text the theme
    /// has no script entry for: [`Script::code`].
    #[must_use]
    pub fn script_code(script: Script) -> Option<&'static str> {
        script.code()
    }

    /// The theme's own font for the script `text` is written in: the
    /// step that answers before anything the machine has, because the
    /// name comes out of the deck.
    ///
    /// Which script that is, given text that is rarely one script
    /// throughout: a Hangul syllable anywhere in `text` makes it Korean
    /// and a kana anywhere makes it Japanese, because neither appears in
    /// the other three, and Han that is neither is Chinese. So
    /// `日本語の本文` resolves through `Jpan` although it opens on three
    /// Han characters, and `한국어 漢字` through `Hang`. Failing all
    /// three, the first East Asian part decides, which is what separates
    /// Simplified from Traditional. Text with no East Asian character
    /// answers `None`: the run's own Latin font is what draws it.
    ///
    /// All four CJK scripts go through this one function, which is what
    /// the project's CJK-equality rule asks for: a Korean, Japanese,
    /// Simplified or Traditional Chinese run reaches the entry its own
    /// deck names for it, and no script is served by another's.
    #[must_use]
    pub fn fallback_for_text(&self, text: &str) -> Option<&str> {
        self.fallback_for_run(text, None, None)
    }

    /// The same, for a run that declares a language.
    ///
    /// Han characters alone do not say whether a line is Simplified or
    /// Traditional Chinese, or Japanese for that matter, and no
    /// Unicode range separates them. What does say is the run's own
    /// `<a:rPr @lang>` or `@altLang`, whichever of the two names a CJK
    /// language. So a run of `繁體中文` marked `zh-TW` reaches
    /// the theme's `Hant` entry, and the same characters with nothing
    /// declared reach `Hans`, which is where the character classifier
    /// puts shared Han.
    ///
    /// Evidence the text carries still wins over the declaration: a
    /// Hangul syllable or a kana identifies the script by itself, and a
    /// run mislabelled `lang="en-US"`, which is most of them, would
    /// otherwise lose its own script.
    #[must_use]
    pub fn fallback_for_run(
        &self,
        text: &str,
        lang: Option<&str>,
        alt_lang: Option<&str>,
    ) -> Option<&str> {
        let parts = split_run_by_script(text, lang);
        // Hangul first, then kana: a run holding both is Korean whatever
        // their order in the text. Each script answers through its own
        // code, the one place the four CJK codes are named.
        for script in [Script::Korean, Script::Japanese] {
            if parts.iter().any(|p| p.script == script) {
                return script.code().and_then(|code| self.fallback_font(code));
            }
        }
        // A complex script names itself by its characters as Hangul and
        // kana do: Arabic is Arabic whatever the run's language says.
        if let Some(part) = parts.iter().find(|p| p.script.is_complex()) {
            return part.script.code().and_then(|code| self.fallback_font(code));
        }
        // A run with no East Asian and no complex-script character, such
        // as the digits of an Arabic table or a Latin word inside a Thai
        // paragraph, is reached by the language it declares: the theme's
        // `Arab` entry for `ar-SA`, `Hebr` for `he-IL`, `Thai` for
        // `th-TH`, `Deva` for `hi-IN` and the other Indic codes. The four
        // CJK codes are not taken from the tag here, since a Latin run in
        // a Korean deck draws in its own Latin face and PowerPoint's
        // East Asian slot never reaches it; Greek and Cyrillic stay
        // silent by design, `<a:latin>` carries them and no theme
        // declares them. The classifier is untouched, so text-mode
        // segments do not move; what moves is the theme step of the
        // chain for these runs.
        let Some(first_ea) = parts.iter().find(|p| p.script.is_ea()).map(|p| p.script) else {
            return [lang, alt_lang]
                .into_iter()
                .flatten()
                .find_map(Self::script_code_of_language)
                .filter(|code| !Self::is_cjk_code(code))
                .and_then(|code| self.fallback_font(code));
        };
        // PowerPoint puts the East Asian language in whichever of the two
        // attributes is not the Latin one: a Japanese run is
        // `lang="ja-JP" altLang="en-US"`, a Latin run in the same deck
        // `lang="en-US" altLang="ja-JP"`. So the attribute naming a CJK
        // language decides, whichever of the two it is.
        if let Some(code) = [lang, alt_lang]
            .into_iter()
            .flatten()
            .find_map(Self::script_code_of_language)
        {
            return self.fallback_font(code);
        }
        Self::script_code(first_ea).and_then(|code| self.fallback_font(code))
    }

    /// Whether `code` is one of the four East Asian script codes.
    fn is_cjk_code(code: &str) -> bool {
        matches!(code, "Hang" | "Jpan" | "Hans" | "Hant")
    }

    /// The ISO 15924 code an IETF language tag names, for the four CJK
    /// scripts and the complex scripts a theme declares an entry for.
    /// `None` for every other tag, including `en-US`.
    ///
    /// `zh` splits on its script or region subtag: `zh-Hant`, `zh-TW`,
    /// `zh-HK` and `zh-MO` are Traditional and everything else
    /// Simplified.
    #[must_use]
    pub(crate) fn script_code_of_language(tag: &str) -> Option<&'static str> {
        let tag = tag.to_ascii_lowercase();
        if tag.starts_with("ko") {
            return Some("Hang");
        }
        if tag.starts_with("ja") {
            return Some("Jpan");
        }
        if tag.starts_with("zh") {
            let traditional = ["hant", "tw", "hk", "mo"];
            let subtags = tag.split(['-', '_']).skip(1);
            for subtag in subtags {
                if traditional.contains(&subtag) {
                    return Some("Hant");
                }
            }
            return Some("Hans");
        }
        // The complex scripts a PowerPoint theme declares an entry for,
        // by the primary language subtag; `iw` is the older tag for
        // Hebrew that Windows still writes.
        let primary = tag.split(['-', '_']).next().unwrap_or(&tag);
        match primary {
            "ar" | "fa" | "ur" | "ps" => Some("Arab"),
            "he" | "iw" | "yi" => Some("Hebr"),
            "th" => Some("Thai"),
            "hi" | "mr" | "ne" | "sa" | "kok" => Some("Deva"),
            "bn" | "as" => Some("Beng"),
            "gu" => Some("Gujr"),
            "ta" => Some("Taml"),
            "te" => Some("Telu"),
            "kn" => Some("Knda"),
            "ml" => Some("Mlym"),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
