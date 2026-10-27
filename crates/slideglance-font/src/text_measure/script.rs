//! Script classification and splitting a string into script runs.

// ── Script classification ────────────────────────────────────────────────────

/// The rendering script of a text segment.
///
/// Used by `split_by_script` and the renderer's font-selection pass.
/// CJK Script Equality rule: all four CJK scripts are treated symmetrically.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Script {
    /// Latin / non-CJK - uses the run's primary (`latin`) font.
    Latin,
    /// Hangul (Korean). ISO 15924 `Hang`.
    Korean,
    /// Hiragana / Katakana / Japanese-only ranges. ISO 15924 `Jpan`.
    Japanese,
    /// CJK Unified Ideographs and CJK-majority ranges defaulting to
    /// Simplified Chinese. ISO 15924 `Hans`.
    SimplifiedChinese,
    /// Traditional Chinese when explicitly classified; currently falls
    /// back to `SimplifiedChinese` for shared CJK blocks (no reliable
    /// Unicode range separation without `lang` metadata).
    /// ISO 15924 `Hant`.
    TraditionalChinese,
    /// Private Use Area: U+E000–EFFF and U+F100–F8FF → EA font.
    Pua,
    /// CJK punctuation and symbols that belong to no one CJK language:
    /// CJK Symbols and Punctuation, U+3000–303F, the halfwidth forms
    /// of the same marks, U+FF61–FF65, and the symbols PowerPoint draws
    /// in the East Asian slot ([`EAST_ASIAN_SYMBOLS`]). Unicode gives them
    /// `Script=Common` with script extensions over Han, Hiragana,
    /// Katakana, Hangul and Bopomofo, so a Korean, Japanese, Simplified
    /// or Traditional Chinese line writes them identically and none of
    /// the four owns them.
    ///
    /// [`split_by_script`] therefore never lets one start a segment
    /// beside an East Asian neighbour: it joins the segment it sits in,
    /// and reaches this variant only when it stands apart from every
    /// East Asian segment in the text. It is East Asian for
    /// [`Self::is_ea`], so the run's `<a:ea>` face draws it either way,
    /// and answers `None` from [`Self::code`], so the theme entry it
    /// reaches is the one the run's own language names rather than one
    /// script's.
    SharedCjk,
    /// The Symbol / Wingdings Private Use range U+F000–F0FF, drawn from
    /// the run's `<a:sym>` face: those codepoints mean nothing in any
    /// other face. ISO 15924 `Zsym` is not what a theme declares for
    /// them, so [`Self::code`] answers `None`.
    Symbol,
    /// Arabic. ISO 15924 `Arab`.
    Arabic,
    /// Hebrew. ISO 15924 `Hebr`.
    Hebrew,
    /// Thai. ISO 15924 `Thai`.
    Thai,
    /// Devanagari. ISO 15924 `Deva`.
    Devanagari,
    /// Bengali. ISO 15924 `Beng`.
    Bengali,
    /// Gujarati. ISO 15924 `Gujr`.
    Gujarati,
    /// Tamil. ISO 15924 `Taml`.
    Tamil,
    /// Telugu. ISO 15924 `Telu`.
    Telugu,
    /// Kannada. ISO 15924 `Knda`.
    Kannada,
    /// Malayalam. ISO 15924 `Mlym`.
    Malayalam,
}

impl Script {
    /// Returns `true` when this script should use the East-Asian (EA)
    /// font rather than the Latin font.
    #[must_use]
    pub fn is_ea(self) -> bool {
        matches!(
            self,
            Script::Korean
                | Script::Japanese
                | Script::SimplifiedChinese
                | Script::TraditionalChinese
                | Script::Pua
                | Script::SharedCjk
        )
    }

    /// Returns `true` for a script the standard's complex-script slot,
    /// `<a:cs>`, is for: one that is shaped, and whose characters a
    /// Latin face rarely carries.
    #[must_use]
    pub fn is_complex(self) -> bool {
        matches!(
            self,
            Script::Arabic
                | Script::Hebrew
                | Script::Thai
                | Script::Devanagari
                | Script::Bengali
                | Script::Gujarati
                | Script::Tamil
                | Script::Telugu
                | Script::Kannada
                | Script::Malayalam
        )
    }

    /// The ISO 15924 code a theme's `<a:font script="…">` entry carries
    /// for this script, or `None` for a script no theme declares an
    /// entry for: Latin, which `<a:latin>` carries, and the symbol
    /// range, which `<a:sym>` carries. [`Self::Pua`] answers `Jpan`: a
    /// Private Use codepoint carries no script of its own, and the EA
    /// font stack is what draws it.
    ///
    /// [`Self::SharedCjk`] answers `None` for the opposite reason: four
    /// scripts write those marks and no theme entry belongs to them, so
    /// naming any one code here would draw a Korean line's full stop
    /// from a Chinese face. The entry such a segment reaches is the one
    /// the run's own language names, which
    /// [`crate::ScriptFontContext::fallback_for_run`] resolves.
    #[must_use]
    pub fn code(self) -> Option<&'static str> {
        match self {
            Script::Korean => Some("Hang"),
            Script::Japanese | Script::Pua => Some("Jpan"),
            Script::SimplifiedChinese => Some("Hans"),
            Script::TraditionalChinese => Some("Hant"),
            Script::Arabic => Some("Arab"),
            Script::Hebrew => Some("Hebr"),
            Script::Thai => Some("Thai"),
            Script::Devanagari => Some("Deva"),
            Script::Bengali => Some("Beng"),
            Script::Gujarati => Some("Gujr"),
            Script::Tamil => Some("Taml"),
            Script::Telugu => Some("Telu"),
            Script::Kannada => Some("Knda"),
            Script::Malayalam => Some("Mlym"),
            Script::Latin | Script::Symbol | Script::SharedCjk => None,
        }
    }
}

/// A segment of text with a uniform script classification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextPart {
    /// The text fragment.
    pub text: String,
    /// Script detected for this fragment.
    pub script: Script,
}

/// Classify a single Unicode codepoint into a [`Script`].
///
/// Korean (Hangul) blocks, halfwidth Hangul included → [`Script::Korean`].
/// Hiragana / Katakana, halfwidth Katakana included → [`Script::Japanese`].
/// CJK Symbols and Punctuation, U+3000–303F, and the halfwidth forms of
/// the same marks, U+FF61–FF65 → [`Script::SharedCjk`]: all four CJK
/// scripts write them and none owns them.
/// The symbols of [`EAST_ASIAN_SYMBOLS`] → [`Script::SharedCjk`].
/// CJK Unified Ideographs and other shared CJK → [`Script::SimplifiedChinese`].
/// PUA U+E000–EFFF or U+F100–F8FF → [`Script::Pua`], and U+F000–F0FF →
/// [`Script::Symbol`].
/// Arabic, Hebrew, Thai and the Indic blocks → their own variants, which
/// [`Script::is_complex`] groups.
/// Everything else → [`Script::Latin`].
#[must_use]
pub fn classify_script(code_point: u32) -> Script {
    match code_point {
        // Arabic, Arabic Supplement, Arabic Extended-A, and the
        // presentation forms.
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => {
            Script::Arabic
        }
        // Hebrew and its presentation forms.
        0x0590..=0x05FF | 0xFB1D..=0xFB4F => Script::Hebrew,
        0x0E00..=0x0E7F => Script::Thai,
        // Devanagari and Devanagari Extended.
        0x0900..=0x097F | 0xA8E0..=0xA8FF => Script::Devanagari,
        0x0980..=0x09FF => Script::Bengali,
        0x0A80..=0x0AFF => Script::Gujarati,
        0x0B80..=0x0BFF => Script::Tamil,
        0x0C00..=0x0C7F => Script::Telugu,
        0x0C80..=0x0CFF => Script::Kannada,
        0x0D00..=0x0D7F => Script::Malayalam,
        // The Symbol / Wingdings range, drawn from the run's sym face.
        0xF000..=0xF0FF => Script::Symbol,
        // Hangul Jamo / Compatibility Jamo / Jamo Extended-A / Syllables / Jamo Extended-B
        // Halfwidth Hangul (U+FFA0-FFDC)
        0x1100..=0x11FF
        | 0x3130..=0x318F
        | 0xA960..=0xA97F
        | 0xAC00..=0xD7A3
        | 0xD7B0..=0xD7FF
        | 0xFFA0..=0xFFDC => Script::Korean,
        // Hiragana / Katakana / Katakana Phonetic Extensions, and
        // Halfwidth Katakana (U+FF66-FF9F), which carries the same
        // syllabary at half the em-square along with the prolonged
        // sound mark and the two voiced marks. Japanese by definition:
        // no other script writes it.
        0x3040..=0x309F | 0x30A0..=0x30FF | 0x31F0..=0x31FF | 0xFF66..=0xFF9F => Script::Japanese,
        // CJK Symbols and Punctuation, and the halfwidth forms of the
        // same marks. Unicode gives the block `Script=Common` with
        // script extensions over Han, Hiragana, Katakana, Hangul and
        // Bopomofo: a Korean, Japanese and Chinese line all write `。`
        // and `「`, so no one script's theme entry may claim them.
        0x3000..=0x303F | 0xFF61..=0xFF65 => Script::SharedCjk,
        // CJK Unified Ideographs + surrounding CJK blocks / Compatibility Ideographs
        // / Full-width Latin / Extension B
        // (cannot distinguish Hans/Hant from Unicode range alone)
        0x3040..=0x9FFF | 0xF900..=0xFAFF | 0xFF01..=0xFF60 | 0x2_0000..=0x2_A6DF => {
            Script::SimplifiedChinese
        }
        // PUA: U+E000–EFFF (General) and U+F100–F8FF.
        0xE000..=0xEFFF | 0xF100..=0xF8FF => Script::Pua,
        // The symbols outside the East Asian blocks that PowerPoint draws
        // in the East Asian slot whatever the run's language
        // ([`EAST_ASIAN_SYMBOLS`]): shared by the four scripts as the CJK
        // punctuation is.
        _ if is_east_asian_symbol(code_point) => Script::SharedCjk,
        _ => Script::Latin,
    }
}

/// The code points outside the East Asian blocks PowerPoint 16.114 for Mac
/// draws in a run's East Asian face whatever its language and its
/// neighbours, lying or standing, and whichever face the Latin slot names:
/// `§ ¨ ° ± ´ × ÷ ‼ ⁇ ⁈ ⁉ ™`, the two- and three-em dashes, the arrows `↔`
/// to `↙`, the enclosed alphanumerics, the geometric shapes, the
/// miscellaneous symbols and the dingbats, the CJK radicals and ideographic
/// description characters, the vertical and CJK compatibility forms, the
/// fullwidth and halfwidth signs `￠` to `￮` and the enclosed ideographic
/// supplement.
///
/// Read from the PDF's font of each mark Arial Unicode MS and Noto Sans CJK
/// JP both carry, between ideographs, Arial Unicode MS in the Latin slot,
/// under `en-US`, `ko-KR`, `ja-JP`, `zh-CN` and `zh-TW`, of each mark Times
/// New Roman and Noto Sans CJK JP both carry under `ja-JP`, and of marks
/// between ideographs and between Latin letters with Malgun Gothic in the
/// East Asian slot (`testing/powerpoint-probes/vertical-text`, `sweep` and
/// `slots`). Every block listed whole drew all its read marks so; `←` to
/// `↓`, the box drawing, the mathematical operators, `¶ · ※ ‰ ′ ℃ №`,
/// Greek, Cyrillic and the small form variants drew in the Latin face.
///
/// The marks those faces lack were read with Noto Sans CJK KR or Yu Gothic
/// in the Latin slot and Noto Sans CJK JP in the East Asian one, under
/// `en-US`, `ko-KR` and `ja-JP`: every code point of U+24EB-24FF,
/// U+2E80-2FFF and U+FE45-FE48 the two Noto faces carry drew in the East
/// Asian face (`testing/powerpoint-probes/east-asian-slot`, `residue`). The
/// code points of those ranges neither carries stand in the block unread:
/// U+2E9A, U+2EF4-2EFF and U+2FD6-2FEF, which Unicode leaves unassigned, and
/// the ideographic description characters U+2FFC-2FFF of Unicode 15.1.
pub const EAST_ASIAN_SYMBOLS: &[(u32, u32)] = &[
    (0x00A7, 0x00A8),
    (0x00B0, 0x00B1),
    (0x00B4, 0x00B4),
    (0x00D7, 0x00D7),
    (0x00F7, 0x00F7),
    (0x203C, 0x203C),
    (0x2047, 0x2049),
    (0x2122, 0x2122),
    (0x2194, 0x2199),
    (0x2460, 0x24FF),
    (0x25A0, 0x27BF),
    (0x2E3A, 0x2E3B),
    (0x2E80, 0x2FFF),
    (0xFE10, 0xFE1F),
    (0xFE30, 0xFE4F),
    (0xFFE0, 0xFFEE),
    (0x1_F200, 0x1_F2FF),
];

/// Whether `code_point` is one of [`EAST_ASIAN_SYMBOLS`].
fn is_east_asian_symbol(code_point: u32) -> bool {
    EAST_ASIAN_SYMBOLS
        .iter()
        .any(|&(start, end)| (start..=end).contains(&code_point))
}

/// Split `text` into runs of contiguous, uniformly-classified [`TextPart`]s.
///
/// Adjacent characters with the same [`Script`] are merged into one
/// `TextPart`. An empty input returns an empty `Vec`.
///
/// [`Script::SharedCjk`] is the exception, and the reason is that a
/// segment boundary is not free: each segment finds its own face and is
/// shaped on its own, so a boundary drawn through `、` draws that mark
/// from another language's face and drops the kerning pair across it.
/// Those marks belong to all four CJK scripts, so they never start a
/// segment beside an East Asian one: the mark joins the East Asian
/// segment it follows, or the East Asian segment that follows it when
/// it opens the text. A mark with no East Asian neighbour at all, one
/// between Latin words or one standing as the whole text, keeps a
/// segment of `SharedCjk`, which the `<a:ea>` slot still draws and
/// whose theme entry the run's own language names.
///
/// This is the split of a run in no East Asian language; a run's own
/// split, which reads its language, is [`split_run_by_script`].
#[must_use]
pub fn split_by_script(text: &str) -> Vec<TextPart> {
    split_classified(text, classify_script)
}

/// [`split_by_script`] for a run whose `lang` is `lang`: under an East
/// Asian language the quotation marks of [`EAST_ASIAN_QUOTES`] are
/// [`Script::SharedCjk`], drawn in the East Asian slot, and under any
/// other they are Latin.
#[must_use]
pub fn split_run_by_script(text: &str, lang: Option<&str>) -> Vec<TextPart> {
    let east_asian = is_east_asian_language(lang);
    split_classified(text, |code_point| {
        classify_script_in(code_point, east_asian)
    })
}

/// [`classify_script`] for a run whose language is East Asian or not:
/// the quotation marks of [`EAST_ASIAN_QUOTES`] are
/// [`Script::SharedCjk`] under an East Asian language.
#[must_use]
pub fn classify_script_in(code_point: u32, east_asian_language: bool) -> Script {
    if east_asian_language
        && EAST_ASIAN_QUOTES
            .iter()
            .any(|&quote| u32::from(quote) == code_point)
    {
        return Script::SharedCjk;
    }
    classify_script(code_point)
}

/// The quotation marks PowerPoint 16.114 for Mac draws in a run's East
/// Asian face when the run's `lang` is Korean, Japanese or Chinese
/// (`ko-KR`, `ja-JP`, `zh-CN`, `zh-TW` read) and in its Latin face under
/// any other: `‘ ’ ‚ “ ” „`, lying or standing, between ideographs or
/// Latin letters. `altLang` does not move them: a run of `lang="en-US"
/// altLang="ko-KR"` drew them in Arial Unicode MS, its Latin face. No other
/// mark of the probe moved with the language
/// (`testing/powerpoint-probes/vertical-text`, `sweep` and `slots`).
pub const EAST_ASIAN_QUOTES: [char; 6] = [
    '\u{2018}', '\u{2019}', '\u{201A}', '\u{201C}', '\u{201D}', '\u{201E}',
];

/// Whether a run's `lang` names an East Asian language: Korean, Japanese
/// or Chinese, by its primary subtag.
#[must_use]
pub fn is_east_asian_language(lang: Option<&str>) -> bool {
    lang.and_then(crate::ScriptFontContext::script_code_of_language)
        .is_some_and(|code| matches!(code, "Hang" | "Jpan" | "Hans" | "Hant"))
}

/// The split of [`split_by_script`] with `classify` naming each character's
/// script.
fn split_classified(text: &str, classify: impl Fn(u32) -> Script) -> Vec<TextPart> {
    let mut parts: Vec<TextPart> = Vec::new();
    let mut current = String::new();
    let mut current_script: Option<Script> = None;
    // Shared marks read before the segment they join is known.
    let mut pending = String::new();

    for ch in text.chars() {
        let script = classify(ch as u32);
        if script == Script::SharedCjk {
            if current_script.is_some_and(Script::is_ea) {
                current.push(ch);
            } else {
                pending.push(ch);
            }
            continue;
        }
        if !pending.is_empty() {
            if let Some(prev) = current_script.take() {
                parts.push(TextPart {
                    text: std::mem::take(&mut current),
                    script: prev,
                });
            }
            if script.is_ea() {
                // The marks open this segment rather than one of their
                // own, so the script that follows them draws them.
                current.push_str(&pending);
                pending.clear();
            } else {
                parts.push(TextPart {
                    text: std::mem::take(&mut pending),
                    script: Script::SharedCjk,
                });
            }
            current_script = Some(script);
            current.push(ch);
            continue;
        }
        match current_script {
            None => {
                current_script = Some(script);
                current.push(ch);
            }
            Some(prev) if prev == script => {
                current.push(ch);
            }
            Some(prev) => {
                parts.push(TextPart {
                    text: std::mem::take(&mut current),
                    script: prev,
                });
                current_script = Some(script);
                current.push(ch);
            }
        }
    }
    if !current.is_empty()
        && let Some(script) = current_script
    {
        parts.push(TextPart {
            text: std::mem::take(&mut current),
            script,
        });
    }
    if !pending.is_empty() {
        parts.push(TextPart {
            text: pending,
            script: Script::SharedCjk,
        });
    }
    join_neutrals_to_complex(&parts)
}

/// Whether `ch` belongs to no script of its own: whitespace and the ASCII
/// marks that are neither letters nor digits.
fn is_neutral(ch: char) -> bool {
    ch.is_whitespace() || (ch.is_ascii() && !ch.is_ascii_alphanumeric() && !ch.is_ascii_control())
}

/// `parts` with the marks of every part of neutral characters that
/// follows a complex-script part given that part's script, and those of
/// one opening the text the script of the complex-script part after it,
/// so they draw in that script's face. The marks stay parts of their own
/// and are shaped as the neutral runs they are: an `_` between two Arabic
/// words shaped with them in Calibri stood 1.3 px off the baseline
/// PowerPoint drew it on (corpus `generated/arabic-bullets` slide 2). The
/// spaces keep the run's Latin script: given the Thai and the Devanagari
/// faces' spaces, the lines of `generated/inherit-thai` and
/// `generated/inherit-devanagari` slide 1 drifted from PowerPoint's
/// after every space. A neutral part following any other part, or
/// standing alone, keeps its own script.
///
/// Measured in PowerPoint 16.113.4 for Mac: the `,` of a Devanagari line
/// and the `.` closing a Hebrew and an Arabic one were drawn in the
/// theme's entry for the script and Calibri, the run's Latin face, drew
/// nothing on the slide (corpus `generated/inherit-devanagari`,
/// `generated/inherit-hebrew` and `generated/inherit-arabic` slide 1).
/// East Asian parts are not joined: the `,` and `.` of a Korean line were
/// drawn in Calibri (`generated/inherit-korean` slide 1).
fn join_neutrals_to_complex(parts: &[TextPart]) -> Vec<TextPart> {
    let neutral =
        |part: &TextPart| part.script == Script::Latin && part.text.chars().all(is_neutral);
    let mut out: Vec<TextPart> = Vec::with_capacity(parts.len());
    for index in 0..parts.len() {
        let part = &parts[index];
        let joins = if neutral(part) {
            match out.last().map(|last| last.script) {
                Some(script) => Some(script).filter(|s| s.is_complex()),
                None => parts
                    .get(index + 1)
                    .map(|p| p.script)
                    .filter(|s| s.is_complex()),
            }
        } else {
            None
        };
        let Some(script) = joins else {
            out.push(part.clone());
            continue;
        };
        // Runs of marks take the script; runs of spaces keep Latin.
        let mut current = String::new();
        let mut current_space: Option<bool> = None;
        for ch in part.text.chars() {
            let space = ch.is_whitespace();
            if current_space.is_some_and(|held| held != space) {
                out.push(TextPart {
                    text: std::mem::take(&mut current),
                    script: if current_space == Some(true) {
                        Script::Latin
                    } else {
                        script
                    },
                });
            }
            current_space = Some(space);
            current.push(ch);
        }
        if !current.is_empty() {
            out.push(TextPart {
                text: current,
                script: if current_space == Some(true) {
                    Script::Latin
                } else {
                    script
                },
            });
        }
    }
    out
}
