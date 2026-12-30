use super::*;
use typecore_units::float::det_powi;

mod classification;
mod codepoints;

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
    let tolerance = det_powi(10.0, -places) * 5.0;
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
fn what_draws_nothing_has_no_width() {
    // Arial's table and Noto Sans JP's hold the advance of a hyphen for
    // the soft one.
    for family in [None, Some("Arial"), Some("Noto Sans JP")] {
        let width = |text: &str| measure_text_width(text, 18.0, false, family, None);
        assert_eq!(width("\u{ad}"), 0.0, "{family:?}");
        assert_eq!(width("co\u{ad}op\u{200b}er"), width("cooper"), "{family:?}");
    }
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
