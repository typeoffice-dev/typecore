//! Script classification, shared marks and halfwidth blocks.

use super::*;

// -- Script enum / classify_script ----------------------------------------

#[test]
fn script_enum_has_six_variants() {
    // Compile-time proof that all six variants exist.
    let variants = [
        Script::Latin,
        Script::Korean,
        Script::Japanese,
        Script::SimplifiedChinese,
        Script::TraditionalChinese,
        Script::Pua,
    ];
    assert_eq!(variants.len(), 6);
}

#[test]
fn classify_latin_ascii() {
    assert_eq!(classify_script('A' as u32), Script::Latin);
    assert_eq!(classify_script('z' as u32), Script::Latin);
    assert_eq!(classify_script(' ' as u32), Script::Latin);
}

#[test]
fn classify_hangul_syllables_as_korean() {
    assert_eq!(classify_script('한' as u32), Script::Korean);
    assert_eq!(classify_script('글' as u32), Script::Korean);
    assert_eq!(classify_script(0xAC00), Script::Korean);
    assert_eq!(classify_script(0xD7A3), Script::Korean);
}

#[test]
fn classify_hangul_jamo_as_korean() {
    assert_eq!(classify_script(0x1100), Script::Korean);
    assert_eq!(classify_script(0x11FF), Script::Korean);
}

#[test]
fn classify_hiragana_as_japanese() {
    assert_eq!(classify_script('あ' as u32), Script::Japanese);
    assert_eq!(classify_script(0x3040), Script::Japanese);
    assert_eq!(classify_script(0x309F), Script::Japanese);
}

#[test]
fn classify_katakana_as_japanese() {
    assert_eq!(classify_script('ア' as u32), Script::Japanese);
    assert_eq!(classify_script(0x30A0), Script::Japanese);
    assert_eq!(classify_script(0x30FF), Script::Japanese);
}

#[test]
fn classify_cjk_unified_as_simplified_chinese() {
    // CJK ideographs outside Hiragana/Katakana/Hangul default to Hans.
    assert_eq!(classify_script('日' as u32), Script::SimplifiedChinese);
    assert_eq!(classify_script('中' as u32), Script::SimplifiedChinese);
}

#[test]
fn classify_pua_general() {
    assert_eq!(classify_script(0xE000), Script::Pua);
    assert_eq!(classify_script(0xEFFF), Script::Pua);
    assert_eq!(classify_script(0xF100), Script::Pua);
    assert_eq!(classify_script(0xF8FF), Script::Pua);
}

#[test]
fn classify_sym_pua_as_its_own_segment() {
    // U+F000–F0FF is the Symbol / Wingdings range: a segment of its
    // own, so the run's `<a:sym>` face leads it.
    assert_eq!(classify_script(0xF000), Script::Symbol);
    assert_eq!(classify_script(0xF0FF), Script::Symbol);
    assert!(!Script::Symbol.is_ea());
}

#[test]
fn script_is_ea() {
    assert!(!Script::Latin.is_ea());
    assert!(Script::Korean.is_ea());
    assert!(Script::Japanese.is_ea());
    assert!(Script::SimplifiedChinese.is_ea());
    assert!(Script::TraditionalChinese.is_ea());
    assert!(Script::Pua.is_ea());
}

// -- shared CJK punctuation ------------------------------------------------

/// Every mark of CJK Symbols and Punctuation, and the halfwidth
/// forms of the same marks, reads as shared: Korean, Japanese,
/// Simplified and Traditional Chinese all write them.
#[test]
fn classify_cjk_punctuation_as_shared() {
    for code in [
        0x3000, // ideographic space
        0x3001, // 、
        0x3002, // 。
        0x3005, // 々
        0x300C, // 「
        0x300D, // 」
        0x301C, // 〜
        0x303F, // the block's last codepoint
    ] {
        assert_eq!(
            classify_script(code),
            Script::SharedCjk,
            "U+{code:04X} belongs to no one CJK script"
        );
    }
    for code in 0xFF61..=0xFF65_u32 {
        assert_eq!(
            classify_script(code),
            Script::SharedCjk,
            "U+{code:04X} is the halfwidth form of a shared mark"
        );
    }
}

/// The marks around the block keep the scripts they had: the
/// classifier's Han range starts above the punctuation, the kana
/// blocks are untouched, and the ideographic description characters
/// below it are shared symbols of their own ([`EAST_ASIAN_SYMBOLS`]).
#[test]
fn the_shared_block_does_not_reach_its_neighbours() {
    assert_eq!(classify_script(0x2FFF), Script::SharedCjk);
    assert_eq!(classify_script(0x3040), Script::Japanese);
    assert_eq!(classify_script(0x4E00), Script::SimplifiedChinese);
    assert_eq!(classify_script(0xFF60), Script::SimplifiedChinese);
}

/// `<a:ea>` draws a shared mark, and no script's theme entry claims
/// it: naming one would draw a Korean line's full stop from a
/// Chinese face.
#[test]
fn shared_cjk_takes_the_east_asian_slot_and_no_script_entry() {
    assert!(Script::SharedCjk.is_ea());
    assert!(!Script::SharedCjk.is_complex());
    assert_eq!(Script::SharedCjk.code(), None);
}

/// The four CJK scripts, equally: a mark following text of each one
/// stays inside that text's segment instead of opening a segment of
/// its own. Traditional Chinese is reached through
/// `ScriptFontContext::fallback_for_run`, since no Unicode range
/// separates it from Simplified; the test for it sits beside that
/// function.
#[test]
fn a_shared_mark_joins_the_east_asian_segment_it_follows() {
    for (text, script) in [
        ("한국어。", Script::Korean),
        ("かなカナ、", Script::Japanese),
        ("中文。", Script::SimplifiedChinese),
        ("漢字「", Script::SimplifiedChinese),
    ] {
        let parts = split_by_script(text);
        assert_eq!(parts.len(), 1, "{text}: {parts:?}");
        assert_eq!(parts[0].script, script, "{text}");
        assert_eq!(parts[0].text, text, "{text}");
    }
}

/// A mark that opens the text joins the segment that follows it,
/// for each of the three scripts a codepoint identifies.
#[test]
fn a_shared_mark_opening_the_text_joins_what_follows() {
    for (text, script) in [
        ("「한국어」", Script::Korean),
        ("「かな」", Script::Japanese),
        ("「中文」", Script::SimplifiedChinese),
    ] {
        let parts = split_by_script(text);
        assert_eq!(parts.len(), 1, "{text}: {parts:?}");
        assert_eq!(parts[0].script, script, "{text}");
        assert_eq!(parts[0].text, text, "{text}");
    }
}

/// The boundary that used to fall at the mark now falls past it, so
/// the kana and the full stop are shaped together and the Han that
/// follows leads its own segment.
#[test]
fn the_segment_boundary_moves_off_the_mark() {
    let parts = split_by_script("日本語のテキスト、漢字。");
    let shape: Vec<(&str, Script)> = parts.iter().map(|p| (p.text.as_str(), p.script)).collect();
    assert_eq!(
        shape,
        vec![
            ("日本語", Script::SimplifiedChinese),
            ("のテキスト、", Script::Japanese),
            ("漢字。", Script::SimplifiedChinese),
        ]
    );
}

/// A mark with no East Asian neighbour keeps a segment of its own:
/// between Latin words, and as the whole of the text. `<a:ea>`
/// draws it there too, so it never lands in the Latin face.
#[test]
fn a_shared_mark_with_no_east_asian_neighbour_stands_alone() {
    let alone = split_by_script("。");
    assert_eq!(alone.len(), 1);
    assert_eq!(alone[0].script, Script::SharedCjk);
    assert_eq!(alone[0].text, "。");

    let between = split_by_script("Hello。World");
    let shape: Vec<(&str, Script)> = between
        .iter()
        .map(|p| (p.text.as_str(), p.script))
        .collect();
    assert_eq!(
        shape,
        vec![
            ("Hello", Script::Latin),
            ("。", Script::SharedCjk),
            ("World", Script::Latin),
        ]
    );
}

/// A mark between a Latin word and East Asian text joins the East
/// Asian side, which is the side that writes it.
#[test]
fn a_shared_mark_before_east_asian_text_joins_it() {
    for (text, tail, script) in [
        ("Hello、한국어", "、한국어", Script::Korean),
        ("Hello、かな", "、かな", Script::Japanese),
        ("Hello、中文", "、中文", Script::SimplifiedChinese),
    ] {
        let parts = split_by_script(text);
        assert_eq!(parts.len(), 2, "{text}: {parts:?}");
        assert_eq!(parts[0].text, "Hello", "{text}");
        assert_eq!(parts[1].script, script, "{text}");
        assert_eq!(parts[1].text, tail, "{text}");
    }
}

/// Halfwidth Katakana is Japanese: it writes the same syllabary at
/// half the em-square, with the prolonged sound mark and the two
/// voiced marks, and no other script writes it.
#[test]
fn classify_halfwidth_katakana_as_japanese() {
    for code in 0xFF66..=0xFF9F_u32 {
        assert_eq!(
            classify_script(code),
            Script::Japanese,
            "U+{code:04X} is halfwidth katakana"
        );
    }
    assert_eq!(classify_script('ｦ' as u32), Script::Japanese);
    assert_eq!(classify_script('ﾝ' as u32), Script::Japanese);
    assert_eq!(classify_script('ﾞ' as u32), Script::Japanese);
}

/// The Halfwidth and Fullwidth Forms block, read across, treats no
/// CJK script better than another: the fullwidth Latin and symbols
/// go where shared Han goes, the marks all four scripts write are
/// shared, halfwidth Katakana is Japanese and halfwidth Hangul is
/// Korean. Every codepoint from U+FF01 to U+FFDC is covered by one
/// of the four answers and none falls through to Latin.
#[test]
fn the_halfwidth_and_fullwidth_block_is_read_across() {
    for code in 0xFF01..=0xFFDC_u32 {
        let want = match code {
            0xFF01..=0xFF60 => Script::SimplifiedChinese,
            0xFF61..=0xFF65 => Script::SharedCjk,
            0xFF66..=0xFF9F => Script::Japanese,
            _ => Script::Korean,
        };
        assert_eq!(
            classify_script(code),
            want,
            "U+{code:04X} falls outside the block's four answers"
        );
    }
}

/// A halfwidth katakana word sits in one segment with the marks
/// around it, and the segment is Japanese.
#[test]
fn a_halfwidth_katakana_word_is_one_japanese_segment() {
    let parts = split_by_script("｢ｶﾀｶﾅ｣");
    assert_eq!(parts.len(), 1, "{parts:?}");
    assert_eq!(parts[0].script, Script::Japanese);
    assert_eq!(parts[0].text, "｢ｶﾀｶﾅ｣");
}

/// Splitting is a regrouping and never a rewrite: the parts joined
/// end to end are the input, character for character.
///
/// The shared-mark rule holds a mark back until the segment it
/// joins is known, so it is the one rule here that can lose a
/// character or move one, and a loss shows downstream as a smaller
/// render rather than as an error. This is the check that tells a
/// shrunk output apart from a dropped one.
#[test]
fn the_parts_joined_end_to_end_are_the_input() {
    for text in [
        "",
        " ",
        "。",
        "、。「」",
        "Hello",
        "한글 세로쓰기「日本語」、縦書き。ページー Latin 12",
        "。한국어",
        "한국어。",
        "。Hello",
        "Hello。",
        "Hello、World",
        "「한국어」「日本語」「中文」",
        "｢ｶﾀｶﾅ｣ 12",
        "\u{3000}\u{3000}",
        "a\u{F0FC}b",
        "\u{E000}。\u{E000}",
        "\u{0639}\u{0631}。\u{0639}",
        "日本語のテキスト、漢字。",
        "가나다。カタカナ、汉字「繁體」",
    ] {
        let joined: String = split_by_script(text)
            .iter()
            .map(|p| p.text.as_str())
            .collect();
        assert_eq!(joined, text, "split_by_script rewrote {text:?}");
        assert!(
            split_by_script(text).iter().all(|p| !p.text.is_empty()),
            "empty part in {text:?}"
        );
    }
}

/// The halfwidth marks behave as the full-width ones do.
#[test]
fn a_halfwidth_shared_mark_joins_its_segment_too() {
    let parts = split_by_script("かな｡");
    assert_eq!(parts.len(), 1, "{parts:?}");
    assert_eq!(parts[0].script, Script::Japanese);
    assert_eq!(parts[0].text, "かな｡");
}
