use super::*;

/// macOS answers one East Asian list for each of the four scripts
/// alike, picked by letterform, Leelawadee UI for Thai whatever the
/// letterform, and nothing for the other complex scripts; the other
/// platforms answer nothing.
#[test]
fn the_glyph_link_lists_follow_the_script_and_the_platform() {
    let sans = ["Malgun Gothic", "MS Gothic", "Microsoft JhengHei"];
    let serif = ["Batang", "MS Mincho"];
    for script in [
        Script::Korean,
        Script::Japanese,
        Script::SimplifiedChinese,
        Script::TraditionalChinese,
        Script::SharedCjk,
    ] {
        assert_eq!(
            get_glyph_link_fonts(CjkPlatform::MacOs, GlyphLinkStyle::Sans, script),
            sans
        );
        assert_eq!(
            get_glyph_link_fonts(CjkPlatform::MacOs, GlyphLinkStyle::Serif, script),
            serif
        );
    }
    for style in [GlyphLinkStyle::Sans, GlyphLinkStyle::Serif] {
        assert_eq!(
            get_glyph_link_fonts(CjkPlatform::MacOs, style, Script::Thai),
            ["Leelawadee UI"]
        );
        for script in [
            Script::Devanagari,
            Script::Hebrew,
            Script::Arabic,
            Script::Latin,
            Script::Pua,
        ] {
            assert_eq!(
                get_glyph_link_fonts(CjkPlatform::MacOs, style, script),
                [] as [&str; 0]
            );
        }
        for platform in [CjkPlatform::Windows, CjkPlatform::Linux, CjkPlatform::Other] {
            for script in [Script::Korean, Script::Thai] {
                assert_eq!(
                    get_glyph_link_fonts(platform, style, script),
                    [] as [&str; 0]
                );
            }
        }
    }
}

// -- Unified chain: Windows-native first, then macOS, then Linux -------

#[test]
fn unified_japanese_sans_starts_with_yu_gothic() {
    let chain = get_cjk_fallback_fonts(CjkPlatform::MacOs, "Noto Sans JP");
    assert_eq!(chain.first(), Some(&"Yu Gothic"));
    assert!(chain.contains(&"Hiragino Sans"));
    assert!(chain.contains(&"Source Han Sans JP"));
    assert!(chain.contains(&"Noto Sans CJK JP"));
}

#[test]
fn unified_japanese_mincho_starts_with_yu_mincho() {
    let chain = get_cjk_fallback_fonts(CjkPlatform::MacOs, "Noto Serif JP");
    assert_eq!(chain.first(), Some(&"Yu Mincho"));
    assert!(chain.contains(&"Hiragino Mincho ProN"));
    assert!(chain.contains(&"Source Han Serif JP"));
}

#[test]
fn unified_korean_sans_contains_native_for_every_platform() {
    let chain = get_cjk_fallback_fonts(CjkPlatform::MacOs, "Noto Sans KR");
    assert_eq!(chain.first(), Some(&"Pretendard"));
    assert!(chain.contains(&"Apple SD Gothic Neo"));
    assert!(chain.contains(&"NanumGothic"));
}

#[test]
fn unified_korean_serif_contains_native_for_every_platform() {
    let chain = get_cjk_fallback_fonts(CjkPlatform::MacOs, "Noto Serif KR");
    assert_eq!(chain.first(), Some(&"Batang"));
    assert!(chain.contains(&"AppleMyungjo"));
    assert!(chain.contains(&"Source Han Serif KR"));
}

#[test]
fn unified_korean_pptx_authored_includes_malgun_and_apple() {
    // PPTX-authored "맑은 고딕" - must include both Windows-native
    // (Malgun Gothic, the original PPT font) and macOS-native
    // (Apple SD Gothic Neo) so the deck renders identically on
    // either host. Office on macOS also installs Malgun Gothic, in
    // which case the WebView prefers it and matches PowerPoint.
    let chain = get_cjk_fallback_fonts(CjkPlatform::MacOs, "맑은 고딕");
    assert!(chain.contains(&"Malgun Gothic"));
    assert!(chain.contains(&"Apple SD Gothic Neo"));
}

#[test]
fn unified_chinese_simplified_starts_with_microsoft_yahei() {
    let chain = get_cjk_fallback_fonts(CjkPlatform::MacOs, "Noto Sans SC");
    assert_eq!(chain.first(), Some(&"Microsoft YaHei"));
    assert!(chain.contains(&"PingFang SC"));
    assert!(chain.contains(&"Source Han Sans SC"));
}

#[test]
fn unified_chinese_traditional_starts_with_microsoft_jhenghei() {
    let chain = get_cjk_fallback_fonts(CjkPlatform::MacOs, "Noto Sans TC");
    assert_eq!(chain.first(), Some(&"Microsoft JhengHei"));
    assert!(chain.contains(&"PingFang TC"));
    assert!(chain.contains(&"Source Han Sans TC"));
}

#[test]
fn unified_chain_is_deduplicated() {
    // `Apple SD Gothic Neo` appears in BOTH the macOS chain (as a
    // direct preinstalled fallback) and the Linux community OSS
    // section (via the cross-OS Pretendard / NanumGothic chain).
    // The unifier dedups so each name appears at most once.
    let chain = get_cjk_fallback_fonts(CjkPlatform::MacOs, "Noto Sans KR");
    let occurrences = chain
        .iter()
        .filter(|f| **f == "Apple SD Gothic Neo")
        .count();
    assert_eq!(occurrences, 1, "duplicate entries leak through unifier");
}

#[test]
fn unified_chain_ignores_platform_argument() {
    for (a, b) in [
        (CjkPlatform::MacOs, CjkPlatform::Windows),
        (CjkPlatform::MacOs, CjkPlatform::Linux),
        (CjkPlatform::Windows, CjkPlatform::Linux),
        (CjkPlatform::MacOs, CjkPlatform::Other),
    ] {
        assert_eq!(
            get_cjk_fallback_fonts(a, "Noto Sans JP"),
            get_cjk_fallback_fonts(b, "Noto Sans JP"),
        );
    }
}

// -- Common edge cases --------------------------------------------------

#[test]
fn unknown_mapping_returns_empty() {
    assert!(
        get_cjk_fallback_fonts(CjkPlatform::MacOs, "Unknown Font").is_empty(),
        "no entries should match an unknown family name"
    );
}

#[test]
fn other_platform_still_returns_unified_chain() {
    // `CjkPlatform::Other` no longer short-circuits to empty - // the unifier ignores `platform` entirely.
    let chain = get_cjk_fallback_fonts(CjkPlatform::Other, "Noto Sans JP");
    assert!(!chain.is_empty());
    assert!(chain.contains(&"Yu Gothic"));
}

// -- CJK Script Equality structural assertion --------------------------

#[test]
fn cjk_equality_every_platform_covers_every_script() {
    // Each platform must have at least one entry for each of the
    // four CJK scripts × two styles = 8 cells. This is the
    // structural guarantee of the project's CJK Script Equality
    // rule applied to the fallback chain.
    for platform in [CjkPlatform::MacOs, CjkPlatform::Windows, CjkPlatform::Linux] {
        for cell in [
            "Noto Sans JP",
            "Noto Serif JP",
            "Noto Sans KR",
            "Noto Serif KR",
            "Noto Sans SC",
            "Noto Serif SC",
            "Noto Sans TC",
            "Noto Serif TC",
        ] {
            assert!(
                !get_cjk_fallback_fonts(platform, cell).is_empty(),
                "{platform:?} / {cell} chain is empty",
            );
        }
    }
}

/// Every Indic and Thai family a PowerPoint theme declares an entry
/// for answers a chain on every platform, and the chain leads with a
/// face that carries the script rather than a Latin default. A
/// family with no entry sent every character to a Latin face's
/// `.notdef`, which is what the corpus's Devanagari and Thai decks
/// drew until these entries existed.
#[test]
fn the_themes_indic_and_thai_families_reach_a_face_on_every_platform() {
    for (family, macos_first, linux_first) in [
        ("Mangal", "Devanagari Sangam MN", "Noto Sans Devanagari"),
        ("Nirmala UI", "Devanagari Sangam MN", "Noto Sans Devanagari"),
        ("Angsana New", "Thonburi", "Noto Sans Thai"),
        ("Leelawadee UI", "Thonburi", "Noto Sans Thai"),
        ("Vrinda", "Bangla Sangam MN", "Noto Sans Bengali"),
        ("Shruti", "Gujarati Sangam MN", "Noto Sans Gujarati"),
        ("Latha", "Tamil Sangam MN", "Noto Sans Tamil"),
        ("Gautami", "Telugu Sangam MN", "Noto Sans Telugu"),
        ("Tunga", "Kannada Sangam MN", "Noto Sans Kannada"),
        ("Kartika", "Malayalam Sangam MN", "Noto Sans Malayalam"),
        ("Raavi", "Gurmukhi Sangam MN", "Noto Sans Gurmukhi"),
    ] {
        let chain = get_cjk_fallback_fonts(CjkPlatform::MacOs, family);
        assert!(
            chain.contains(&macos_first) && chain.contains(&linux_first),
            "{family}: {chain:?}"
        );
        // The Windows siblings come first in the unified order, then
        // the macOS face before any Linux one.
        let mac = chain.iter().position(|f| *f == macos_first).unwrap();
        let lin = chain.iter().position(|f| *f == linux_first).unwrap();
        assert!(
            mac < lin,
            "{family}: macOS {mac} before Linux {lin} in {chain:?}"
        );
    }
}
