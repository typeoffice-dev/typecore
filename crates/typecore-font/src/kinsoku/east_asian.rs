//! The East Asian language of a run and the breaking it takes.

use super::*;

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

/// The closing vertical and small forms the Chinese no-start sets list: the
/// vertical brackets, colon and dashes, the wavy low line and the small
/// punctuation. A `zh-TW` run holds them back; `ja-JP` and `zh-CN` runs open
/// a line on them ([`EastAsianBreaking::opens_line_on`]).
pub(super) const VERTICAL_CLOSING: &str = "︰︱︳︴︶︸︺︼︾﹀﹂﹄﹏﹐﹑﹒﹔﹕﹖﹗﹚﹜﹞";

/// The opening vertical and small brackets the Chinese no-end sets list. A
/// `zh-TW` run holds them; `ja-JP` and `zh-CN` runs end a line on them
/// ([`EastAsianBreaking::ends_line_on`]).
pub(super) const VERTICAL_OPENING: &str = "︵︷︹︻︽︿﹁﹃﹙﹛﹝";

/// The characters besides the hanging marks ([`EastAsianBreaking::hangs`]) that a Korean run
/// keeps from opening a line, at the break between two words.
pub(super) const KOREAN_NO_START: &str = ">°℃￠%％";

/// The characters a Korean run keeps from ending a line, at the break between two words: the
/// opening brackets, the opening quotes, the currency signs and the backslash.
pub(super) const KOREAN_NO_END: &str = "([{〈《【〔｛‘“「『（［\\€￦$＄￡￥";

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
    /// Measured in PowerPoint 16.114 for Mac between ideographs (`日日日日`,
    /// the mark, `日日日日`, Noto Sans CJK JP at 20 pt, in a column 1 pt wider
    /// than the text before the mark; `testing/powerpoint-probes/east-asian-slot`,
    /// `kinsoku`), the mark opened the second line:
    ///
    /// - `ja-JP`: the closing vertical and small forms the Chinese sets list
    ///   ([`VERTICAL_CLOSING`]) and `¢`;
    /// - `zh-CN`: those forms, `¢ ￠ ′ ″`;
    /// - `zh-TW`: `¢ ￠ ″`. A `zh-TW` run held every one of those forms and
    ///   `′` back.
    ///
    /// The dashes `–` and `—` open a line in a `ja-JP` run: measured in
    /// PowerPoint 16.114 for Mac, Arial at 14 pt, `가가가–가가가` and
    /// `日日日—日日日` in a column that holds the three characters and not the
    /// dash (`testing/powerpoint-probes/line-breaks`, `broken-words`).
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
    /// `SlideGlance/slideglance:testing/powerpoint-probes/middle-dot`. See [`Self::ends_line_on`]
    /// for the other end. CJK equality: each script is measured, and the
    /// lists differ because PowerPoint's do.
    #[must_use]
    pub fn opens_line_on(self, ch: char) -> bool {
        let chinese = |ch: char| {
            matches!(
                ch,
                '>' | '〙'
                    | '〛'
                    | 'ー'
                    | 'ｰ'
                    | '｡'
                    | '､'
                    | '･'
                    | 'ヽ'
                    | 'ヾ'
                    | 'ゝ'
                    | 'ゞ'
                    | '¢'
                    | '￠'
                    | '″'
            ) || is_no_start_strict_only(ch)
        };
        match self {
            Self::Off => false,
            Self::Korean => !Self::korean_keeps_off_start(ch),
            Self::Japanese => {
                matches!(
                    ch,
                    '>' | '〗' | '〙' | '〛' | '～' | '·' | '¢' | '…' | '–' | '—'
                ) || VERTICAL_CLOSING.contains(ch)
            }
            Self::Chinese => chinese(ch) || ch == '′' || VERTICAL_CLOSING.contains(ch),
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
    ///
    /// The opening vertical and small forms the Chinese sets list
    /// ([`VERTICAL_OPENING`]) ended a line between ideographs in `ja-JP` and
    /// `zh-CN` runs and not in `zh-TW` ones, measured as the closing forms
    /// were for [`Self::opens_line_on`].
    #[must_use]
    pub fn ends_line_on(self, ch: char) -> bool {
        match self {
            Self::Off => false,
            Self::Chinese => VERTICAL_OPENING.contains(ch),
            Self::Japanese => ch == '·' || VERTICAL_OPENING.contains(ch),
            Self::Korean => !Self::korean_keeps_off_end(ch),
            Self::TraditionalChinese => matches!(ch, '·' | '［'),
        }
    }

    /// Whether a run in this language never opens a line on `ch` touching
    /// the character before it, whatever that character is. Measured as
    /// for [`Self::opens_line_on`]: a `ja-JP` run took `語` down with the
    /// `%` after it, where the other scripts hold `%` only after a digit;
    /// across a space (`60 %`) it broke at the space. PowerPoint 16.114 for
    /// Mac took the ideograph before `° ℃ ％ ‰` down with it in a `ja-JP` run
    /// and opened the line on each in `zh-CN` and `zh-TW` runs
    /// (`testing/powerpoint-probes/east-asian-slot`, `kinsoku`; `℉` opened it
    /// in all three).
    #[must_use]
    pub fn never_opens_line(self, ch: char) -> bool {
        self == Self::Japanese && matches!(ch, '%' | '％' | '‰' | '°' | '℃')
    }

    /// Whether a run in this language never ends a line on `ch` touching the
    /// character after it. PowerPoint 16.114 for Mac took `$ ＄ ￡ ￥` down
    /// with the ideograph after them in a `ja-JP` run and ended the line on
    /// each in `zh-CN` and `zh-TW` runs; `£` and `¥` ended it in all three
    /// (`testing/powerpoint-probes/east-asian-slot`, `kinsoku`).
    #[must_use]
    pub fn never_ends_line(self, ch: char) -> bool {
        self == Self::Japanese && matches!(ch, '$' | '＄' | '￡' | '￥')
    }

    /// Whether a Korean run keeps `ch` from opening a line: the marks it hangs past the column
    /// ([`Self::hangs`]) and [`KOREAN_NO_START`].
    ///
    /// A Korean run breaks between words, so the rule reads the last character of the word that
    /// ends the line and the first of the word that opens the next; every other character a
    /// kinsoku table names opened a line.
    ///
    /// Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/east-asian-slot`,
    /// `hangul`, `spaced` and `korean`; Arial Unicode MS at 20 pt, `가나다 라마바 ` then the
    /// mark and ` 사아 자차`, in a column 1 pt wider than the text before the mark and in one 1
    /// pt wider than the text through it; the mark also read after ideographs, digits and
    /// Latin letters with the same result). The mark opened the second line, with no word
    /// taken down with it, for the vertical, compatibility and small forms
    /// ([`VERTICAL_CLOSING`] and the rest), `¢ ‰ ′ ″ ℉`, `… ‥ ⋯ ‧ •`, the dashes `– — ―`,
    /// `‖ ｜ ～ ╴`, `ー ｰ` and the small kana, `ゝ ゞ ヽ ヾ 々 〻 〳 〴 〵 〃`, `゛ ゜ ﾞ ﾟ`,
    /// `¨ ˇ ˉ`, `・ ･ ｡ ､ ∶`, `＞ › 〙 〛 ｣ 〞 ＂ ＇ ｀`. The word before it came down with it for
    /// `> ° ℃ ￠ % ％`, and the closing marks of [`Self::hangs`] hung past the column.
    ///
    /// CJK equality, read for the same characters between ideographs (the `kinsoku` deck): the
    /// closing vertical and small forms open a line in `ko-KR`, `ja-JP` and `zh-CN` runs and
    /// are held in `zh-TW` ones, and so for the opening forms at a line's end; `¢` opens a line
    /// in all four; `′ ″ ￠` are held by `ja-JP`, opened on by `zh-CN`, and `ko-KR` opens on
    /// `′ ″` and holds `￠`, `zh-TW` holds `′` and opens on `″ ￠`; `° ℃ % ％` are held by
    /// `ko-KR` and `ja-JP` and opened on by `zh-CN` and `zh-TW`; `‰` is held by `ja-JP` only.
    #[must_use]
    pub fn korean_keeps_off_start(ch: char) -> bool {
        Self::Korean.hangs(ch) || KOREAN_NO_START.contains(ch)
    }

    /// Whether a Korean run keeps `ch` from ending a line ([`KOREAN_NO_END`]); measured as
    /// [`Self::korean_keeps_off_start`] was. The word after it came down with `( [ { 〈 《 【
    /// 〔 ｛ ‘ “ 「 『 （ ［ \ € ￦ $ ＄ ￡ ￥`, with a number after it or not; the line ended on
    /// `〖 〘 〚 ｢ 〝 ‵ # ＃ ₩ £ ¥ ₽ ₹ ¢`.
    #[must_use]
    pub fn korean_keeps_off_end(ch: char) -> bool {
        KOREAN_NO_END.contains(ch)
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
    pub(super) const fn is_chinese(self) -> bool {
        matches!(self, Self::Chinese | Self::TraditionalChinese)
    }

    /// Whether the kinsoku rules hold at a break, `in_split_word` when the
    /// break falls inside a word too wide for its column, which is split
    /// by character.
    pub(super) const fn holds(self, in_split_word: bool) -> bool {
        match self {
            Self::Off => false,
            Self::Korean => !in_split_word,
            Self::Chinese | Self::TraditionalChinese | Self::Japanese => true,
        }
    }
}
