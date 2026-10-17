//! A body standing its East Asian characters upright names the glyphs it
//! measured them by: each character's vertical form and its `vmtx`
//! advance, from the measurer paired to the drawing, in Korean, Japanese,
//! Simplified and Traditional Chinese alike (CJK equality).

mod common;

use slideglance_font::text_model::RunProperties;
use slideglance_font::{
    BufferFontResolver, CjkPlatform, FontFace, FontMapping, FontStyle, PairedTextMeasurer,
    ScriptFontContext, ShapeOptions, TextMeasurer, UprightMeasurer, shape, snap_advance_px,
    upright_glyph_centre_of,
};

const SIZE_PT: f64 = 18.0;

fn noto(file: &str) -> FontFace {
    FontFace::from_bytes(common::font(file), 0).expect("the face parses")
}

fn run(family: &str, lang: &str) -> RunProperties {
    RunProperties {
        font_family: Some(family.to_owned()),
        font_family_ea: Some(family.to_owned()),
        lang: Some(lang.to_owned()),
        ..RunProperties::default()
    }
}

/// Each script's own face, its characters stood upright: every East Asian
/// character names its glyph, its advance is the upright advance the line
/// was measured by, and the forms are PowerPoint's reading of the face. In
/// the Korean and Japanese faces, the two the vertical-text probe read,
/// Noto's `vert` lookups cover glyph ranges, so the corner bracket keeps
/// its horizontal glyph and the full stop, its range's last glyph, stands
/// as the range's first form, the vertical `、` (U+FE11).
#[test]
fn every_cjk_script_names_its_upright_glyphs() {
    for (file, family, lang, text) in [
        (
            "NotoSansCJKkr-Regular.otf",
            "Noto Sans CJK KR",
            "ko-KR",
            "한국「어」。",
        ),
        (
            "NotoSansCJKjp-Regular.otf",
            "Noto Sans CJK JP",
            "ja-JP",
            "かな「漢」。",
        ),
        (
            "NotoSansCJKsc-Regular.otf",
            "Noto Sans CJK SC",
            "zh-CN",
            "简体「字」。",
        ),
        (
            "NotoSansCJKtc-Regular.otf",
            "Noto Sans CJK TC",
            "zh-TW",
            "繁體「字」。",
        ),
    ] {
        let face = noto(file);
        let mut resolver = BufferFontResolver::new();
        resolver.insert(family, face.clone());
        let scripts = ScriptFontContext::empty();
        let mapping = FontMapping::new();
        let paired = PairedTextMeasurer::new(&resolver, &scripts, &mapping, CjkPlatform::Other);
        let upright = UprightMeasurer::new(&paired);
        let props = run(family, lang);
        let style = FontStyle::default();
        let glyphs = upright.measure_run_glyphs(text, SIZE_PT, style, &props, None);
        let count = text.chars().count();
        assert_eq!(glyphs.advances.len(), count, "{lang}");
        assert_eq!(glyphs.glyphs.len(), count, "{lang}");
        let total: f64 = glyphs.advances.iter().sum();
        let measured = upright.measure_run_width(text, SIZE_PT, style, &props, None);
        assert!(
            (total - measured).abs() < 1e-6,
            "{lang}: {total} {measured}"
        );
        for (ch, drawn) in text.chars().zip(&glyphs.glyphs) {
            let drawn = drawn
                .as_ref()
                .unwrap_or_else(|| panic!("{lang} {ch} names no glyph"));
            assert_eq!(drawn.face.family_name(), face.family_name(), "{lang} {ch}");
            let mut buf = [0_u8; 4];
            let s = ch.encode_utf8(&mut buf);
            let upright_id = shape(&face, s, ShapeOptions::upright())[0].glyph.0;
            assert_eq!(drawn.glyphs[0].id, upright_id, "{lang} {ch}");
        }
        if !["ko-KR", "ja-JP"].contains(&lang) {
            continue;
        }
        let id = |at: usize| glyphs.glyphs[at].as_ref().map(|g| g.glyphs[0].id);
        let horizontal = paired.measure_run_glyphs("「", SIZE_PT, style, &props, None);
        assert_eq!(
            id(2),
            horizontal.glyphs[0].as_ref().map(|g| g.glyphs[0].id),
            "{lang}"
        );
        assert_eq!(id(5), face.glyph_index('\u{FE11}').map(|g| g.0), "{lang}");
    }
}

/// A run naming a face another face draws in its stead stands the named
/// face's forms in the drawing face's glyphs: Malgun Gothic turns every
/// bracket and stop it covers, so Noto Sans CJK KR drawing for it stands
/// its own vertical `「` (U+FE41) and `。` (U+FE12), and keeps `ー`, which
/// Malgun Gothic does not cover, as it lies.
#[test]
fn a_substituted_face_stands_the_named_faces_forms() {
    let face = noto("NotoSansCJKkr-Regular.otf");
    let mut resolver = BufferFontResolver::new();
    resolver.insert("Malgun Gothic", face.clone());
    let scripts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let paired = PairedTextMeasurer::new(&resolver, &scripts, &mapping, CjkPlatform::Other);
    let upright = UprightMeasurer::new(&paired);
    let props = run("Malgun Gothic", "ko-KR");
    let glyphs = upright.measure_run_glyphs("「。ー", SIZE_PT, FontStyle::default(), &props, None);
    let ids: Vec<Option<u16>> = glyphs
        .glyphs
        .iter()
        .map(|g| g.as_ref().map(|g| g.glyphs[0].id))
        .collect();
    let glyph = |c: char| face.glyph_index(c).map(|g| g.0);
    assert_eq!(ids, [glyph('\u{FE41}'), glyph('\u{FE12}'), glyph('ー')]);
}

/// A Latin part of an upright body stays turned with the line: it names
/// the glyphs a horizontal line draws, at their horizontal advances.
#[test]
fn a_latin_part_keeps_its_horizontal_glyphs() {
    let face = noto("NotoSansCJKkr-Regular.otf");
    let mut resolver = BufferFontResolver::new();
    resolver.insert("Noto Sans CJK KR", face);
    let scripts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let paired = PairedTextMeasurer::new(&resolver, &scripts, &mapping, CjkPlatform::Other);
    let upright = UprightMeasurer::new(&paired);
    let props = run("Noto Sans CJK KR", "ko-KR");
    let style = FontStyle::default();
    let mixed = upright.measure_run_glyphs("AB", SIZE_PT, style, &props, None);
    let flat = paired.measure_run_glyphs("AB", SIZE_PT, style, &props, None);
    assert_eq!(mixed.advances, flat.advances);
    assert_eq!(mixed.glyphs, flat.glyphs);
}

/// A `kumimoji` run's digits stand two to a row: each row's length on its
/// first digit and nothing on its second, every digit naming its glyph.
#[test]
fn kumimoji_digits_take_a_row_two_at_a_time() {
    let face = noto("NotoSansCJKkr-Regular.otf");
    let mut resolver = BufferFontResolver::new();
    resolver.insert("Noto Sans CJK KR", face);
    let scripts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let paired = PairedTextMeasurer::new(&resolver, &scripts, &mapping, CjkPlatform::Other);
    let upright = UprightMeasurer::new(&paired);
    let props = RunProperties {
        kumimoji: Some(true),
        ..run("Noto Sans CJK KR", "ko-KR")
    };
    let style = FontStyle::default();
    let glyphs = upright.measure_run_glyphs("12345", SIZE_PT, style, &props, None);
    let row = glyphs.advances[0];
    assert!(row > 0.0);
    assert_eq!(glyphs.advances, vec![row, 0.0, row, 0.0, row]);
    assert!(glyphs.glyphs.iter().all(Option::is_some));
    let measured = upright.measure_run_width("12345", SIZE_PT, style, &props, None);
    assert!((3.0 * row - measured).abs() < 1e-6);
}

/// An upright glyph centres on the ideographic em box the face's `BASE` table states:
/// Noto Sans CJK KR's `ideo` baseline stands 120 of 1000 units below, so the box's
/// middle is 0.38 of the size above the baseline, where PowerPoint 16.113.4 for Mac
/// stood its upright glyphs (the feature deck's `text/vertical-pitch`: 12.16 and 14.88 pt
/// from the right inset at 18 and 24 pt); its `hhea` extent would give 0.436. A face
/// with no `BASE` table centres on its `hhea` extent.
#[test]
fn an_upright_glyph_centres_on_the_ideographic_em_box() {
    let noto = noto("NotoSansCJKkr-Regular.otf");
    let centre = upright_glyph_centre_of(&noto).expect("a centre");
    assert!((centre - 0.38).abs() < 1e-9, "{centre}");
    let dejavu = FontFace::from_bytes(common::font("DejaVuSans.ttf"), 0).expect("DejaVu Sans");
    let inner = dejavu.face();
    let hhea = (f64::from(inner.ascender()) + f64::from(inner.descender()))
        / 2.0
        / f64::from(dejavu.units_per_em());
    let centre = upright_glyph_centre_of(&dejavu).expect("a centre");
    assert!((centre - hhea).abs() < 1e-9, "{centre} {hhea}");
}

/// `…` is not East Asian, so an upright body turns it with the line; a
/// variable face draws it turned in the vertical form its `vert` lookups
/// give it as PowerPoint reads them, and a static face in its own glyph.
/// PowerPoint 16.113.4 for Mac drew `…` as the vertical `‥` (U+FE30)
/// turned in Noto Sans KR and SC, Noto Serif SC and Source Han Sans VF,
/// and as itself turned in Noto Sans CJK KR and SC, Malgun Gothic,
/// Meiryo, Microsoft YaHei, MS Gothic, Yu Gothic UI and Apple SD Gothic Neo
/// (`testing/powerpoint-probes/vertical-text`, `forms`, the `ellipsis`
/// boxes). The two fixtures are one face with and without `fvar`, their
/// lookup covering glyph ranges as Noto's does; `‥`, a range's first
/// glyph, lies in both, and `…` and its form advance alike.
#[test]
fn a_turned_ellipsis_takes_its_vertical_form_in_a_variable_face() {
    for (file, family, variable) in [
        (
            "SlideglanceTest-VertVariable.ttf",
            "Slideglance Test Vert Variable",
            true,
        ),
        (
            "SlideglanceTest-VertStatic.ttf",
            "Slideglance Test Vert Static",
            false,
        ),
    ] {
        let face = FontFace::from_bytes(common::font(file), 0).expect("the face parses");
        assert_eq!(face.is_variable(), variable, "{family}");
        let mut resolver = BufferFontResolver::new();
        resolver.insert(family, face.clone());
        let scripts = ScriptFontContext::empty();
        let mapping = FontMapping::new();
        let paired = PairedTextMeasurer::new(&resolver, &scripts, &mapping, CjkPlatform::Other);
        let upright = UprightMeasurer::new(&paired);
        let props = run(family, "ja-JP");
        let style = FontStyle::default();
        let text = "日…日‥";
        let glyphs = upright.measure_run_glyphs(text, SIZE_PT, style, &props, None);
        let ids: Vec<Option<u16>> = glyphs
            .glyphs
            .iter()
            .map(|g| g.as_ref().map(|g| g.glyphs[0].id))
            .collect();
        let glyph = |c: char| face.glyph_index(c).map(|g| g.0);
        let ellipsis = if variable { '\u{FE30}' } else { '…' };
        assert_eq!(
            ids,
            [glyph('日'), glyph(ellipsis), glyph('日'), glyph('‥')],
            "{family}"
        );
        let total: f64 = glyphs.advances.iter().sum();
        let measured = upright.measure_run_width(text, SIZE_PT, style, &props, None);
        assert!(
            (total - measured).abs() < 1e-6,
            "{family}: {total} {measured}"
        );
    }
}

/// A turned substitute steps by its own advance: PowerPoint 16.114 for Mac drew `ˇ` and
/// `˫` turned in Noto Sans KR, JP, SC and TC, Noto Serif KR and SC and Source Han Sans VF
/// as the combining marks their lookups give them, and the ideograph after each followed
/// one em after the one before, where the static Noto Sans CJK faces drew `ˇ` in its own
/// glyph at its own 0.594 em (`testing/powerpoint-probes/vertical-text`, `forms`, the
/// turned boxes). In the fixtures, `ˇ` advances 600 units and the combining acute it is
/// drawn as in the variable face none.
#[test]
fn a_turned_substitute_steps_by_its_own_advance() {
    for (file, family, variable) in [
        (
            "SlideglanceTest-VertVariable.ttf",
            "Slideglance Test Vert Variable",
            true,
        ),
        (
            "SlideglanceTest-VertStatic.ttf",
            "Slideglance Test Vert Static",
            false,
        ),
    ] {
        let face = FontFace::from_bytes(common::font(file), 0).expect("the face parses");
        let mut resolver = BufferFontResolver::new();
        resolver.insert(family, face.clone());
        let scripts = ScriptFontContext::empty();
        let mapping = FontMapping::new();
        let paired = PairedTextMeasurer::new(&resolver, &scripts, &mapping, CjkPlatform::Other);
        let upright = UprightMeasurer::new(&paired);
        let style = FontStyle::default();
        let text = "日ˇ日";
        for lang in ["ko-KR", "ja-JP", "zh-CN", "zh-TW"] {
            let props = run(family, lang);
            let glyphs = upright.measure_run_glyphs(text, SIZE_PT, style, &props, None);
            let ids: Vec<Option<u16>> = glyphs
                .glyphs
                .iter()
                .map(|g| g.as_ref().map(|g| g.glyphs[0].id))
                .collect();
            let glyph = |c: char| face.glyph_index(c).map(|g| g.0);
            let (caron, units) = if variable {
                ('\u{0301}', 0.0)
            } else {
                ('ˇ', 600.0)
            };
            assert_eq!(
                ids,
                [glyph('日'), glyph(caron), glyph('日')],
                "{family} {lang}"
            );
            let em = SIZE_PT * 96.0 / 72.0;
            let expected = snap_advance_px(units / 1000.0 * em);
            assert!(
                (glyphs.advances[1] - expected).abs() < 1e-9,
                "{family} {lang}: {} for {expected}",
                glyphs.advances[1]
            );
            let total: f64 = glyphs.advances.iter().sum();
            let measured = upright.measure_run_width(text, SIZE_PT, style, &props, None);
            assert!(
                (total - measured).abs() < 1e-6,
                "{family} {lang}: {total} {measured}"
            );
        }
    }
}
