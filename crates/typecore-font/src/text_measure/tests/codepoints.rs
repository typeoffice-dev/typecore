//! Splitting a string by script and the code point predicates.

use super::*;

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
