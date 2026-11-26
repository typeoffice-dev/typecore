//! A body standing its East Asian characters upright: each in its cell,
//! turned back a quarter, a `kumimoji` run's digits two to a row (SlideGlance
//! 1's `emit_cjk_upright` and `kumimoji` tests), for Korean, Japanese,
//! Simplified and Traditional Chinese alike.

use slideglance_font::text_model::{ParagraphProperties, TextVerticalType};
use slideglance_font::{
    BufferFontResolver, CjkPlatform, FontMapping, PairedTextMeasurer, ScriptFontContext,
};

use super::*;
use crate::drawn::PieceKind;

/// `text` in `family` (registered from `file`), its body `vert`, drawn by
/// the measurer paired to that face.
fn upright(
    file: &str,
    family: &str,
    text: &str,
    vert: TextVerticalType,
    kumimoji: Option<bool>,
) -> DrawnBody {
    let mut resolver = BufferFontResolver::new();
    resolver.insert(family, app_font(file));
    let scripts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &scripts, &mapping, CjkPlatform::Other);
    let mut r = run(text, 18.0);
    r.properties.font_family = Some(family.to_owned());
    r.properties.font_family_ea = Some(family.to_owned());
    r.properties.kumimoji = kumimoji;
    let mut b = body(vec![paragraph(ParagraphProperties::default(), vec![r])]);
    b.body_properties.vert = vert;
    draw_in(&b, (540.0, 960.0), &measurer)
}

/// Every East Asian character is a piece of its own, as long as its cell,
/// its glyph turned back a quarter about the middle of the cell, for the
/// four CJK scripts and in `eaVert` and `mongolianVert` alike.
#[test]
fn every_east_asian_character_stands_upright_in_its_cell() {
    for (file, family, text) in [
        ("NotoSansCJKkr-Regular.otf", "Noto Sans CJK KR", "한국어"),
        ("NotoSansCJKjp-Regular.otf", "Noto Sans CJK JP", "かな漢"),
        ("NotoSansCJKsc-Regular.otf", "Noto Sans CJK SC", "简体字"),
        ("NotoSansCJKtc-Regular.otf", "Noto Sans CJK TC", "繁體字"),
    ] {
        for vert in [TextVerticalType::EaVert, TextVerticalType::MongolianVert] {
            let drawn = upright(file, family, text, vert, None);
            let all = pieces(&drawn);
            assert_eq!(all.len(), 3, "{text} {vert:?}");
            let mut pen = all[0].x;
            for piece in &all {
                assert_eq!(piece.kind, PieceKind::Upright);
                assert!((piece.x - pen).abs() < 1e-9);
                pen += piece.width;
                let glyph = &piece.glyphs[0];
                assert_eq!(glyph.rotate, -90.0);
                // Turned back about the cell's middle: the glyph's origin lies
                // right of the cell's centre line by what lay below it.
                assert!(glyph.x > piece.x + piece.width / 2.0, "{text}: {glyph:?}");
            }
            // The cells step by the face's em, as the line was measured.
            assert!(
                (all[0].width - 18.0 * PX_PER_PT).abs() < 0.5,
                "{}",
                all[0].width
            );
        }
    }
}

/// A `kumimoji` run's digits stand upright two to a row and its letters
/// stay turned with the line; without `kumimoji` every Latin character is
/// turned.
#[test]
fn kumimoji_digits_stand_up_two_to_a_row() {
    for vert in [TextVerticalType::EaVert, TextVerticalType::MongolianVert] {
        let file = "NotoSansCJKkr-Regular.otf";
        let family = "Noto Sans CJK KR";
        let rows = upright(file, family, "AB12345", vert, Some(true));
        let texts: Vec<(&str, &PieceKind)> = pieces(&rows)
            .iter()
            .map(|p| (p.text.as_str(), &p.kind))
            .collect();
        assert_eq!(
            texts,
            [
                ("AB", &PieceKind::Text),
                ("12", &PieceKind::Upright),
                ("34", &PieceKind::Upright),
                ("5", &PieceKind::Upright)
            ],
            "{vert:?}"
        );
        assert!(pieces(&rows)[1].glyphs.iter().all(|g| g.rotate == -90.0));
        for kumimoji in [None, Some(false)] {
            let flat = upright(file, family, "AB12345", vert, kumimoji);
            assert!(
                pieces(&flat).iter().all(|p| p.kind == PieceKind::Text),
                "{kumimoji:?}"
            );
        }
    }
}

/// What stands upright is the character's, not its slot's: PowerPoint 16.114 for Mac stood
/// `“` upright under every language, from the Latin face under `en-US`, turned `±` and the
/// halfwidth katakana though it drew them in the East Asian face, and stood `§`, an East
/// Asian symbol (`testing/powerpoint-probes/vertical-text`, `sweep`). Each face of the four
/// CJK scripts under its own language and under `en-US`.
#[test]
fn a_body_stands_upright_the_characters_powerpoint_stood() {
    for (file, family, lang) in [
        ("NotoSansCJKkr-Regular.otf", "Noto Sans CJK KR", "ko-KR"),
        ("NotoSansCJKjp-Regular.otf", "Noto Sans CJK JP", "ja-JP"),
        ("NotoSansCJKsc-Regular.otf", "Noto Sans CJK SC", "zh-CN"),
        ("NotoSansCJKtc-Regular.otf", "Noto Sans CJK TC", "zh-TW"),
    ] {
        for lang in [lang, "en-US"] {
            let mut resolver = BufferFontResolver::new();
            resolver.insert(family, app_font(file));
            let scripts = ScriptFontContext::empty();
            let mapping = FontMapping::new();
            let measurer =
                PairedTextMeasurer::new(&resolver, &scripts, &mapping, CjkPlatform::Other);
            let mut r = run("日“日±日ｱ日§", 18.0);
            r.properties.font_family = Some(family.to_owned());
            r.properties.font_family_ea = Some(family.to_owned());
            r.properties.lang = Some(lang.to_owned());
            let mut b = body(vec![paragraph(ParagraphProperties::default(), vec![r])]);
            b.body_properties.vert = TextVerticalType::EaVert;
            let drawn = draw_in(&b, (540.0, 960.0), &measurer);
            let kinds: Vec<(&str, &PieceKind)> = pieces(&drawn)
                .iter()
                .map(|p| (p.text.as_str(), &p.kind))
                .collect();
            assert_eq!(
                kinds,
                [
                    ("日", &PieceKind::Upright),
                    ("“", &PieceKind::Upright),
                    ("日", &PieceKind::Upright),
                    ("±", &PieceKind::Text),
                    ("日", &PieceKind::Upright),
                    ("ｱ", &PieceKind::Text),
                    ("日", &PieceKind::Upright),
                    ("§", &PieceKind::Upright),
                ],
                "{family} {lang}"
            );
        }
    }
}

/// A quotation mark standing in its Latin face, which has no `vmtx` table, takes a cell of
/// the face's typographic ascender less its descender: PowerPoint 16.114 for Mac stood `“`
/// and `’` from Arial and Arial Unicode MS 0.937 em down the column, their typographic
/// extent, where `hhea` gives 1.117 and 1.340 (`testing/powerpoint-probes/vertical-text`,
/// `cells`). Liberation Sans has Arial's metrics. Under `ko-KR` the East Asian face draws
/// them in its own `vmtx` cell.
#[test]
fn a_latin_face_without_vertical_metrics_stands_a_mark_in_its_typographic_cell() {
    for (lang, family, cell_em) in [
        ("en-US", "Liberation Sans", 1921.0 / 2048.0),
        ("ko-KR", "Noto Sans CJK KR", 1.0),
    ] {
        let mut resolver = BufferFontResolver::new();
        resolver.insert("Liberation Sans", app_font("LiberationSans-Regular.ttf"));
        resolver.insert("Noto Sans CJK KR", app_font("NotoSansCJKkr-Regular.otf"));
        let scripts = ScriptFontContext::empty();
        let mapping = FontMapping::new();
        let measurer = PairedTextMeasurer::new(&resolver, &scripts, &mapping, CjkPlatform::Other);
        let mut r = run("日“日’日", 14.0);
        r.properties.font_family = Some("Liberation Sans".to_owned());
        r.properties.font_family_ea = Some("Noto Sans CJK KR".to_owned());
        r.properties.lang = Some(lang.to_owned());
        let mut b = body(vec![paragraph(ParagraphProperties::default(), vec![r])]);
        b.body_properties.vert = TextVerticalType::EaVert;
        let drawn = draw_in(&b, (540.0, 960.0), &measurer);
        let all = pieces(&drawn);
        for mark in [&all[1], &all[3]] {
            assert_eq!(mark.kind, PieceKind::Upright, "{lang} {}", mark.text);
            let face = mark.glyphs[0].face.family_name();
            assert_eq!(face.as_deref(), Some(family), "{lang} {}", mark.text);
            let em = mark.width / (14.0 * PX_PER_PT);
            assert!((em - cell_em).abs() < 1e-3, "{lang} {}: {em} em", mark.text);
        }
    }
}
