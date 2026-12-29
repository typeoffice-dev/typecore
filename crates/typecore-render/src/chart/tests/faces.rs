//! The East Asian faces a chart's text takes from its theme (SlideGlance 1's script face
//! tests, asserted on the face a label's East Asian characters are drawn in).

use typecore_model::chart::ChartData;
use typecore_model::schema::a;

use crate::chart::rig::{Rig, body};

fn themed<'a>() -> ChartData<'a> {
    let mut chart = ChartData {
        theme_minor_font: Some("Arial".to_owned()),
        ..ChartData::default()
    };
    for (code, face) in [
        ("Jpan", "Yu Gothic"),
        ("Hang", "Malgun Gothic"),
        ("Hans", "DengXian"),
        ("Hant", "Microsoft JhengHei"),
    ] {
        chart
            .theme_minor_script_fonts
            .insert(code.to_owned(), face.to_owned());
    }
    chart
}

/// A body whose runs are tagged `lang`.
fn tagged(lang: &str) -> a::TextBody {
    body(&format!(
        r#"<a:txBody><a:bodyPr/><a:p><a:r><a:rPr lang="{lang}"/><a:t>x</a:t></a:r></a:p></a:txBody>"#
    ))
}

/// Hangul, kana, and Han tagged Simplified and Traditional each take their own script's
/// face (CJK equality: all four scripts are asserted alike); Latin text takes none.
#[test]
fn each_cjk_script_takes_its_theme_entry() {
    let cn = tagged("zh-CN");
    let tw = tagged("zh-TW");
    for (text, lang, face) in [
        ("1,142억", None, "Malgun Gothic"),
        ("売上げ", None, "Yu Gothic"),
        ("营业收入", Some(&cn), "DengXian"),
        ("營業收入", Some(&tw), "Microsoft JhengHei"),
    ] {
        let mut chart = themed();
        chart.text_properties = lang;
        let got = Rig::default().with(&chart, |c| c.east_asian_face_of(text));
        assert_eq!(got.as_deref(), Some(face), "{text}");
    }
    let latin = Rig::default().with(&themed(), |c| c.east_asian_face_of("2024 Q3"));
    assert_eq!(latin, None);
}

#[test]
fn a_stated_east_asian_face_wins() {
    let mut chart = themed();
    chart.theme_minor_font_ea = Some("Batang".to_owned());
    let got = Rig::default().with(&chart, |c| c.east_asian_face_of("매출 & Q1"));
    assert_eq!(got.as_deref(), Some("Batang"));
}

#[test]
fn a_chart_with_no_theme_faces_is_left_alone() {
    let got = Rig::default().with(&ChartData::default(), |c| c.east_asian_face_of("분기"));
    assert_eq!(got, None);
}

/// A chart's text draws its East Asian words in the face it states, else in the one the chart space
/// states, else in the theme's.
#[test]
fn a_texts_own_east_asian_face_comes_before_the_themes() {
    let stating = |face: &str| {
        body(&format!(
            r#"<a:txBody><a:bodyPr/><a:p><a:pPr><a:defRPr><a:ea typeface="{face}"/></a:defRPr></a:pPr></a:p></a:txBody>"#
        ))
    };
    let (own, space, unnamed) = (stating("SimSun"), stating("Yu Gothic"), stating(""));
    let mut chart = themed();
    chart.theme_minor_font_ea = Some("Batang".to_owned());
    let face = |chart: &ChartData<'_>, text: &a::TextBody| {
        Rig::default().with(chart, |c| c.body_look(Some(text)).expect("a look").ea_face)
    };
    assert_eq!(face(&chart, &unnamed).as_deref(), Some("Batang"));
    chart.text_properties = Some(&space);
    assert_eq!(face(&chart, &unnamed).as_deref(), Some("Yu Gothic"));
    assert_eq!(face(&chart, &own).as_deref(), Some("SimSun"));
}
