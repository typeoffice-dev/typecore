use super::*;

/// ASCII marks following a complex-script part are drawn with it, and
/// so are those opening the text before one, each a part of its own;
/// spaces keep Latin, and after a Latin or an East Asian part the
/// marks keep it too.
#[test]
fn neutral_marks_join_the_complex_part_they_follow() {
    let scripts = |text: &str| -> Vec<(String, Script)> {
        split_by_script(text)
            .into_iter()
            .map(|part| (part.text, part.script))
            .collect()
    };
    let one = |text: &str, script: Script| vec![(text.to_owned(), script)];
    let devanagari = Script::Devanagari;
    assert_eq!(
        scripts("हिन्दी, मराठी"),
        vec![
            ("हिन्दी".to_owned(), devanagari),
            (",".to_owned(), devanagari),
            (" ".to_owned(), Script::Latin),
            ("मराठी".to_owned(), devanagari)
        ]
    );
    assert_eq!(
        scripts("שלום."),
        vec![
            ("שלום".to_owned(), Script::Hebrew),
            (".".to_owned(), Script::Hebrew)
        ]
    );
    assert_eq!(
        scripts("مرحبا_بالعالم"),
        vec![
            ("مرحبا".to_owned(), Script::Arabic),
            ("_".to_owned(), Script::Arabic),
            ("بالعالم".to_owned(), Script::Arabic)
        ]
    );
    assert_eq!(
        scripts("\"שלום"),
        vec![
            ("\"".to_owned(), Script::Hebrew),
            ("שלום".to_owned(), Script::Hebrew)
        ]
    );
    assert_eq!(
        scripts("ไทย ไทย"),
        vec![
            ("ไทย".to_owned(), Script::Thai),
            (" ".to_owned(), Script::Latin),
            ("ไทย".to_owned(), Script::Thai)
        ]
    );
    assert_eq!(scripts("a, b"), one("a, b", Script::Latin));
    assert_eq!(
        scripts("abc. אבג"),
        vec![
            ("abc. ".to_owned(), Script::Latin),
            ("אבג".to_owned(), Script::Hebrew)
        ]
    );
    assert_eq!(
        scripts("한글, 한글"),
        vec![
            ("한글".to_owned(), Script::Korean),
            (", ".to_owned(), Script::Latin),
            ("한글".to_owned(), Script::Korean)
        ]
    );
}

fn approx_eq(actual: f64, expected: f64, places: i32) {
    let tolerance = 10f64.powi(-places) * 5.0;
    assert!(
        (actual - expected).abs() < tolerance,
        "expected {expected}, got {actual} (tolerance={tolerance})"
    );
}

// -- measure_text_width: heuristic ----------------------------------------

#[test]
fn empty_string_zero_width() {
    assert_eq!(measure_text_width("", 18.0, false, None, None), 0.0);
}

#[test]
fn ascii_heuristic() {
    // 'H','e','o' = normal(0.6), 'l','l' = narrow(0.3)
    // (3*0.6 + 2*0.3) * 18 * 96/72 = 2.4 * 24 = 57.6
    let w = measure_text_width("Hello", 18.0, false, None, None);
    approx_eq(w, 57.6, 1);
}

#[test]
fn cjk_heuristic() {
    let w = measure_text_width("漢字", 18.0, false, None, None);
    approx_eq(w, 2.0 * WIDE_RATIO * 18.0 * PX_PER_PT, 1);
}

#[test]
fn mixed_heuristic() {
    let w = measure_text_width("A漢", 18.0, false, None, None);
    // 1 normal Latin (0.6) + 1 CJK (WIDE_RATIO 0.95).
    approx_eq(w, (NORMAL_RATIO + WIDE_RATIO) * 18.0 * PX_PER_PT, 1);
}

#[test]
fn bold_widens_latin_only() {
    let normal = measure_text_width("Test", 18.0, false, None, None);
    let bold = measure_text_width("Test", 18.0, true, None, None);
    approx_eq(bold, normal * 1.05, 1);
}

#[test]
fn bold_does_not_widen_cjk() {
    let normal = measure_text_width("漢字", 18.0, false, None, None);
    let bold = measure_text_width("漢字", 18.0, true, None, None);
    approx_eq(bold, normal, 5);
}

#[test]
fn bold_mixed_only_latin_widens() {
    let latin = measure_text_width("A", 18.0, false, None, None);
    let cjk = measure_text_width("漢", 18.0, false, None, None);
    let mixed_bold = measure_text_width("A漢", 18.0, true, None, None);
    approx_eq(mixed_bold, latin * 1.05 + cjk, 1);
}

#[test]
fn space_is_narrow() {
    let w = measure_text_width(" ", 18.0, false, None, None);
    approx_eq(w, 0.3 * 18.0 * PX_PER_PT, 1);
}

#[test]
fn hiragana_is_wide() {
    let w = measure_text_width("あ", 18.0, false, None, None);
    approx_eq(w, WIDE_RATIO * 18.0 * PX_PER_PT, 1);
}

#[test]
fn katakana_is_wide() {
    let w = measure_text_width("ア", 18.0, false, None, None);
    approx_eq(w, WIDE_RATIO * 18.0 * PX_PER_PT, 1);
}

#[test]
fn proportional_to_font_size() {
    let w12 = measure_text_width("A", 12.0, false, None, None);
    let w24 = measure_text_width("A", 24.0, false, None, None);
    approx_eq(w24, w12 * 2.0, 1);
}

// -- measure_text_width: with metrics -------------------------------------

#[test]
fn calibri_metrics_for_a() {
    // Carlito: A=1185, unitsPerEm=2048
    let w = measure_text_width("A", 18.0, false, Some("Calibri"), None);
    let expected = 1185.0 / 2048.0 * 18.0 * PX_PER_PT;
    approx_eq(w, expected, 1);
}

#[test]
fn metrics_differs_from_heuristic() {
    // Carlito A=1185/2048 vs heuristic normal ratio 0.6: at fontSize 18
    // the difference is ~0.5px, so a strictly greater check would tip
    // on rounding; 0.4 is the conservative threshold that still
    // proves divergence.
    let metrics = measure_text_width("A", 18.0, false, Some("Calibri"), None);
    let heuristic = measure_text_width("A", 18.0, false, None, None);
    assert!(
        (metrics - heuristic).abs() > 0.4,
        "metrics={metrics} heuristic={heuristic}"
    );
}

#[test]
fn unknown_font_falls_back_to_heuristic() {
    let with_unknown = measure_text_width("A", 18.0, false, Some("UnknownFont"), None);
    let pure_heuristic = measure_text_width("A", 18.0, false, None, None);
    approx_eq(with_unknown, pure_heuristic, 5);
}

#[test]
fn null_font_falls_back_to_heuristic() {
    let with_none = measure_text_width("A", 18.0, false, None, None);
    let pure_heuristic = measure_text_width("A", 18.0, false, None, None);
    approx_eq(with_none, pure_heuristic, 5);
}

#[test]
fn arial_metrics_for_a() {
    // LiberationSans: A=1366, unitsPerEm=2048
    let w = measure_text_width("A", 18.0, false, Some("Arial"), None);
    let expected = 1366.0 / 2048.0 * 18.0 * PX_PER_PT;
    approx_eq(w, expected, 1);
}

#[test]
fn cjk_uses_cjk_width() {
    // Carlito: cjkWidth=2048 / unitsPerEm=2048 → 1.0 * fontSizePx
    let w = measure_text_width("漢", 18.0, false, Some("Calibri"), None);
    let expected = 18.0 * PX_PER_PT;
    approx_eq(w, expected, 1);
}

#[test]
fn bold_applies_factor_to_metrics() {
    let normal = measure_text_width("Test", 18.0, false, Some("Calibri"), None);
    let bold = measure_text_width("Test", 18.0, true, Some("Calibri"), None);
    approx_eq(bold, normal * 1.05, 1);
}

#[test]
fn metrics_sum_for_hello() {
    // Carlito: H=1276, e=1019, l=470, l=470, o=1080 → 4315/2048
    let w = measure_text_width("Hello", 18.0, false, Some("Calibri"), None);
    let expected = f64::from(1276 + 1019 + 470 + 470 + 1080) / 2048.0 * 18.0 * PX_PER_PT;
    approx_eq(w, expected, 1);
}

#[test]
fn missing_char_uses_default_width() {
    // U+0100 (Ā) is not in Carlito's 200-entry table → uses defaultWidth=991.
    let w = measure_text_width("\u{0100}", 18.0, false, Some("Calibri"), None);
    let expected = 991.0 / 2048.0 * 18.0 * PX_PER_PT;
    approx_eq(w, expected, 1);
}

// -- measure_text_width: ea fallback --------------------------------------

#[test]
fn ea_metrics_for_cjk_in_mixed_run() {
    // NotoSansJP: cjkWidth=1000 / unitsPerEm=1000 = 1.0 * fontSize
    let w = measure_text_width("漢", 18.0, false, Some("Calibri"), Some("Noto Sans JP"));
    let expected = 18.0 * PX_PER_PT;
    approx_eq(w, expected, 1);
}

#[test]
fn latin_uses_latin_metrics_with_ea_set() {
    // A → Calibri (Carlito), even when EA font is also given.
    let w = measure_text_width("A", 18.0, false, Some("Calibri"), Some("Noto Sans JP"));
    let expected = 1185.0 / 2048.0 * 18.0 * PX_PER_PT;
    approx_eq(w, expected, 1);
}

#[test]
fn mixed_uses_per_character_metrics() {
    let w = measure_text_width("A漢", 18.0, false, Some("Calibri"), Some("Noto Sans JP"));
    let latin = 1185.0 / 2048.0 * 18.0 * PX_PER_PT;
    let cjk = 1.0 * 18.0 * PX_PER_PT;
    approx_eq(w, latin + cjk, 1);
}

#[test]
fn null_ea_uses_latin_for_cjk() {
    // Carlito cjkWidth=2048 / unitsPerEm=2048 = 1.0 * fontSize.
    let w = measure_text_width("漢", 18.0, false, Some("Calibri"), None);
    let expected = 18.0 * PX_PER_PT;
    approx_eq(w, expected, 1);
}

// -- get_line_height_ratio ------------------------------------------------

#[test]
fn line_height_calibri() {
    // Carlito: (1950 + 550) / 2048
    let r = get_line_height_ratio(Some("Calibri"), None);
    approx_eq(r, (1950.0 + 550.0) / 2048.0, 5);
}

#[test]
fn line_height_arial() {
    // LiberationSans: (1854 + 434) / 2048
    let r = get_line_height_ratio(Some("Arial"), None);
    approx_eq(r, (1854.0 + 434.0) / 2048.0, 5);
}

#[test]
fn line_height_uses_ea_when_primary_missing() {
    // NotoSansJP: (1160 + 288) / 1000
    let r = get_line_height_ratio(None, Some("Meiryo"));
    approx_eq(r, (1160.0 + 288.0) / 1000.0, 5);
}

#[test]
fn line_height_prefers_primary_over_ea() {
    let r = get_line_height_ratio(Some("Calibri"), Some("Meiryo"));
    approx_eq(r, (1950.0 + 550.0) / 2048.0, 5);
}

#[test]
fn line_height_unknown_returns_default() {
    assert_eq!(
        get_line_height_ratio(Some("UnknownFont"), None),
        DEFAULT_LINE_HEIGHT_RATIO
    );
}

#[test]
fn line_height_both_none_returns_default() {
    assert_eq!(get_line_height_ratio(None, None), DEFAULT_LINE_HEIGHT_RATIO);
}

// -- get_ascender_ratio ---------------------------------------------------

/// The table's faces divide the 1.2 em single line as the measurer
/// holding the face divides it: Calibri (win 1950 and 550) at 0.936,
/// Arial (1854 and 434) at 0.9724.
#[test]
fn ascender_calibri() {
    let r = get_ascender_ratio(Some("Calibri"), None);
    approx_eq(r, 1.2 * 1950.0 / 2500.0, 5);
}

#[test]
fn ascender_arial() {
    let r = get_ascender_ratio(Some("Arial"), None);
    approx_eq(r, 1.2 * 1854.0 / 2288.0, 5);
}

#[test]
fn ascender_uses_ea_when_primary_missing() {
    let r = get_ascender_ratio(None, Some("Meiryo"));
    approx_eq(r, 1.2 * 1160.0 / 1448.0, 5);
}

/// CJK equality: a family of each of the four CJK scripts (Jpan, Hang,
/// Hans, Hant) takes the same share of its single line.
#[test]
fn ascender_is_the_same_share_for_every_cjk_script() {
    for family in [
        "Noto Sans JP",
        "Noto Sans KR",
        "Noto Sans SC",
        "Noto Sans TC",
    ] {
        approx_eq(
            get_ascender_ratio(None, Some(family)),
            1.2 * 1160.0 / 1448.0,
            5,
        );
    }
}

#[test]
fn ascender_prefers_primary_over_ea() {
    let r = get_ascender_ratio(Some("Calibri"), Some("Meiryo"));
    approx_eq(r, 1.2 * 1950.0 / 2500.0, 5);
}

#[test]
fn ascender_unknown_returns_default() {
    assert_eq!(
        get_ascender_ratio(Some("UnknownFont"), None),
        DEFAULT_ASCENDER_RATIO
    );
}

#[test]
fn ascender_both_none_returns_default() {
    assert_eq!(get_ascender_ratio(None, None), DEFAULT_ASCENDER_RATIO);
}

#[test]
fn ascender_smaller_than_line_height() {
    let asc = get_ascender_ratio(Some("Calibri"), None);
    let lh = get_line_height_ratio(Some("Calibri"), None);
    assert!(asc < lh, "ascender {asc} < line_height {lh}");
}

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
/// classifier's Han range starts above the punctuation and the
/// kana blocks are untouched.
#[test]
fn the_shared_block_does_not_reach_its_neighbours() {
    assert_eq!(classify_script(0x2FFF), Script::Latin);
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

// -- split_by_script -------------------------------------------------------

#[test]
fn split_empty_returns_empty() {
    assert!(split_by_script("").is_empty());
}

#[test]
fn split_pure_latin() {
    let parts = split_by_script("hello");
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].script, Script::Latin);
    assert_eq!(parts[0].text, "hello");
}

#[test]
fn split_pure_korean() {
    let parts = split_by_script("한국어");
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].script, Script::Korean);
}

#[test]
fn split_pure_japanese() {
    let parts = split_by_script("あいう");
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].script, Script::Japanese);
}

#[test]
fn split_mixed_latin_korean() {
    let parts = split_by_script("Hello 한국");
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].script, Script::Latin);
    assert_eq!(parts[0].text, "Hello ");
    assert_eq!(parts[1].script, Script::Korean);
    assert_eq!(parts[1].text, "한국");
}

#[test]
fn split_mixed_three_scripts() {
    let parts = split_by_script("Hi 한 あ");
    // "Hi " Latin, "한" Korean, " " Latin, "あ" Japanese
    assert!(parts.len() >= 3);
    assert_eq!(parts[0].script, Script::Latin);
    assert_eq!(parts[0].text, "Hi ");
    assert_eq!(parts[1].script, Script::Korean);
}

// -- T5: is_halfwidth_cjk_codepoint / is_pua / is_complex ------------------

#[test]
fn halfwidth_katakana_is_halfwidth() {
    assert!(is_halfwidth_cjk_codepoint(0xFF61));
    assert!(is_halfwidth_cjk_codepoint(0xFF9F));
    assert!(is_halfwidth_cjk_codepoint(0xFF70)); // ｰ mid range
}

#[test]
fn halfwidth_hangul_is_halfwidth() {
    assert!(is_halfwidth_cjk_codepoint(0xFFA0));
    assert!(is_halfwidth_cjk_codepoint(0xFFDC));
}

#[test]
fn full_width_katakana_is_not_halfwidth() {
    assert!(!is_halfwidth_cjk_codepoint('ア' as u32)); // U+30A2
}

#[test]
fn latin_is_not_halfwidth() {
    assert!(!is_halfwidth_cjk_codepoint('A' as u32));
}

#[test]
fn pua_e000_is_pua() {
    assert!(is_pua_codepoint(0xE000));
    assert!(is_pua_codepoint(0xEFFF));
    assert!(is_pua_codepoint(0xF000));
    assert!(is_pua_codepoint(0xF8FF));
}

#[test]
fn latin_is_not_pua() {
    assert!(!is_pua_codepoint('A' as u32));
    assert!(!is_pua_codepoint(0x3000));
}

#[test]
fn arabic_is_complex_script() {
    assert!(is_complex_script_codepoint(0x0600));
    assert!(is_complex_script_codepoint(0x06FF));
}

#[test]
fn hebrew_is_complex_script() {
    assert!(is_complex_script_codepoint(0x0590));
    assert!(is_complex_script_codepoint(0x05FF));
}

#[test]
fn thai_is_complex_script() {
    assert!(is_complex_script_codepoint(0x0E00));
    assert!(is_complex_script_codepoint(0x0E7F));
}

#[test]
fn latin_is_not_complex_script() {
    assert!(!is_complex_script_codepoint('A' as u32));
    assert!(!is_complex_script_codepoint('z' as u32));
}

#[test]
fn halfwidth_cjk_uses_halfwidth_ratio() {
    let hw = measure_text_width("\u{FF61}", 18.0, false, None, None);
    approx_eq(hw, HALFWIDTH_RATIO * 18.0 * PX_PER_PT, 1);
}

// -- is_cjk_codepoint -----------------------------------------------------

#[test]
fn is_cjk_for_unified_ideographs() {
    // 漢 = U+6F22
    assert!(is_cjk_codepoint(0x6F22));
    // 字 = U+5B57
    assert!(is_cjk_codepoint(0x5B57));
}

#[test]
fn is_cjk_for_hiragana() {
    // あ = U+3042
    assert!(is_cjk_codepoint(0x3042));
}

#[test]
fn is_cjk_for_katakana() {
    // ア = U+30A2
    assert!(is_cjk_codepoint(0x30A2));
}

#[test]
fn is_cjk_for_hangul_syllables() {
    // 한 = U+D55C
    assert!(is_cjk_codepoint(0xD55C));
    // 글 = U+AE00
    assert!(is_cjk_codepoint(0xAE00));
}

#[test]
fn is_cjk_for_full_width_latin() {
    // Ｐ = U+FF30
    assert!(is_cjk_codepoint(0xFF30));
}

#[test]
fn is_cjk_false_for_latin() {
    assert!(!is_cjk_codepoint('A' as u32));
    assert!(!is_cjk_codepoint(' ' as u32));
    assert!(!is_cjk_codepoint('!' as u32));
}

/// The complex scripts a theme declares an entry for, and the Symbol
/// range, are their own segments rather than Latin.
#[test]
fn complex_scripts_and_the_symbol_range_classify_as_their_own() {
    assert_eq!(classify_script(0x0639), Script::Arabic);
    assert_eq!(classify_script(0xFE8D), Script::Arabic);
    assert_eq!(classify_script(0x05D0), Script::Hebrew);
    assert_eq!(classify_script(0x0E01), Script::Thai);
    assert_eq!(classify_script(0x0915), Script::Devanagari);
    assert_eq!(classify_script(0x0995), Script::Bengali);
    assert_eq!(classify_script(0x0B95), Script::Tamil);
    assert_eq!(classify_script(0xF0FC), Script::Symbol);
    assert_eq!(classify_script(0x0041), Script::Latin);
    assert_eq!(
        classify_script(0x03B1),
        Script::Latin,
        "Greek is carried by <a:latin>"
    );
    assert_eq!(
        classify_script(0x0416),
        Script::Latin,
        "Cyrillic is carried by <a:latin>"
    );
    for script in [
        Script::Arabic,
        Script::Hebrew,
        Script::Thai,
        Script::Devanagari,
    ] {
        assert!(script.is_complex());
        assert!(!script.is_ea());
    }
    assert!(!Script::Symbol.is_complex());
    assert_eq!(Script::Symbol.code(), None);
    assert_eq!(Script::Arabic.code(), Some("Arab"));
    let parts = split_by_script("ab \u{0639}\u{0631} cd");
    assert_eq!(
        parts.iter().map(|p| p.script).collect::<Vec<_>>(),
        vec![Script::Latin, Script::Arabic, Script::Latin]
    );
}
