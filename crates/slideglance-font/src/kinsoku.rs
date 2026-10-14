//! CJK line-breaking restrictions (kinsoku shori / 금칙 처리).
//!
//! Two classes of character constrain where a line may break:
//!
//! - **No-start**: closing brackets and quotes, sentence punctuation,
//!   the middle dot, the ellipsis, the repeat marks, the small kana at
//!   the strict level, and (after a digit) `%‰℃`. None of them may open
//!   a line.
//! - **No-end**: opening brackets and quotes, and (before a digit) a
//!   currency sign or `#`. None of them may close a line.
//!
//! The classes are script-neutral: Hangul, Japanese and both Chinese
//! scripts share the same brackets, quotes and punctuation, so one
//! table serves all four (see "CJK Script Equality" in the project's
//! instructions). Where a rule differs by language it is because
//! PowerPoint was measured setting that language differently.
//!
//! # The two levels
//!
//! `<p:presentation @strictFirstAndLastChars>` picks between two sets of
//! characters that may not open a line. The ECMA-376 attribute is a
//! boolean whose schema default is `true` (`CT_Presentation` in
//! `pml.xsd`); WordprocessingML spells the same choice as
//! `<w:strictFirstAndLastChars>`, which Microsoft documents as "the
//! strict set of Kinsoku rules shall be applied … if this element is
//! omitted, then standard rules shall apply"
//! (<https://learn.microsoft.com/en-us/previous-versions/office/developer/office-2010/cc879937(v=office.14)>).
//!
//! The two sets differ by exactly one group of characters. ECMA-376
//! Part 4's default kinsoku settings give, for Japanese, a standard
//! no-start set of
//! `!%),.:;?]}¢°'"‰′″℃、。々〉》」』】〕゛゜ゝゞ・ヽヾ！％），．：；？］｝｡｣､･ﾞﾟ￠`
//! and a strict no-start set that adds the small kana and the prolonged
//! sound mark: `ぁぃぅぇぉっゃゅょゎ`, `ァィゥェォッャュョヮヵヶ`, `ー`
//! and their halfwidth forms `ｧｨｩｪｫｬｭｮｯｰ`
//! (<https://c-rex.net/samples/ooxml/e1/Part4/OOXML_P4_DOCX_kinsoku_topic_ID0ER3HK.html>).
//! Everything else, the brackets, the quotes, the sentence punctuation,
//! the middle dot and the iteration marks, is in both. The same
//! documented defaults give Korean, Simplified Chinese and Traditional
//! Chinese one set each, with no strict variant, so the level changes
//! nothing for text in those scripts: none of the characters it adds
//! occurs in them. The tables here are the union of the five documented
//! sets, so a character any one of them names is held wherever it
//! occurs: the Chinese sets' vertical and small forms, the Japanese
//! sets' halfwidth forms, the Korean set's primes. One pair of tables
//! therefore serves all four scripts; the only question a rule asks of
//! the run's language is the measured one below, where PowerPoint sets
//! Korean apart from the other three.
//!
//! Four departures from the documented strings, each on purpose. The
//! unit signs `%‰℃°` and the currency signs are held only beside a
//! digit, where the documented sets hold them everywhere, and across a
//! space only in a Korean run ([`forbids_spaced_break_in_run`]), and a
//! Chinese run does not hold `℃` after a digit at all; the
//! Korean set's fullwidth won sign `￦` is held in a Korean run only,
//! since PowerPoint ends a Japanese or Chinese line on it; the Simplified
//! Chinese no-end set lists the fullwidth full stop `．`, which would
//! drag every sentence ending at a line's end onto the next line, and
//! it is left out; and the ASCII quotes are left out of the no-start
//! set because they open Latin tokens.
//!
//! [`forbids_break`] is the whole interface: it answers whether a break
//! between two adjacent characters is allowed. It is a pure function of
//! the two code points and the level, so wrapping stays deterministic
//! across runs and platforms.

use crate::text_model::KinsokuSets;

use crate::script_context::ScriptFontContext;

/// Which set of characters may not open a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum KinsokuLevel {
    /// `strictFirstAndLastChars="1"`, the schema default: the small kana
    /// and the prolonged sound mark may not open a line either.
    #[default]
    Strict,
    /// `strictFirstAndLastChars="0"`: only the punctuation, brackets,
    /// quotes and iteration marks may not open a line.
    Standard,
}

impl KinsokuLevel {
    /// The level a deck asks for with its `strictFirstAndLastChars`.
    #[must_use]
    pub const fn from_strict(strict: bool) -> Self {
        if strict { Self::Strict } else { Self::Standard }
    }
}

/// Characters that may never begin a line, at either level.
fn is_no_start(ch: char) -> bool {
    matches!(
        ch,
        // Closing brackets and parentheses, halfwidth and fullwidth, and
        // the vertical and small forms the Chinese sets list.
        ')' | ']' | '}' | '〉' | '》' | '」' | '』' | '】' | '〕' | '）' | '］' | '｝'
        | '〗' | '〙' | '〛' | '｠' | '⟩' | '｣'
        | '︶' | '︸' | '︺' | '︼' | '︾' | '﹀' | '﹂' | '﹄' | '﹚' | '﹜' | '﹞'
        // Closing quotes, and the closing angle of a quoted term. The
        // ASCII straight quotes stay out: `'tis` and `"quoted` open a
        // Latin token, and Latin word boundaries are left alone; their
        // fullwidth forms are CJK punctuation and stay in.
        | '”' | '’' | '>' | '＞' | '›' | '〞' | '＂' | '＇' | '｀'
        // Sentence punctuation, halfwidth and fullwidth, and the small
        // forms.
        | '.' | ',' | '!' | '?' | ';' | ':' | '、' | '。' | '，' | '．' | '！' | '？'
        | '；' | '：' | '｡' | '､' | '∶' | '︰'
        | '﹐' | '﹑' | '﹒' | '﹔' | '﹕' | '﹖' | '﹗'
        // Middle dots, ellipses, dashes and the bullet.
        | '·' | '・' | '･' | '…' | '‥' | '⋯' | '‧' | '•'
        | '–' | '—' | '―' | '‖' | '︱' | '︳' | '︴' | '﹏' | '╴' | '｜' | '～'
        // Primes and the spacing accents and sound marks that attach to
        // the character before them.
        | '′' | '″' | '¨' | 'ˇ' | 'ˉ' | '゛' | '゜' | 'ﾞ' | 'ﾟ'
        // Repeat marks and the ditto mark.
        | 'ゝ' | 'ゞ' | 'ヽ' | 'ヾ' | '々' | '〻' | '〳' | '〴' | '〵' | '〃'
        // The cent sign, halfwidth and fullwidth, which every set lists
        // without a digit condition.
        | '¢' | '￠'
    )
}

/// Characters that may never begin a line at [`KinsokuLevel::Strict`]
/// and may at [`KinsokuLevel::Standard`].
///
/// The small kana and the prolonged sound mark belong to the syllable in
/// front of them, so the strict set holds them back with it. They are the
/// whole of the difference between the two documented sets.
fn is_no_start_strict_only(ch: char) -> bool {
    matches!(
        ch,
        // Small hiragana.
        'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ' | 'っ' | 'ゃ' | 'ゅ' | 'ょ' | 'ゎ' | 'ゕ' | 'ゖ'
        // Small katakana, fullwidth and halfwidth.
        | 'ァ' | 'ィ' | 'ゥ' | 'ェ' | 'ォ' | 'ッ' | 'ャ' | 'ュ' | 'ョ' | 'ヮ' | 'ヵ' | 'ヶ'
        | 'ｧ' | 'ｨ' | 'ｩ' | 'ｪ' | 'ｫ' | 'ｬ' | 'ｭ' | 'ｮ' | 'ｯ'
        // The prolonged sound mark, fullwidth and halfwidth.
        | 'ー' | 'ｰ'
    )
}

/// Characters that may never begin a line when they follow a digit.
///
/// A unit sign belongs to the number it measures, so `50` / `%` is
/// wrong while a bare `%` opening a line (a column header, say) is not
/// worth moving a word for.
fn is_no_start_after_digit(ch: char) -> bool {
    matches!(ch, '%' | '％' | '‰' | '℃' | '℉' | '°')
}

/// Characters that may never end a line, unconditionally.
fn is_no_end(ch: char) -> bool {
    matches!(
        ch,
        // Opening brackets and parentheses, halfwidth and fullwidth, and
        // the vertical and small forms the Chinese sets list.
        '(' | '[' | '{' | '〈' | '《' | '「' | '『' | '【' | '〔' | '（' | '［' | '｛'
        | '〖' | '〘' | '〚' | '｟' | '⟨' | '｢'
        | '︵' | '︷' | '︹' | '︻' | '︽' | '︿' | '﹁' | '﹃' | '﹙' | '﹛' | '﹝'
        // Opening quotes.
        | '“' | '‘' | '〝' | '‵'
        // The middle dot, which the Simplified Chinese set lists at both
        // ends: it joins the names either side of it.
        | '·'
    )
}

/// Characters that may never end a line when a digit follows.
fn is_no_end_before_digit(ch: char) -> bool {
    matches!(
        ch,
        // The backslash is the yen sign of JIS X 0201, which is how the
        // Japanese and Korean sets come to list it. The won signs are not
        // here: the Korean set names the fullwidth `￦` alone, which
        // `forbids_break_for` holds for a Korean run only. Measured in
        // PowerPoint 16.113 for Mac: `ja-JP`, `zh-CN` and `zh-TW` runs
        // ended a line on the `￦` of `￦１２００`, and a `ko-KR` run
        // ended one on the halfwidth `₩` of `₩ 300`.
        '#' | '＃' | '$' | '＄' | '¥' | '￥' | '\\' | '£' | '￡' | '€' | '¢' | '₽' | '₹'
    )
}

/// Whether `ch` counts as a digit for the conditional classes above.
fn is_digit(ch: char) -> bool {
    ch.is_ascii_digit() || ('０'..='９').contains(&ch)
}

/// The line-breaking rules one render wraps by.
///
/// A deck states its own pair of character sets in `<p:kinsoku>`; one
/// that states none wraps on ECMA-376 Part 4's defaults, which
/// [`KinsokuLevel`] picks between. Both forms are resolved once, where
/// a text body begins laying out, and carried from there, so the
/// per-character test stays a pure function of two code points and a
/// reference to this.
///
/// A stated pair replaces the defaults whole rather than adding to
/// them, for the language it names: `@invalStChars` and `@invalEndChars`
/// are required attributes and the standard reads them as the complete
/// sets, so the conditional classes the default tables carry (`%‰℃`
/// after a digit, a currency sign before one) are not in force beside
/// them either.
///
/// The sets govern the language their `@lang` names. ECMA-376 Part 1
/// §19.2.1.17 reads the attribute as the East Asian language the
/// settings apply to, and PowerPoint's own dialog defines the custom
/// characters under a chosen language, so a deck set up while writing
/// Japanese changes how its Japanese runs break and leaves its Korean
/// and Chinese runs on the default tables. Which language a run is in
/// is read from its `lang` and `altLang` by [`east_asian_language`];
/// the four CJK scripts go through the one comparison in
/// [`Kinsoku::stated_for`]. A `<p:kinsoku>` with no `@lang`, and a run
/// that names no East Asian language, take the stated sets.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Kinsoku {
    level: KinsokuLevel,
    stated: Option<KinsokuSets>,
}

impl Kinsoku {
    /// The default tables at the level the deck's
    /// `strictFirstAndLastChars` asked for.
    #[must_use]
    pub const fn level(level: KinsokuLevel) -> Self {
        Self {
            level,
            stated: None,
        }
    }

    /// The deck's own sets when it states a `<p:kinsoku>`, and the
    /// default tables at `level` when it does not.
    #[must_use]
    pub fn of(level: KinsokuLevel, stated: Option<KinsokuSets>) -> Self {
        Self { level, stated }
    }

    /// The sets the deck stated, or `None` when it stated none.
    #[must_use]
    pub const fn stated(&self) -> Option<&KinsokuSets> {
        self.stated.as_ref()
    }

    /// The sets the deck stated when they govern a run in `language`, an
    /// East Asian language tag as [`east_asian_language`] reads it, or
    /// `None` when the deck stated none or stated them for another
    /// language.
    ///
    /// The stated `@lang` and the run's tag are compared as the CJK
    /// script each names (`ko-KR` and `ko` are one language; `zh-CN` and
    /// `zh-TW` are two), so the four scripts are told apart by one rule.
    /// A stated element with no `@lang` governs every run, and a run
    /// naming no East Asian language takes the deck's sets, since the
    /// deck is the only thing that says how its own text breaks.
    #[must_use]
    pub fn stated_for(&self, language: Option<&str>) -> Option<&KinsokuSets> {
        let sets = self.stated.as_ref()?;
        let Some(stated_lang) = sets.lang.as_deref() else {
            return Some(sets);
        };
        let Some(run_lang) = language else {
            return Some(sets);
        };
        let stated_script = ScriptFontContext::script_code_of_language(stated_lang);
        let run_script = ScriptFontContext::script_code_of_language(run_lang);
        match (stated_script, run_script) {
            (Some(stated), Some(run)) if stated == run => Some(sets),
            // A stated tag that names no CJK script (`en-US`) narrows
            // nothing: the sets stand for the deck.
            (None, _) => Some(sets),
            _ => None,
        }
    }
}

/// The East Asian language a run is in, from its `lang` and `altLang`.
///
/// A run's `lang` is the language of its text and `altLang` the East
/// Asian language beside it, which is where PowerPoint puts `ja-JP` on
/// a run whose `lang` is `en-US`. `altLang` is read first: where both
/// name a CJK script, PowerPoint breaks the run's East Asian text by
/// `altLang` (a `ko-KR` run with `altLang` `ja-JP` breaks `縦書き。ページー`
/// by character, as Japanese, where a `ko-KR` run alone sets it as one
/// word). `None` when neither names one.
#[must_use]
pub fn east_asian_language<'a>(
    lang: Option<&'a str>,
    alt_lang: Option<&'a str>,
) -> Option<&'a str> {
    [alt_lang, lang].into_iter().flatten().find(|tag| {
        ScriptFontContext::script_code_of_language(tag)
            .is_some_and(|code| matches!(code, "Hang" | "Jpan" | "Hans" | "Hant"))
    })
}

/// Which East Asian line-breaking a run takes, by the language
/// [`east_asian_language`] reads off it.
///
/// Measured in PowerPoint 16 (a 13-em column, the fourteenth character a
/// mark, saved as PDF and read back):
///
/// - a run in `zh-CN` or `zh-TW` takes the character before `．` down
///   with it;
/// - a run in `ja-JP` takes the character before `）』」！` or a small
///   kana down with it;
/// - a run in `ko-KR` splits a word too wide for the column by character
///   with no rule held, so a mark that meets the column inside it opens
///   the next line; a break between words still keeps `%` with the
///   number before it;
/// - a run naming no East Asian language (none, or `en-US`) hangs
///   nothing and holds nothing: `。」` open the next line, `「` ends one,
///   and `℃`, `%` and `·` fall where the width puts them.
///
/// Which closing marks hang past the column is [`Self::hangs`].
/// `altLang` counts as `lang` does (`en-US` with `altLang` `ja-JP` breaks
/// as `ja-JP`). CJK equality: all four scripts are read from this one
/// table, and where they differ it is because PowerPoint sets them
/// differently, each difference measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EastAsianBreaking {
    /// No East Asian rule: a run naming no East Asian language.
    Off,
    /// Simplified Chinese.
    Chinese,
    /// Traditional Chinese: breaks as [`Self::Chinese`] does and hangs
    /// three marks fewer ([`Self::hangs`]).
    TraditionalChinese,
    /// Japanese.
    Japanese,
    /// Korean.
    Korean,
}

impl EastAsianBreaking {
    /// The breaking a run whose East Asian language is `language` takes.
    #[must_use]
    pub fn of_language(language: Option<&str>) -> Self {
        match language.and_then(ScriptFontContext::script_code_of_language) {
            Some("Hans") => Self::Chinese,
            Some("Hant") => Self::TraditionalChinese,
            Some("Jpan") => Self::Japanese,
            Some("Hang") => Self::Korean,
            _ => Self::Off,
        }
    }

    /// Whether `ch` hangs past the end of a line it overruns rather than
    /// opening the next one or taking a character down with it.
    ///
    /// Measured in PowerPoint 16.113 for Mac: `가나다 이다` then the mark
    /// then ` 끝` at 12 pt in Malgun Gothic, in a column 0.3 pt wider than
    /// the text before the mark, one box per slide, saved as PDF. The mark
    /// ended the first line past the column in these runs:
    ///
    /// - `ko-KR`: `. , ! ? ) ] } : ;` and `、。，．」』）］｝〉》】〕〗！？：；’”`;
    /// - `zh-CN`: the Korean set without `．`;
    /// - `zh-TW`: the `zh-CN` set without `］｝〗`;
    /// - `ja-JP`: `. , 、。，．` only.
    ///
    /// `' " > %`, `〙〛`, the halfwidth and small kana, `ー` and `～` hung in
    /// none of them, and a run naming no East Asian language hangs
    /// nothing. The same held with `word` in place of `이다`. CJK equality:
    /// the four scripts are each measured and differ only as listed.
    #[must_use]
    pub fn hangs(self, ch: char) -> bool {
        const CHINESE: &str = ".,!?)]}:;、。，」』）］｝〉》】〕〗！？：；’”";
        match self {
            Self::Off => false,
            Self::Korean => CHINESE.contains(ch) || ch == '．',
            Self::Chinese => CHINESE.contains(ch),
            Self::TraditionalChinese => CHINESE.contains(ch) && !matches!(ch, '］' | '｝' | '〗'),
            Self::Japanese => matches!(ch, '.' | ',' | '、' | '。' | '，' | '．'),
        }
    }

    /// Whether a run in this language may open a line on `ch` although
    /// the union of the documented no-start sets holds it back.
    ///
    /// Measured in PowerPoint 16.113 for Mac, strict level: `あいう 日本語`,
    /// `汉字中 文字` and `漢字中 文字` in Yu Gothic, Microsoft YaHei and
    /// Microsoft JhengHei at 12 pt, then the mark and ` 末`, in a column
    /// 0.3 pt wider than the text before the mark. The mark opened the
    /// second line on its own:
    ///
    /// - `ja-JP`: `>〗〙〛～`;
    /// - `zh-CN`: `>〙〛`, `ー`, `｡､･`, `ヽヾゝゞ` and the small kana
    ///   (`ぁっゃ` measured, the rest of their class with them);
    /// - `zh-TW`: the `zh-CN` marks and `〗］｝～々`.
    ///
    /// The same held with Hangul before the mark.
    ///
    /// The middle dot `·` (U+00B7), which only the two Chinese sets list
    /// as no-start, opens a line in `ko-KR` and `ja-JP` runs: measured in
    /// PowerPoint 16.113.3 for Mac with a presentation-level
    /// `latinLnBrk="0"`, Pretendard at 11 pt, `가나다라 · 마바사아 · …` and
    /// its kana, Simplified and Traditional counterparts in columns swept
    /// from 70 to 238 px by 7 px, saved as PDF and read back. A line
    /// opened on the dot in 3 of 54 Korean and 3 of 46 Japanese breaks
    /// and in none of 53 Simplified and 50 Traditional Chinese ones;
    /// Korean sentences mixing Latin words (`연계 API 개발 · 엔지니어링`)
    /// opened lines on it too, where a rule holding it would have moved
    /// the break to a space without a dot. The probe is
    /// `testing/powerpoint-probes/middle-dot`. See [`Self::ends_line_on`]
    /// for the other end. CJK equality: each script is measured, and the
    /// lists differ because PowerPoint's do.
    #[must_use]
    pub fn opens_line_on(self, ch: char) -> bool {
        let chinese = |ch: char| {
            matches!(
                ch,
                '>' | '〙' | '〛' | 'ー' | 'ｰ' | '｡' | '､' | '･' | 'ヽ' | 'ヾ' | 'ゝ' | 'ゞ'
            ) || is_no_start_strict_only(ch)
        };
        match self {
            Self::Off => false,
            Self::Korean => ch == '·',
            Self::Japanese => matches!(ch, '>' | '〗' | '〙' | '〛' | '～' | '·'),
            Self::Chinese => chinese(ch),
            Self::TraditionalChinese => {
                chinese(ch) || matches!(ch, '〗' | '］' | '｝' | '～' | '々')
            }
        }
    }

    /// Whether a run in this language may end a line on `ch` although the
    /// union of the documented no-end sets holds it.
    ///
    /// Only the middle dot `·` (U+00B7): the Simplified Chinese set lists
    /// it at both ends, and the Korean, Japanese and Traditional Chinese
    /// sets do not list it as no-end. Measured as for
    /// [`Self::opens_line_on`]: a line ended on the dot in 51 of 54 Korean,
    /// 16 of 46 Japanese and 20 of 50 Traditional Chinese breaks of the
    /// spaced text, and in none of 53 Simplified Chinese ones. CJK
    /// equality: all four scripts measured, each answered from its own
    /// set.
    #[must_use]
    pub fn ends_line_on(self, ch: char) -> bool {
        match self {
            Self::Off | Self::Chinese => false,
            Self::Korean | Self::Japanese | Self::TraditionalChinese => ch == '·',
        }
    }

    /// Whether a run in this language never opens a line on `ch` touching
    /// the character before it, whatever that character is. Measured as
    /// for [`Self::opens_line_on`]: a `ja-JP` run took `語` down with the
    /// `%` after it, where the other scripts hold `%` only after a digit;
    /// across a space (`60 %`) it broke at the space.
    #[must_use]
    pub fn never_opens_line(self, ch: char) -> bool {
        self == Self::Japanese && ch == '%'
    }

    /// Whether a run in some East Asian language hangs `ch` past its
    /// column ([`Self::hangs`]): a closing mark that may stand past the
    /// end of a line PowerPoint otherwise fits in its box.
    #[must_use]
    pub fn hangs_in_some_language(ch: char) -> bool {
        [
            Self::Chinese,
            Self::TraditionalChinese,
            Self::Japanese,
            Self::Korean,
        ]
        .into_iter()
        .any(|breaking| breaking.hangs(ch))
    }

    /// Whether this is either Chinese.
    const fn is_chinese(self) -> bool {
        matches!(self, Self::Chinese | Self::TraditionalChinese)
    }

    /// Whether the kinsoku rules hold at a break, `in_split_word` when the
    /// break falls inside a word too wide for its column, which is split
    /// by character.
    const fn holds(self, in_split_word: bool) -> bool {
        match self {
            Self::Off => false,
            Self::Korean => !in_split_word,
            Self::Chinese | Self::TraditionalChinese | Self::Japanese => true,
        }
    }
}

/// Whether a line break between `before` and `after` is forbidden in a
/// run whose East Asian language is `language`, as a line is wrapped
/// between two characters that touch:
/// the deck's stated sets when they govern the run
/// ([`Kinsoku::stated_for`]); nothing where [`EastAsianBreaking`] holds
/// no rule at this break; the default tables otherwise
/// ([`forbids_break_for`]). `in_split_word` says whether the break
/// falls inside a word too wide for its column.
#[must_use]
pub fn forbids_break_in_run(
    before: char,
    after: char,
    rules: &Kinsoku,
    language: Option<&str>,
    in_split_word: bool,
) -> bool {
    if rules.stated_for(language).is_none()
        && !EastAsianBreaking::of_language(language).holds(in_split_word)
    {
        return false;
    }
    forbids_break_for(before, after, rules, language)
}

/// [`forbids_break_in_run`] for a break at a space between `before` and
/// `after`. A Korean run, which breaks between words, holds the rules
/// across the space as it holds them anywhere. The other runs hold only
/// the unconditional classes there: a unit sign after a digit and a
/// currency sign before one bind characters that touch, so a space
/// between the sign and the number frees the break.
///
/// Measured in PowerPoint 16.113 for Mac, 12 pt, columns swept from 0.9
/// to 2.85 in by 0.13 in: `ja-JP`, `zh-CN` and `zh-TW` runs ended a line
/// on the `₩` of `₩ 300`, and the Chinese runs opened a line on the `℃`
/// of `25 ℃` and on the `%` of `60 %`; a `ko-KR` run kept `25 ℃` and
/// `60 %` whole and ended a line on `₩` (which no Korean set names, see
/// [`forbids_break_for`]). CJK equality: the four scripts go through this
/// one rule, and where they differ it is the measured difference between
/// breaking by word and breaking by character.
#[must_use]
pub fn forbids_spaced_break_in_run(
    before: char,
    after: char,
    rules: &Kinsoku,
    language: Option<&str>,
    in_split_word: bool,
) -> bool {
    if EastAsianBreaking::of_language(language) == EastAsianBreaking::Korean {
        return forbids_break_in_run(before, after, rules, language, in_split_word);
    }
    if rules.stated_for(language).is_none()
        && !EastAsianBreaking::of_language(language).holds(in_split_word)
    {
        return false;
    }
    if let Some(sets) = rules.stated_for(language) {
        return sets.no_start_chars.contains(after) || sets.no_end_chars.contains(before);
    }
    forbids_unconditionally(before, after, rules, language)
}

/// Whether a line break between `before` and `after` is forbidden, in a
/// run naming no East Asian language: the deck's stated sets when it has
/// them, else the default tables. See [`forbids_break_for`].
#[must_use]
pub fn forbids_break(before: char, after: char, rules: &Kinsoku) -> bool {
    forbids_break_for(before, after, rules, None)
}

/// Whether a line break between `before` and `after` is forbidden in a
/// run whose East Asian language is `language`.
///
/// `before` is the last character of the line that would end and
/// `after` the first character of the line that would open. The deck's
/// stated sets decide when they govern `language`
/// ([`Kinsoku::stated_for`]), the default tables otherwise. Returns
/// `false` for every pair the rules do not name, so Latin word
/// boundaries are unaffected.
#[must_use]
pub fn forbids_break_for(
    before: char,
    after: char,
    rules: &Kinsoku,
    language: Option<&str>,
) -> bool {
    if let Some(sets) = rules.stated_for(language) {
        return sets.no_start_chars.contains(after) || sets.no_end_chars.contains(before);
    }
    if forbids_unconditionally(before, after, rules, language)
        || EastAsianBreaking::of_language(language).never_opens_line(after)
    {
        return true;
    }
    // A Chinese run opens a line on `℃` after a number: measured in
    // PowerPoint 16.113 for Mac, `zh-CN` and `zh-TW` runs set `２５` /
    // `℃也有` where `ja-JP` and `ko-KR` runs kept `５℃` together.
    let chinese = EastAsianBreaking::of_language(language).is_chinese();
    if is_no_start_after_digit(after) && is_digit(before) && !(chinese && after == '℃') {
        return true;
    }
    if !is_digit(after) {
        return false;
    }
    is_no_end_before_digit(before)
        || (before == '￦' && EastAsianBreaking::of_language(language) == EastAsianBreaking::Korean)
}

/// The default tables' classes that hold whatever the characters are
/// next to: the no-start and no-end sets at the deck's level.
fn forbids_unconditionally(
    before: char,
    after: char,
    rules: &Kinsoku,
    language: Option<&str>,
) -> bool {
    let breaking = EastAsianBreaking::of_language(language);
    let no_start = is_no_start(after)
        || (rules.level == KinsokuLevel::Strict && is_no_start_strict_only(after));
    (no_start && !breaking.opens_line_on(after))
        || (is_no_end(before) && !breaking.ends_line_on(before))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One sample of each CJK script, so every assertion below covers
    /// Hangul, Japanese, Simplified Chinese and Traditional Chinese.
    const SCRIPTS: [char; 4] = ['가', 'あ', '汉', '漢'];

    /// ECMA-376 Part 4's default kinsoku strings, character for
    /// character, as the module documentation cites them: for each
    /// language, the characters that may not start a line and the
    /// characters that may not end one.
    const DOCUMENTED: &[(&str, &str, &str, KinsokuLevel)] = &[
        (
            "Chinese (Simplified)",
            "!%),.:;>?]}¢¨°·ˇˉ―‖’”…‰′″›℃∶、。〃〉》」』】〕〗〞︶︺︾﹀﹄﹚﹜﹞！＂％＇），．：；？］｀｜｝～￠",
            "$([{£¥·‘“〈《「『【〔〖〝﹙﹛﹝＄（．［｛￡￥",
            KinsokuLevel::Standard,
        ),
        (
            "Chinese (Traditional)",
            "!),.:;?]}¢·–—’”•‥…‧′╴、。〉》」』】〕〞︰︱︳︴︶︸︺︼︾﹀﹂﹄﹏﹐﹑﹒﹔﹕﹖﹗﹚﹜﹞！），．：；？］｜｝､",
            "([{£¥‘“‵〈《「『【〔〝︵︷︹︻︽︿﹁﹃﹙﹛﹝（｛",
            KinsokuLevel::Standard,
        ),
        (
            "Japanese (Standard)",
            "!%),.:;?]}¢°’”‰′″℃、。々〉》」』】〕゛゜ゝゞ・ヽヾ！％），．：；？］｝｡｣､･ﾞﾟ￠",
            "$([\\{£¥‘“〈《「『【〔＄（［｛｢￡￥",
            KinsokuLevel::Standard,
        ),
        (
            "Japanese (Strict)",
            "!%),.:;?]}¢°’”‰′″℃、。々〉》」』】〕ぁぃぅぇぉっゃゅょゎ゛゜ゝゞァィゥェォッャュョヮヵヶ・ーヽヾ！％），．：；？］｝｡｣､･ｧｨｩｪｫｬｭｮｯｰﾞﾟ￠",
            "$([\\{£¥‘“〈《「『【〔＄（［｛｢￡￥",
            KinsokuLevel::Strict,
        ),
        (
            "Korean",
            "!%),.:;?]}¢°’”′″℃〉》」』】〕！％），．：；？］｝￠",
            "$([\\{£¥‘“〈《「『【〔＄（［｛￡￥￦",
            KinsokuLevel::Standard,
        ),
    ];

    /// Every character of every documented default set is held at its
    /// end of the line, apart from the departures the module
    /// documentation names: a unit or currency sign is held beside a
    /// digit, the Simplified Chinese no-end full stop is not held, and the
    /// Korean set's `￦` is held in a Korean run only.
    #[test]
    fn every_documented_default_is_held() {
        for (language, no_start, no_end, level) in DOCUMENTED {
            let rules = Kinsoku::level(*level);
            for after in no_start.chars() {
                let before = if is_no_start_after_digit(after) {
                    '5'
                } else {
                    '字'
                };
                assert!(
                    forbids_break(before, after, &rules),
                    "{language}: {after:?} (U+{:04X}) may not start a line",
                    u32::from(after)
                );
            }
            for before in no_end.chars() {
                if before == '．' {
                    continue;
                }
                if before == '￦' {
                    assert!(forbids_break_for(before, '5', &rules, Some("ko-KR")));
                    continue;
                }
                let after = if is_no_end_before_digit(before) {
                    '5'
                } else {
                    '字'
                };
                assert!(
                    forbids_break(before, after, &rules),
                    "{language}: {before:?} (U+{:04X}) may not end a line",
                    u32::from(before)
                );
            }
        }
    }

    #[test]
    fn closing_brackets_never_open_a_line() {
        // Korean, Japanese, Simplified Chinese, Traditional Chinese.
        for (before, after) in [('창', '」'), ('窓', '」'), ('窗', '）'), ('窗', '》')] {
            for level in [KinsokuLevel::Strict, KinsokuLevel::Standard] {
                assert!(
                    forbids_break(before, after, &Kinsoku::level(level)),
                    "{before}/{after}"
                );
            }
        }
    }

    #[test]
    fn opening_brackets_never_close_a_line() {
        for (before, after) in [('「', '선'), ('「', '選'), ('（', '选'), ('《', '選')] {
            for level in [KinsokuLevel::Strict, KinsokuLevel::Standard] {
                assert!(
                    forbids_break(before, after, &Kinsoku::level(level)),
                    "{before}/{after}"
                );
            }
        }
    }

    #[test]
    fn sentence_punctuation_never_opens_a_line() {
        for after in ['。', '、', '.', ',', '！', '？', '；', '：', '·', '…'] {
            for before in SCRIPTS {
                for level in [KinsokuLevel::Strict, KinsokuLevel::Standard] {
                    assert!(
                        forbids_break(before, after, &Kinsoku::level(level)),
                        "{before}/{after}"
                    );
                }
            }
        }
    }

    /// The middle dot is held at each end only where the run's language
    /// lists it there: both ends in Simplified Chinese, the start in
    /// Traditional Chinese, neither in Korean or Japanese (measured, see
    /// [`EastAsianBreaking::opens_line_on`]). CJK equality: the four
    /// scripts are asked the same two questions.
    #[test]
    fn a_middle_dot_is_held_where_its_language_lists_it() {
        let rules = Kinsoku::level(KinsokuLevel::Standard);
        // (language, a word character, may the dot open a line, may it end one)
        for (lang, word, opens, ends) in [
            ("ko-KR", '가', true, true),
            ("ja-JP", 'あ', true, true),
            ("zh-TW", '漢', false, true),
            ("zh-CN", '汉', false, false),
        ] {
            assert_eq!(
                !forbids_break_for(word, '·', &rules, Some(lang)),
                opens,
                "{lang}: may a line open on the middle dot"
            );
            assert_eq!(
                !forbids_break_for('·', word, &rules, Some(lang)),
                ends,
                "{lang}: may a line end on the middle dot"
            );
        }
        // The katakana middle dot is a different character and stays held.
        assert!(forbids_break_for('あ', '・', &rules, Some("ja-JP")));
    }

    #[test]
    fn repeat_marks_never_open_a_line_at_either_level() {
        for after in ['々', 'ゝ', 'ゞ', 'ヽ', 'ヾ'] {
            for level in [KinsokuLevel::Strict, KinsokuLevel::Standard] {
                assert!(
                    forbids_break('あ', after, &Kinsoku::level(level)),
                    "{after}"
                );
            }
        }
    }

    #[test]
    fn small_kana_hold_back_only_at_the_strict_level() {
        for after in ['っ', 'ゃ', 'ぁ', 'ッ', 'ャ', 'ヵ', 'ｬ', 'ー', 'ｰ'] {
            assert!(
                forbids_break('あ', after, &Kinsoku::level(KinsokuLevel::Strict)),
                "strict {after}"
            );
            assert!(
                !forbids_break('あ', after, &Kinsoku::level(KinsokuLevel::Standard)),
                "standard {after}"
            );
        }
    }

    #[test]
    fn the_level_changes_nothing_outside_the_kana() {
        // The characters the strict level adds occur in no Hangul or
        // Chinese text, so every pair of those scripts breaks the same
        // way at both levels.
        for before in SCRIPTS {
            for after in ['가', '나', '汉', '字', '漢', '文', 'あ', 'ア'] {
                assert_eq!(
                    forbids_break(before, after, &Kinsoku::level(KinsokuLevel::Strict)),
                    forbids_break(before, after, &Kinsoku::level(KinsokuLevel::Standard)),
                    "{before}/{after}"
                );
            }
        }
    }

    #[test]
    fn units_move_only_when_they_follow_a_number() {
        for level in [KinsokuLevel::Strict, KinsokuLevel::Standard] {
            assert!(forbids_break('5', '%', &Kinsoku::level(level)));
            assert!(forbids_break('５', '％', &Kinsoku::level(level)));
            assert!(forbids_break('0', '℃', &Kinsoku::level(level)));
            assert!(!forbids_break('율', '%', &Kinsoku::level(level)));
        }
    }

    #[test]
    fn a_space_frees_a_sign_from_its_number_except_in_korean() {
        // Measured in PowerPoint 16.113 for Mac: `ja-JP`, `zh-CN` and
        // `zh-TW` runs broke `₩ 300` and `25 ℃` at the space; a `ko-KR`
        // run kept `25 ℃` and `60 %` and broke `₩ 300`.
        let rules = Kinsoku::level(KinsokuLevel::Strict);
        for lang in ["ja-JP", "zh-CN", "zh-TW"] {
            assert!(!forbids_spaced_break_in_run(
                '5',
                '℃',
                &rules,
                Some(lang),
                false
            ));
            assert!(!forbids_spaced_break_in_run(
                '0',
                '%',
                &rules,
                Some(lang),
                false
            ));
            assert!(!forbids_spaced_break_in_run(
                '￦',
                '3',
                &rules,
                Some(lang),
                false
            ));
            // An unconditional class still holds across the space.
            assert!(forbids_spaced_break_in_run(
                '字',
                '」',
                &rules,
                Some(lang),
                false
            ));
        }
        assert!(forbids_spaced_break_in_run(
            '5',
            '℃',
            &rules,
            Some("ko-KR"),
            false
        ));
        assert!(forbids_spaced_break_in_run(
            '0',
            '%',
            &rules,
            Some("ko-KR"),
            false
        ));
        assert!(!forbids_spaced_break_in_run(
            '₩',
            '3',
            &rules,
            Some("ko-KR"),
            false
        ));
    }

    #[test]
    fn a_chinese_run_lets_a_degree_sign_open_a_line() {
        let rules = Kinsoku::level(KinsokuLevel::Strict);
        for lang in ["zh-CN", "zh-TW"] {
            assert!(!forbids_break_for('５', '℃', &rules, Some(lang)), "{lang}");
            assert!(forbids_break_for('５', '％', &rules, Some(lang)), "{lang}");
        }
        for lang in ["ja-JP", "ko-KR"] {
            assert!(forbids_break_for('５', '℃', &rules, Some(lang)), "{lang}");
        }
    }

    #[test]
    fn currency_holds_only_when_a_number_follows() {
        for level in [KinsokuLevel::Strict, KinsokuLevel::Standard] {
            assert!(forbids_break('$', '5', &Kinsoku::level(level)));
            assert!(!forbids_break('￦', '１', &Kinsoku::level(level)));
            assert!(forbids_break_for(
                '￦',
                '１',
                &Kinsoku::level(level),
                Some("ko-KR")
            ));
            assert!(forbids_break('#', '3', &Kinsoku::level(level)));
            // The halfwidth won sign is in no documented set; measured in
            // PowerPoint, a `ko-KR` run ended a line on the `₩` of `₩ 300`.
            assert!(!forbids_break('₩', '3', &Kinsoku::level(level)));
            assert!(!forbids_break('$', '가', &Kinsoku::level(level)));
        }
    }

    #[test]
    fn ordinary_pairs_break_freely() {
        for (before, after) in [('a', 'b'), ('가', '나'), ('漢', '字'), (' ', '가')] {
            for level in [KinsokuLevel::Strict, KinsokuLevel::Standard] {
                assert!(
                    !forbids_break(before, after, &Kinsoku::level(level)),
                    "{before}/{after}"
                );
            }
        }
    }

    #[test]
    fn the_default_level_is_the_schema_default() {
        assert_eq!(KinsokuLevel::default(), KinsokuLevel::Strict);
        assert_eq!(KinsokuLevel::from_strict(true), KinsokuLevel::Strict);
        assert_eq!(KinsokuLevel::from_strict(false), KinsokuLevel::Standard);
    }
}

#[cfg(test)]
mod stated_sets {
    use super::*;

    /// One sample of each CJK script, so every assertion covers Hangul,
    /// Japanese, Simplified Chinese and Traditional Chinese.
    const SCRIPTS: [char; 4] = ['가', 'あ', '汉', '漢'];

    fn sets(no_start: &str, no_end: &str) -> Kinsoku {
        Kinsoku::of(
            KinsokuLevel::Strict,
            Some(KinsokuSets {
                lang: None,
                no_start_chars: no_start.to_owned(),
                no_end_chars: no_end.to_owned(),
            }),
        )
    }

    #[test]
    fn a_deck_that_states_no_sets_wraps_on_the_default_tables() {
        let defaults = Kinsoku::level(KinsokuLevel::Strict);
        assert!(defaults.stated().is_none());
        for script in SCRIPTS {
            assert!(forbids_break(script, '」', &defaults), "{script}");
            assert!(forbids_break('「', script, &defaults), "{script}");
        }
    }

    #[test]
    fn a_stated_no_start_set_closes_a_line_the_defaults_would_open() {
        // `★` is in no default table, so only the deck's own set can
        // forbid it, and it must do so for every script alike.
        let rules = sets("★", "");
        for script in SCRIPTS {
            assert!(forbids_break(script, '★', &rules), "{script}");
        }
    }

    #[test]
    fn a_stated_no_end_set_forbids_the_character_it_names() {
        let rules = sets("", "☆");
        for script in SCRIPTS {
            assert!(forbids_break('☆', script, &rules), "{script}");
        }
    }

    #[test]
    fn a_stated_set_replaces_the_defaults_rather_than_adding_to_them() {
        // `」` is in every default no-start table. A deck that states a
        // set without it has asked for a line to be allowed to open
        // there, and gets it, in all four scripts.
        let rules = sets("★", "☆");
        for script in SCRIPTS {
            assert!(!forbids_break(script, '」', &rules), "{script}");
            assert!(!forbids_break('「', script, &rules), "{script}");
        }
        // The conditional default classes go with them.
        assert!(!forbids_break('5', '%', &rules));
        assert!(!forbids_break('$', '5', &rules));
    }

    #[test]
    fn a_stated_set_that_names_the_defaults_wraps_as_the_defaults_do() {
        let rules = sets("」）』", "「（『");
        for script in SCRIPTS {
            assert!(forbids_break(script, '」', &rules), "{script}");
            assert!(forbids_break('「', script, &rules), "{script}");
            assert!(!forbids_break(script, script, &rules), "{script}");
        }
    }

    #[test]
    fn a_stated_set_leaves_latin_word_boundaries_alone() {
        let rules = sets("★", "☆");
        assert!(!forbids_break('a', 'b', &rules));
        assert!(!forbids_break(' ', 'w', &rules));
    }

    /// One language tag per script, in the order of `SCRIPTS`.
    const LANGUAGES: [&str; 4] = ["ko-KR", "ja-JP", "zh-CN", "zh-TW"];

    fn sets_for(lang: &str) -> Kinsoku {
        Kinsoku::of(
            KinsokuLevel::Strict,
            Some(KinsokuSets {
                lang: Some(lang.to_owned()),
                no_start_chars: "★".to_owned(),
                no_end_chars: String::new(),
            }),
        )
    }

    #[test]
    fn a_stated_set_governs_the_language_it_names_and_no_other() {
        // `★` is in no default table, so a forbidden break here is the
        // deck's own set speaking. For each of the four languages the
        // set stated for it holds in a run of that language and not in
        // a run of any of the other three, which keep the defaults.
        for (i, stated_lang) in LANGUAGES.iter().enumerate() {
            let rules = sets_for(stated_lang);
            for (j, run_lang) in LANGUAGES.iter().enumerate() {
                let held = forbids_break_for(SCRIPTS[j], '★', &rules, Some(run_lang));
                assert_eq!(held, i == j, "stated for {stated_lang}, run in {run_lang}");
            }
        }
    }

    #[test]
    fn a_stated_set_for_a_language_leaves_the_defaults_to_the_others() {
        // The other languages do not lose their default tables to a set
        // stated for one of them: `」` still may not open a line there.
        for stated_lang in LANGUAGES {
            let rules = sets_for(stated_lang);
            for (script, run_lang) in SCRIPTS.iter().zip(LANGUAGES) {
                if run_lang == stated_lang {
                    continue;
                }
                assert!(
                    forbids_break_for(*script, '」', &rules, Some(run_lang)),
                    "stated for {stated_lang}: the defaults left {run_lang}"
                );
            }
        }
    }

    #[test]
    fn a_language_is_read_the_same_whichever_tag_spells_it() {
        // `zh-Hant` and `zh-TW` are one language, `zh-CN` another; `ko`
        // and `ko-KR` are one.
        let traditional = sets_for("zh-TW");
        assert!(forbids_break_for('漢', '★', &traditional, Some("zh-Hant")));
        assert!(!forbids_break_for('汉', '★', &traditional, Some("zh-CN")));
        let korean = sets_for("ko");
        assert!(forbids_break_for('가', '★', &korean, Some("ko-KR")));
    }

    #[test]
    fn a_set_with_no_language_and_a_run_with_none_take_the_deck_s_sets() {
        let unnamed = sets("★", "");
        for (script, run_lang) in SCRIPTS.iter().zip(LANGUAGES) {
            assert!(
                forbids_break_for(*script, '★', &unnamed, Some(run_lang)),
                "{run_lang}"
            );
        }
        let japanese = sets_for("ja-JP");
        for script in SCRIPTS {
            assert!(forbids_break_for(script, '★', &japanese, None), "{script}");
            assert!(forbids_break(script, '★', &japanese), "{script}");
        }
        // A tag naming no CJK script narrows nothing either.
        let latin = sets_for("en-US");
        for (script, run_lang) in SCRIPTS.iter().zip(LANGUAGES) {
            assert!(
                forbids_break_for(*script, '★', &latin, Some(run_lang)),
                "{run_lang}"
            );
        }
    }

    /// `altLang` first, as the `vertical-text` fixture measured in
    /// PowerPoint shows: its `ko-KR` runs with `altLang` `ja-JP` break
    /// their kana by character.
    #[test]
    fn the_east_asian_language_of_a_run_comes_from_alt_lang_then_lang() {
        assert_eq!(east_asian_language(Some("ja-JP"), None), Some("ja-JP"));
        assert_eq!(
            east_asian_language(Some("en-US"), Some("ko-KR")),
            Some("ko-KR")
        );
        assert_eq!(
            east_asian_language(Some("zh-TW"), Some("ja-JP")),
            Some("ja-JP")
        );
        assert_eq!(
            east_asian_language(Some("ko-KR"), Some("en-US")),
            Some("ko-KR")
        );
        assert_eq!(east_asian_language(Some("en-US"), Some("fr-FR")), None);
        assert_eq!(east_asian_language(None, None), None);
    }
}
