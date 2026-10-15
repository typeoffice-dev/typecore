use super::*;

fn empty_mapping() -> FontMapping {
    FontMapping::new()
}

/// The default order reproduces the chain as it was before the
/// order existed, on a run that reaches all six steps: `Calibri`
/// (mapped to Carlito, metrics fallback Carlito, sibling Karla),
/// `Yu Gothic` (a platform CJK chain), the macOS Latin defaults
/// and a theme `Hang` entry with its own chain. The expected list
/// is the chain built by the function before this order was
/// added, on the same input.
#[test]
fn the_default_order_is_the_chain_as_it_was() {
    let mut major = std::collections::BTreeMap::new();
    major.insert(String::from("Hang"), String::from("맑은 고딕"));
    let script_fonts = ScriptFontContext::new(major, std::collections::BTreeMap::new());
    let mapping = crate::mapping::default_font_mapping();
    let fonts = [Some("Calibri"), Some("Yu Gothic")];
    let expected = [
        "Calibri",
        "Carlito",
        "Karla",
        "Yu Gothic",
        "Yu Gothic UI",
        "Yu Gothic Medium",
        "Meiryo",
        "MS Gothic",
        "Hiragino Sans",
        "Hiragino Kaku Gothic ProN",
        "Hiragino Kaku Gothic Pro",
        "Noto Sans CJK JP",
        "Source Han Sans JP",
        "IPAGothic",
        "Noto Sans JP",
        "IPAexGothic",
        "Helvetica Neue",
        "Helvetica",
        "Arial",
        "맑은 고딕",
        "Malgun Gothic",
        "MalgunGothic",
        "Dotum",
        "Gulim",
        "Apple SD Gothic Neo",
        "AppleSDGothicNeo",
        "AppleGothic",
        "Noto Sans CJK KR",
        "Source Han Sans KR",
        "NanumGothic",
        "Noto Sans KR",
        "Pretendard",
        "Pretendard Variable",
        "NanumBarunGothic",
    ];
    let plain = build_font_family_chain(&fonts, &mapping, CjkPlatform::MacOs, &script_fonts);
    assert_eq!(
        plain, expected,
        "the four-argument form is the chain as it was"
    );
    let explicit = build_font_family_candidates_with(
        &fonts,
        FontChain::new(&mapping, CjkPlatform::MacOs).with_order(&ChainOrder::DEFAULT),
        &script_fonts,
    );
    let explicit: Vec<String> = explicit.into_iter().map(|c| c.name).collect();
    assert_eq!(explicit, expected, "the default order is the same list");
}

/// An order with the Latin defaults ahead of the theme's entries
/// swapped puts the theme's faces before them, and nothing else
/// moves.
#[test]
fn a_swapped_order_moves_the_whole_chain_steps() {
    let mut major = std::collections::BTreeMap::new();
    major.insert(String::from("Hang"), String::from("맑은 고딕"));
    let script_fonts = ScriptFontContext::new(major, std::collections::BTreeMap::new());
    let mapping = crate::mapping::default_font_mapping();
    let order = ChainOrder::new([
        ChainStep::Supplied,
        ChainStep::Mapped,
        ChainStep::MetricsFallback,
        ChainStep::Siblings,
        ChainStep::ThemeScript,
        ChainStep::LatinDefaults,
    ])
    .expect("each step once");
    let chain = build_font_family_candidates_with(
        &[Some("Calibri")],
        FontChain::new(&mapping, CjkPlatform::MacOs).with_order(&order),
        &script_fonts,
    );
    let names: Vec<&str> = chain.iter().map(|c| c.name.as_str()).collect();
    let theme_at = names.iter().position(|n| *n == "맑은 고딕").expect("theme");
    let defaults_at = names
        .iter()
        .position(|n| *n == "Helvetica Neue")
        .expect("defaults");
    assert!(theme_at < defaults_at, "{names:?}");
    assert_eq!(names[..3], ["Calibri", "Carlito", "Karla"]);
}

#[test]
fn an_order_with_a_step_twice_or_missing_is_refused() {
    assert!(
        ChainOrder::new([
            ChainStep::Supplied,
            ChainStep::Supplied,
            ChainStep::MetricsFallback,
            ChainStep::Siblings,
            ChainStep::LatinDefaults,
            ChainStep::ThemeScript,
        ])
        .is_err()
    );
    assert_eq!(
        ChainStep::from_name("latin_defaults"),
        Some(ChainStep::LatinDefaults)
    );
    assert_eq!(ChainStep::from_name("kerning"), None);
}

#[test]
fn null_only_returns_none() {
    let m = empty_mapping();
    assert_eq!(
        build_font_family_value(
            &[None, None],
            &m,
            CjkPlatform::Other,
            &ScriptFontContext::empty()
        ),
        None
    );
}

#[test]
fn single_latin_font_appends_generic() {
    let m = empty_mapping();
    let s = build_font_family_value(
        &[Some("Calibri")],
        &m,
        CjkPlatform::Other,
        &ScriptFontContext::empty(),
    )
    .unwrap();
    // No CJK fallbacks for Calibri on the synthetic Other platform; the
    // empty mapping leaves it without an OSS replacement either; the
    // metric fallback table maps Calibri -> Carlito.
    assert!(s.contains("Calibri"));
    assert!(s.ends_with(", sans-serif"));
    assert!(s.contains("Carlito"));
}

#[test]
fn font_with_space_is_quoted() {
    let m = empty_mapping();
    let s = build_font_family_value(
        &[Some("Times New Roman")],
        &m,
        CjkPlatform::Other,
        &ScriptFontContext::empty(),
    )
    .unwrap();
    assert!(s.contains("'Times New Roman'"));
    assert!(s.ends_with(", serif"));
}

#[test]
fn duplicates_are_collapsed() {
    let m = empty_mapping();
    let s = build_font_family_value(
        &[Some("Arial"), Some("Arial")],
        &m,
        CjkPlatform::Other,
        &ScriptFontContext::empty(),
    )
    .unwrap();
    assert_eq!(s.matches("Arial").count(), 1);
}

#[test]
fn empty_string_entries_are_skipped() {
    let m = empty_mapping();
    let s = build_font_family_value(
        &[Some("")],
        &m,
        CjkPlatform::Other,
        &ScriptFontContext::empty(),
    );
    assert_eq!(s, None);
}

#[test]
fn mincho_classifies_as_serif() {
    let m = empty_mapping();
    let s = build_font_family_value(
        &[Some("MS Mincho")],
        &m,
        CjkPlatform::Other,
        &ScriptFontContext::empty(),
    )
    .unwrap();
    assert!(s.ends_with(", serif"));
}

#[test]
fn ko_cjk_fallbacks_added_on_macos() {
    let m = empty_mapping();
    // "Noto Sans KR" is the canonical mapped Korean sans face.
    let s = build_font_family_value(
        &[Some("Noto Sans KR")],
        &m,
        CjkPlatform::MacOs,
        &ScriptFontContext::empty(),
    )
    .unwrap();
    // The macOS preinstalled Korean fallback chain should be present.
    // Existence of the entry is enough - exact ordering is verified in
    // slideglance-font's own tests.
    assert!(s.contains("Noto Sans KR"));
}

#[test]
fn font_name_with_xml_unsafe_chars_is_escaped() {
    let escaped = escape_font_name("Big & Bold \"Family\"");
    assert_eq!(escaped, "Big &amp; Bold &quot;Family&quot;");
}

fn run_with(latin: &str, ea: &str, cs: Option<&str>, sym: Option<&str>) -> RunProperties {
    RunProperties {
        font_family: Some(latin.to_owned()),
        font_family_ea: Some(ea.to_owned()),
        font_family_cs: cs.map(str::to_owned),
        font_family_sym: sym.map(str::to_owned),
        ..RunProperties::default()
    }
}

/// A complex-script segment leads with the run's `<a:cs>` family, the
/// slot the standard keeps for those characters, then the theme's
/// entry for the script, then the Latin family.
#[test]
fn a_complex_script_segment_takes_the_cs_slot_first() {
    let props = run_with("Calibri", "Malgun Gothic", Some("Nowhere Arab"), None);
    for script in [
        Script::Arabic,
        Script::Hebrew,
        Script::Thai,
        Script::Devanagari,
    ] {
        let slots = script_font_slots(script, "x", &props, Some("Theme Cs"));
        assert_eq!(
            slots,
            vec![Some("Nowhere Arab"), Some("Theme Cs"), Some("Calibri")],
            "{script:?}"
        );
    }
}

/// A run naming a Latin family and no East Asian one splits where it
/// mixes East Asian and other parts, so its digits and punctuation
/// draw in the Latin family: kana, Hangul, Simplified and Traditional
/// Han beside digits each split (CJK equality). A run of one kind, or
/// one naming no Latin family, is drawn whole.
#[test]
fn a_run_without_an_east_asian_family_splits_its_mixed_parts() {
    let none = ScriptFontContext::empty();
    let latin_only = RunProperties {
        font_family: Some("Calibri".to_owned()),
        ..RunProperties::default()
    };
    for text in ["かな1446", "한글1446", "简化1446", "正體1446"] {
        let parts = crate::text_measure::split_by_script(text);
        assert!(needs_script_split(&latin_only, &parts, &none), "{text}");
        assert!(
            !needs_script_split(&RunProperties::default(), &parts, &none),
            "{text} with no family"
        );
    }
    for text in ["한글", "1446."] {
        let parts = crate::text_measure::split_by_script(text);
        assert!(!needs_script_split(&latin_only, &parts, &none), "{text}");
    }
}

/// On macOS the leading slot's face is followed by Calibri before the
/// next slot, so a Latin run naming an absent face draws in Calibri
/// rather than in its East Asian face; a platform with no measured
/// substitute goes straight on to the next slot.
#[test]
fn an_absent_leading_face_is_followed_by_the_platform_substitute() {
    let none = ScriptFontContext::empty();
    let mapping = empty_mapping();
    let fonts = [Some("Slideglance Absent"), Some("Malgun Gothic")];
    let names = |platform| build_font_family_chain(&fonts, &mapping, platform, &none);
    let mac = names(CjkPlatform::MacOs);
    let at = |chain: &[String], name: &str| chain.iter().position(|n| n == name);
    assert_eq!(at(&mac, "Slideglance Absent"), Some(0));
    assert_eq!(at(&mac, "Calibri"), Some(1));
    assert!(at(&mac, "Malgun Gothic") > Some(1));
    let windows = names(CjkPlatform::Windows);
    assert_eq!(at(&windows, "Malgun Gothic"), Some(1));
}

/// A Symbol-range segment leads with the run's `<a:sym>` family.
#[test]
fn a_symbol_segment_takes_the_sym_slot_first() {
    let props = run_with("Calibri", "Malgun Gothic", None, Some("Wingdings"));
    assert_eq!(
        script_font_slots(Script::Symbol, "\u{F0FC}", &props, None),
        vec![Some("Wingdings"), Some("Calibri")]
    );
}

/// A run is split for its parts exactly when a part can draw in a
/// family other than the run's Latin one: differing East Asian and
/// Latin families, a complex-script part beside a `<a:cs>` other than
/// the Latin family or beside a theme entry for its script, or a
/// Symbol part beside a `<a:sym>`.
#[test]
fn a_run_splits_when_a_part_has_a_family_of_its_own() {
    let none = ScriptFontContext::empty();
    let mut minor = std::collections::BTreeMap::new();
    minor.insert("Arab".to_owned(), "Theme Arab".to_owned());
    let arab = ScriptFontContext::new(std::collections::BTreeMap::new(), minor);
    let arabic = crate::text_measure::split_by_script("Latin \u{0639}\u{0631}\u{0628}\u{064A}");
    let same_cs = run_with("Arial", "Arial", Some("Arial"), None);
    assert!(
        !needs_script_split(&same_cs, &arabic, &none),
        "cs is the Latin family and the theme names nothing"
    );
    assert!(
        needs_script_split(&same_cs, &arabic, &arab),
        "the theme names an Arabic face"
    );
    let own_cs = run_with("Arial", "Arial", Some("Nowhere Arab"), None);
    assert!(
        needs_script_split(&own_cs, &arabic, &none),
        "cs is its own family"
    );
    let no_cs = run_with("Arial", "Arial", None, None);
    assert!(
        !needs_script_split(&no_cs, &arabic, &none),
        "no cs and no theme entry"
    );
    let symbols = crate::text_measure::split_by_script("a\u{F0FC}");
    assert!(needs_script_split(
        &run_with("Arial", "Arial", None, Some("Wingdings")),
        &symbols,
        &none
    ));
    assert!(!needs_script_split(
        &run_with("Arial", "Arial", None, None),
        &symbols,
        &none
    ));
    let latin = crate::text_measure::split_by_script("Latin only");
    assert!(
        !needs_script_split(&own_cs, &latin, &arab),
        "no complex part to split for"
    );
}

const DEJAVU: &[u8] = include_bytes!("../../../../testing/fixtures/fonts/DejaVuSans.ttf");

/// A measurer holding one file handed over as `family` under each of
/// `names`, and one file of its own under `own`.
fn handed_measurer(family: &str, names: &[&str], own: &str) -> OpentypeTextMeasurer {
    let handed = Arc::new(DEJAVU.to_vec());
    let mine = Arc::new(DEJAVU.to_vec());
    let mut fonts = std::collections::BTreeMap::new();
    for name in names {
        let face = FontFace::from_shared(Arc::clone(&handed), 0).expect("DejaVu parses");
        fonts.insert((*name).to_string(), face);
    }
    let face = FontFace::from_shared(Arc::clone(&mine), 0).expect("DejaVu parses");
    fonts.insert(own.to_string(), face);
    OpentypeTextMeasurer::from_fonts(fonts, Vec::new(), FontMapping::new(), CjkPlatform::MacOs)
        .with_handed_faces([crate::HandedFace {
            bytes: handed,
            family: family.to_string(),
            script_fallback: false,
        }])
}

fn names(candidates: &[FontCandidate]) -> Vec<String> {
    candidates.iter().map(|c| c.name.clone()).collect()
}

/// CJK equality: for each of the four scripts, a run naming the
/// Windows family whose measurement landed in the handed Noto file
/// is given that file's family first, ahead of the macOS face the
/// platform chain names (Hiragino, Apple SD Gothic Neo, PingFang),
/// which a page on macOS would otherwise paint in.
#[test]
fn a_run_measured_in_a_handed_face_names_it_first_in_every_cjk_script() {
    let mapping = crate::mapping::default_font_mapping();
    for (named, family) in [
        ("Yu Gothic", "Noto Sans JP"),
        ("맑은 고딕", "Noto Sans KR"),
        ("Microsoft YaHei", "Noto Sans SC"),
        ("Microsoft JhengHei", "Noto Sans TC"),
    ] {
        let measurer = handed_measurer(family, &[named, family], "Own Face");
        let fonts = [Some(named), Some("Calibri")];
        let plain = build_font_family_candidates_with(
            &fonts,
            FontChain::new(&mapping, CjkPlatform::MacOs),
            &ScriptFontContext::empty(),
        );
        let led = build_font_family_candidates_with(
            &fonts,
            FontChain::new(&mapping, CjkPlatform::MacOs).with_measured_in(&measurer),
            &ScriptFontContext::empty(),
        );
        assert_eq!(
            plain[0].name, named,
            "{named}: the chain as the steps build it"
        );
        assert_eq!(names(&led)[0], family, "{named}: {:?}", names(&led));
        // The rest keeps its order, with the leading name not repeated.
        let rest: Vec<String> = names(&plain).into_iter().filter(|n| n != family).collect();
        assert_eq!(names(&led)[1..], rest[..], "{named}");
    }
}

/// A run whose first slot resolves to a face the host supplied
/// itself keeps its chain: that face measured it, and the page has
/// it under the run's own name. A later slot resolving to the handed
/// file does not reach past it, and a run naming nothing the
/// measurer holds is not led either.
#[test]
fn a_run_measured_in_its_own_face_keeps_its_chain() {
    let mapping = crate::mapping::default_font_mapping();
    let measurer = handed_measurer("Noto Sans KR", &["맑은 고딕"], "Own Face");
    for fonts in [
        [Some("Own Face"), Some("맑은 고딕")],
        [Some("Nothing Here"), None],
    ] {
        let led = build_font_family_candidates_with(
            &fonts,
            FontChain::new(&mapping, CjkPlatform::MacOs).with_measured_in(&measurer),
            &ScriptFontContext::empty(),
        );
        let plain = build_font_family_candidates_with(
            &fonts,
            FontChain::new(&mapping, CjkPlatform::MacOs),
            &ScriptFontContext::empty(),
        );
        assert_eq!(names(&led), names(&plain), "{fonts:?}");
    }
}
