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

use crate::text_measure::{Script, split_by_script};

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
        let parts = split_by_script(text);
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
mod tests {
    use super::*;

    fn fixture() -> ScriptFontContext {
        let mut major = BTreeMap::new();
        major.insert("Arab".to_string(), "Theme Arab".to_string());
        major.insert("Hebr".to_string(), "Theme Hebr".to_string());
        major.insert("Thai".to_string(), "Theme Thai".to_string());
        major.insert("Deva".to_string(), "Theme Deva".to_string());
        major.insert("Jpan".to_string(), "Yu Gothic".to_string());
        major.insert("Hang".to_string(), "맑은 고딕".to_string());
        major.insert("Hans".to_string(), "Microsoft YaHei".to_string());
        major.insert("Hant".to_string(), "Microsoft JhengHei".to_string());
        let mut minor = BTreeMap::new();
        minor.insert("Jpan".to_string(), "Meiryo".to_string());
        minor.insert("Hans".to_string(), "SimSun".to_string());
        ScriptFontContext::new(major, minor)
    }

    // -- Generic lookup -------------------------------------------------------

    #[test]
    fn empty_context_returns_none_everywhere() {
        let ctx = ScriptFontContext::empty();
        assert!(ctx.is_empty());
        assert_eq!(ctx.fallback_font("Jpan"), None);
        assert_eq!(ctx.fallback_font("Hang"), None);
        assert_eq!(ctx.fallback_font("Hans"), None);
        assert_eq!(ctx.fallback_font("Hant"), None);
    }

    #[test]
    fn major_font_lookup() {
        let ctx = fixture();
        assert_eq!(ctx.major_font("Jpan"), Some("Yu Gothic"));
        assert_eq!(ctx.major_font("Hang"), Some("맑은 고딕"));
        assert_eq!(ctx.major_font("Unknown"), None);
    }

    #[test]
    fn minor_font_lookup() {
        let ctx = fixture();
        assert_eq!(ctx.minor_font("Jpan"), Some("Meiryo"));
        assert_eq!(ctx.minor_font("Hans"), Some("SimSun"));
        // Hang has no minor entry in fixture.
        assert_eq!(ctx.minor_font("Hang"), None);
    }

    #[test]
    fn fallback_prefers_major_then_minor() {
        let ctx = fixture();
        // Has both major and minor - major wins.
        assert_eq!(ctx.fallback_font("Jpan"), Some("Yu Gothic"));
        // Hang has only major - major used.
        assert_eq!(ctx.fallback_font("Hang"), Some("맑은 고딕"));
        // Major-only minor missing case (Hant has only major).
        assert_eq!(ctx.fallback_font("Hant"), Some("Microsoft JhengHei"));
    }

    #[test]
    fn fallback_uses_minor_when_major_missing() {
        let major = BTreeMap::new();
        let mut minor = BTreeMap::new();
        minor.insert("Jpan".to_string(), "Meiryo".to_string());
        let ctx = ScriptFontContext::new(major, minor);
        assert_eq!(ctx.fallback_font("Jpan"), Some("Meiryo"));
    }

    // -- CJK Script Equality helpers ------------------------------------------

    #[test]
    fn cjk_fallback_helpers_match_generic_lookup() {
        let ctx = fixture();
        assert_eq!(ctx.jpan_fallback(), ctx.fallback_font("Jpan"));
        assert_eq!(ctx.hang_fallback(), ctx.fallback_font("Hang"));
        assert_eq!(ctx.hans_fallback(), ctx.fallback_font("Hans"));
        assert_eq!(ctx.hant_fallback(), ctx.fallback_font("Hant"));
    }

    #[test]
    fn cjk_fallbacks_iterates_in_canonical_order() {
        let ctx = fixture();
        let collected: Vec<(&str, &str)> = ctx.cjk_fallbacks().collect();
        // ISO 15924 lexicographic: Hang < Hans < Hant < Jpan
        assert_eq!(
            collected,
            vec![
                ("Hang", "맑은 고딕"),
                ("Hans", "Microsoft YaHei"),
                ("Hant", "Microsoft JhengHei"),
                ("Jpan", "Yu Gothic"),
            ]
        );
    }

    #[test]
    fn cjk_fallbacks_skips_missing_scripts() {
        let mut major = BTreeMap::new();
        major.insert("Jpan".to_string(), "Yu Gothic".to_string());
        major.insert("Hans".to_string(), "Microsoft YaHei".to_string());
        let ctx = ScriptFontContext::new(major, BTreeMap::new());
        let collected: Vec<(&str, &str)> = ctx.cjk_fallbacks().collect();
        // Lexicographic: Hans before Jpan.
        assert_eq!(
            collected,
            vec![("Hans", "Microsoft YaHei"), ("Jpan", "Yu Gothic")]
        );
    }

    // -- CJK Script Equality verification --------------------------------------

    #[test]
    fn cjk_equality_all_four_scripts_have_dedicated_helpers() {
        // Surface-level verification: each CJK script has a named helper
        // that is implementation-equivalent to fallback_font(<code>). This
        // is the structural assertion behind the project rule.
        let ctx = fixture();
        let helpers: [Option<&str>; 4] = [
            ctx.jpan_fallback(),
            ctx.hang_fallback(),
            ctx.hans_fallback(),
            ctx.hant_fallback(),
        ];
        let generic: [Option<&str>; 4] = [
            ctx.fallback_font("Jpan"),
            ctx.fallback_font("Hang"),
            ctx.fallback_font("Hans"),
            ctx.fallback_font("Hant"),
        ];
        assert_eq!(helpers, generic);
    }

    #[test]
    fn cjk_script_codes_constant_lists_all_four_scripts_in_order() {
        // ISO 15924 lexicographic order (KDD-14).
        assert_eq!(CJK_SCRIPT_CODES, ["Hang", "Hans", "Hant", "Jpan"]);
    }

    // -- Non-CJK scripts work too (Arab / Thai / etc.) ------------------------

    #[test]
    fn arbitrary_script_codes_are_supported() {
        let mut major = BTreeMap::new();
        major.insert("Arab".to_string(), "Arial".to_string());
        major.insert("Thai".to_string(), "Cordia New".to_string());
        let ctx = ScriptFontContext::new(major, BTreeMap::new());
        assert_eq!(ctx.fallback_font("Arab"), Some("Arial"));
        assert_eq!(ctx.fallback_font("Thai"), Some("Cordia New"));
    }

    // -- Tables exposed for merging / iteration -------------------------------

    #[test]
    fn major_and_minor_tables_are_exposed() {
        let ctx = fixture();
        assert_eq!(ctx.major_table().len(), 8);
        assert_eq!(ctx.minor_table().len(), 2);
    }

    // -- The step that answers before the machine -----------------------------

    /// One function, four scripts, one assertion each: the CJK-equality
    /// rule stated as a test rather than as a comment.
    #[test]
    fn text_in_each_cjk_script_reaches_its_own_theme_entry() {
        let ctx = fixture();
        assert_eq!(ctx.fallback_for_text("한글 본문"), Some("맑은 고딕"));
        assert_eq!(ctx.fallback_for_text("日本語の本文"), Some("Yu Gothic"));
        assert_eq!(
            ctx.fallback_for_text("简体中文正文"),
            Some("Microsoft YaHei")
        );
        assert_eq!(
            ctx.fallback_for_run("繁體中文正文", None, Some("zh-TW")),
            Some("Microsoft JhengHei")
        );
    }

    /// CJK punctuation carries no evidence of its own either, and all
    /// four scripts write it, so a run of marks alone reaches the entry
    /// its own language names. With nothing declared no entry is
    /// claimed: `。` drawn from a Simplified Chinese face on a Korean
    /// line is the defect this answers.
    #[test]
    fn shared_punctuation_reaches_the_entry_the_run_s_language_names() {
        let ctx = fixture();
        for (lang, want) in [
            ("ko-KR", "맑은 고딕"),
            ("ja-JP", "Yu Gothic"),
            ("zh-CN", "Microsoft YaHei"),
            ("zh-TW", "Microsoft JhengHei"),
        ] {
            assert_eq!(ctx.fallback_for_run("。", Some(lang), None), Some(want));
            assert_eq!(
                ctx.fallback_for_run("「」、。", Some("en-US"), Some(lang)),
                Some(want)
            );
        }
        assert_eq!(ctx.fallback_for_run("。", None, None), None);
    }

    /// A mark beside text that names its own script goes with that
    /// text, so the entry is the text's and never the mark's.
    #[test]
    fn a_mark_beside_text_reaches_the_text_s_entry() {
        let ctx = fixture();
        assert_eq!(ctx.fallback_for_text("「한글」입니다。"), Some("맑은 고딕"));
        assert_eq!(ctx.fallback_for_text("「かな」です。"), Some("Yu Gothic"));
        assert_eq!(
            ctx.fallback_for_run("「中文」。", None, Some("zh-CN")),
            Some("Microsoft YaHei")
        );
        assert_eq!(
            ctx.fallback_for_run("「繁體」。", None, Some("zh-TW")),
            Some("Microsoft JhengHei")
        );
    }

    /// Han characters carry no evidence of their own, so the run's
    /// declared language is what separates the two Chinese entries and
    /// reaches the Japanese one.
    #[test]
    fn a_declared_language_decides_what_han_alone_cannot() {
        let ctx = fixture();
        assert_eq!(
            ctx.fallback_for_run("中文", None, Some("zh-Hant")),
            Some("Microsoft JhengHei")
        );
        assert_eq!(
            ctx.fallback_for_run("中文", None, Some("zh-HK")),
            Some("Microsoft JhengHei")
        );
        assert_eq!(
            ctx.fallback_for_run("中文", None, Some("zh-CN")),
            Some("Microsoft YaHei")
        );
        assert_eq!(
            ctx.fallback_for_run("漢字", None, Some("ja-JP")),
            Some("Yu Gothic")
        );
        assert_eq!(
            ctx.fallback_for_run("漢字", Some("ko-KR"), None),
            Some("맑은 고딕")
        );
        // With nothing declared, shared Han is where the classifier puts it.
        assert_eq!(
            ctx.fallback_for_run("中文", None, None),
            Some("Microsoft YaHei")
        );
    }

    /// PowerPoint writes a Japanese run as `lang="ja-JP" altLang="en-US"`
    /// and a Latin run in the same deck as `lang="en-US" altLang="ja-JP"`:
    /// the East Asian language is in whichever of the two attributes is
    /// not the Latin one. So the attribute that names a CJK language
    /// decides, not a fixed one of the two.
    #[test]
    fn whichever_of_lang_and_alt_lang_names_a_cjk_language_decides() {
        let ctx = fixture();
        assert_eq!(
            ctx.fallback_for_run("漢字", Some("ja-JP"), Some("en-US")),
            Some("Yu Gothic")
        );
        assert_eq!(
            ctx.fallback_for_run("漢字", Some("en-US"), Some("ja-JP")),
            Some("Yu Gothic")
        );
        assert_eq!(
            ctx.fallback_for_run("繁體", Some("zh-TW"), Some("en-US")),
            Some("Microsoft JhengHei")
        );
        assert_eq!(
            ctx.fallback_for_run("繁體", Some("en-US"), Some("zh-TW")),
            Some("Microsoft JhengHei")
        );
    }

    /// The text's own characters outrank the declaration, because a run
    /// of Korean marked `en-US` is the common case, not the rare one.
    #[test]
    fn hangul_and_kana_outrank_a_declared_language() {
        let ctx = fixture();
        assert_eq!(
            ctx.fallback_for_run("한글 본문", Some("en-US"), None),
            Some("맑은 고딕")
        );
        assert_eq!(
            ctx.fallback_for_run("かな", Some("en-US"), Some("zh-CN")),
            Some("Yu Gothic")
        );
    }

    #[test]
    fn a_latin_language_tag_names_no_script() {
        let ctx = fixture();
        assert_eq!(
            ctx.fallback_for_run("Readable text", Some("en-US"), None),
            None
        );
    }

    #[test]
    fn latin_text_asks_the_theme_for_no_script_font() {
        let ctx = fixture();
        assert_eq!(ctx.fallback_for_text("Readable text"), None);
        assert_eq!(ctx.fallback_for_text(""), None);
    }

    /// A Latin word ahead of the Korean does not send the line to the
    /// Japanese entry, and Han characters ahead of a kana do not send a
    /// Japanese line to the Chinese one.
    #[test]
    fn a_mixed_line_takes_the_script_its_own_characters_identify() {
        let ctx = fixture();
        assert_eq!(ctx.fallback_for_text("SlideGlance 한글"), Some("맑은 고딕"));
        assert_eq!(ctx.fallback_for_text("漢字とかな"), Some("Yu Gothic"));
        assert_eq!(ctx.fallback_for_text("한국어 漢字"), Some("맑은 고딕"));
    }

    #[test]
    fn a_theme_that_declares_nothing_answers_nothing() {
        let ctx = ScriptFontContext::empty();
        assert_eq!(ctx.fallback_for_text("한글 본문"), None);
    }

    /// A complex script names its theme entry by its characters, as
    /// Hangul and kana do, whatever the run's language says; and the
    /// language names it for a run whose text alone cannot.
    #[test]
    fn a_complex_script_reaches_its_own_theme_entry() {
        let ctx = fixture();
        assert_eq!(
            ctx.fallback_for_run("\u{0639}\u{0631}\u{0628}\u{064A}", Some("en-US"), None),
            Some("Theme Arab")
        );
        assert_eq!(
            ctx.fallback_for_run("\u{05E2}\u{05D1}\u{05E8}\u{05D9}\u{05EA}", None, None),
            Some("Theme Hebr")
        );
        assert_eq!(
            ctx.fallback_for_run("\u{0E44}\u{0E17}\u{0E22}", None, None),
            Some("Theme Thai")
        );
        assert_eq!(
            ctx.fallback_for_run(
                "\u{0939}\u{093F}\u{0928}\u{094D}\u{0926}\u{0940}",
                None,
                None
            ),
            Some("Theme Deva")
        );
        assert_eq!(
            ScriptFontContext::script_code_of_language("ar-SA"),
            Some("Arab")
        );
        assert_eq!(
            ScriptFontContext::script_code_of_language("iw-IL"),
            Some("Hebr")
        );
        assert_eq!(
            ScriptFontContext::script_code_of_language("hi-IN"),
            Some("Deva")
        );
        assert_eq!(ScriptFontContext::script_code_of_language("el-GR"), None);
    }

    /// A run with no East Asian and no complex-script character is
    /// reached by its declared language: the digits of an Arabic table
    /// cell under `ar-SA` take the theme's `Arab` entry, and the same
    /// for `he-IL`, `th-TH` and `hi-IN`, from `lang` or `altLang`.
    #[test]
    fn a_latin_run_under_a_complex_script_language_reaches_that_entry() {
        let ctx = fixture();
        for (tag, entry) in [
            ("ar-SA", "Theme Arab"),
            ("fa-IR", "Theme Arab"),
            ("he-IL", "Theme Hebr"),
            ("iw-IL", "Theme Hebr"),
            ("th-TH", "Theme Thai"),
            ("hi-IN", "Theme Deva"),
            ("mr-IN", "Theme Deva"),
            ("ne-NP", "Theme Deva"),
        ] {
            assert_eq!(
                ctx.fallback_for_run("76", Some(tag), None),
                Some(entry),
                "lang {tag}"
            );
            assert_eq!(
                ctx.fallback_for_run("76", Some("en-US"), Some(tag)),
                Some(entry),
                "altLang {tag}"
            );
        }
        // A language whose theme entry is absent answers nothing.
        assert_eq!(ctx.fallback_for_run("76", Some("bn-BD"), None), None);
    }

    /// The four CJK codes are not taken from the tag for such a run: a
    /// Latin word in a Korean deck draws in its own Latin face. Greek
    /// and Cyrillic name no script at all.
    #[test]
    fn a_latin_run_under_a_cjk_or_european_language_stays_silent() {
        let ctx = fixture();
        for tag in [
            "ko-KR", "ja-JP", "zh-CN", "zh-TW", "el-GR", "ru-RU", "en-US",
        ] {
            assert_eq!(
                ctx.fallback_for_run("Readable 76", Some(tag), None),
                None,
                "lang {tag}"
            );
        }
        // And characters still outrank the tag: Arabic under `ko-KR` is
        // Arabic, Hangul under `ar-SA` is Korean.
        assert_eq!(
            ctx.fallback_for_run("\u{0639}\u{0631}", Some("ko-KR"), None),
            Some("Theme Arab")
        );
        assert_eq!(
            ctx.fallback_for_run("한글", Some("ar-SA"), None),
            Some("맑은 고딕")
        );
    }
}
