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
    // run kept `25 ℃` and `60 %` and broke `₩ 300`. In 16.114 a `ja-JP`
    // run kept `60 %` and the other signs of its list with the word before.
    let rules = Kinsoku::level(KinsokuLevel::Strict);
    for lang in ["ja-JP", "zh-CN", "zh-TW"] {
        assert_eq!(
            forbids_spaced_break_in_run('5', '℃', &rules, Some(lang), false),
            lang == "ja-JP",
            "{lang}: 25 ℃"
        );
        assert_eq!(
            forbids_spaced_break_in_run('0', '%', &rules, Some(lang), false),
            lang == "ja-JP",
            "{lang}: 60 %"
        );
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
fn a_chinese_run_lets_a_degree_or_percent_sign_open_a_line() {
    let rules = Kinsoku::level(KinsokuLevel::Strict);
    for lang in ["zh-CN", "zh-TW"] {
        assert!(!forbids_break_for('５', '℃', &rules, Some(lang)), "{lang}");
        assert!(!forbids_break_for('５', '％', &rules, Some(lang)), "{lang}");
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

/// Measured in PowerPoint 16.114 for Mac (`east-asian-slot` probe, `hangul`, `spaced` and
/// `korean` decks): in a Korean run the vertical and small forms, `¢ ‰ ′ ″ ℉`, the ellipsis
/// and dashes, `ー` and `々` open a line, and the opening vertical and small forms, `〖 〘 〚 〝 ‵ #
/// ₩ £ ¥` end one.
#[test]
fn a_korean_line_opens_and_ends_on_what_its_lists_leave_out() {
    let rules = Kinsoku::level(KinsokuLevel::Strict);
    let ko = Some("ko-KR");
    for after in
        "︰︱︳︴︶︸︺︼︾﹀﹂﹄﹏﹐﹑﹒﹔﹕﹖﹗﹚﹜﹞¢‰′″℉…‥⋯‧•–—―‖ー々ぁっ・｡､∶＞›〙〛｣".chars()
    {
        assert!(
            !forbids_break_for('바', after, &rules, ko),
            "a line opens on {after}"
        );
    }
    for before in "︵︷︹︻︽︿﹁﹃﹙﹛﹝〖〘〚｢〝‵#＃₩£¥₽₹¢".chars() {
        assert!(
            !forbids_break_for(before, '사', &rules, ko),
            "a line ends on {before}"
        );
    }
}

#[test]
fn a_korean_line_keeps_off_its_start_and_end_what_its_lists_hold() {
    let rules = Kinsoku::level(KinsokuLevel::Strict);
    let ko = Some("ko-KR");
    // The unit signs hold with a Hangul word before them as they do after a number.
    for after in ">°℃￠%％)]}.,!?;:」』）］！？：；、。，．’”".chars() {
        assert!(
            forbids_break_for('바', after, &rules, ko),
            "a line keeps off {after}"
        );
    }
    // The currency signs hold whether a number follows or not.
    for before in "([{〈《【〔｛‘“「『（［\\€￦$＄￡￥".chars() {
        for after in ['사', '3'] {
            assert!(
                forbids_break_for(before, after, &rules, ko),
                "a line keeps off ending on {before} before {after}"
            );
        }
    }
}

/// CJK equality for the same characters: the closing vertical and small forms open a line
/// in `ko-KR`, `ja-JP` and `zh-CN` runs and are held in `zh-TW` ones; `° ℃ % ％` are held by
/// `ko-KR` and `ja-JP` and opened on by `zh-CN` and `zh-TW`.
#[test]
fn the_korean_lists_differ_from_the_other_scripts_where_powerpoint_differs() {
    let rules = Kinsoku::level(KinsokuLevel::Strict);
    for (lang, before, closing_forms_held, units_held) in [
        ("ko-KR", '바', false, true),
        ("ja-JP", '日', false, true),
        ("zh-CN", '日', false, false),
        ("zh-TW", '日', true, false),
    ] {
        assert_eq!(
            forbids_break_for(before, '﹐', &rules, Some(lang)),
            closing_forms_held,
            "{lang}: ﹐"
        );
        for unit in ['°', '℃', '％'] {
            assert_eq!(
                forbids_break_for(before, unit, &rules, Some(lang)),
                units_held,
                "{lang}: {unit}"
            );
        }
    }
}

/// Measured in PowerPoint 16.114 for Mac with Hangul, ideographs, digits and Latin letters
/// around the mark (`east-asian-slot` probe, `hangul`, `spaced` and `glued` decks), where the
/// earlier decks held no `…`, `．`, `［` or `＄`.
#[test]
fn some_marks_are_held_by_one_chinese_or_japanese_run_and_not_by_another() {
    let rules = Kinsoku::level(KinsokuLevel::Strict);
    // A line opens on the ellipsis in a Japanese run and keeps off it in the Chinese ones.
    assert!(!forbids_break_for('日', '…', &rules, Some("ja-JP")));
    assert!(forbids_break_for('日', '…', &rules, Some("zh-CN")));
    assert!(forbids_break_for('漢', '…', &rules, Some("zh-TW")));
    // A Simplified Chinese line does not end on the fullwidth full stop.
    assert!(forbids_break_for('．', '日', &rules, Some("zh-CN")));
    assert!(!forbids_break_for('．', '日', &rules, Some("zh-TW")));
    assert!(!forbids_break_for('．', '日', &rules, Some("ja-JP")));
    // A Traditional Chinese line ends on the fullwidth left square bracket.
    assert!(!forbids_break_for('［', '漢', &rules, Some("zh-TW")));
    assert!(forbids_break_for('［', '汉', &rules, Some("zh-CN")));
    assert!(forbids_break_for('［', 'あ', &rules, Some("ja-JP")));
    // A Chinese line ends on the fullwidth dollar sign before a number and keeps the number
    // with `$` and with the yen and pound signs.
    for lang in ["zh-CN", "zh-TW"] {
        assert!(!forbids_break_for('＄', '5', &rules, Some(lang)), "{lang}");
        assert!(forbids_break_for('$', '5', &rules, Some(lang)), "{lang}");
        assert!(forbids_break_for('￥', '5', &rules, Some(lang)), "{lang}");
    }
    assert!(forbids_break_for('＄', '5', &rules, Some("ja-JP")));
}

/// Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/line-breaks`,
/// `broken-words`): `가가가–가가가` and `日日日—日日日` in a column of three characters.
#[test]
fn a_japanese_line_opens_on_a_dash() {
    let rules = Kinsoku::level(KinsokuLevel::Strict);
    for dash in ['–', '—'] {
        for word in ['가', '日'] {
            assert!(
                !forbids_break_for(word, dash, &rules, Some("ja-JP")),
                "{word}{dash}"
            );
        }
    }
}
