use super::*;
use slideglance_font::HeuristicTextMeasurer;
use slideglance_font::text_model::RunProperties;

fn px(pixels: f64) -> Emu {
    Emu::from_f64(pixels * 9525.0)
}

fn paragraph(props: ParagraphProperties, text: &str) -> Paragraph {
    Paragraph {
        runs: vec![TextRun {
            text: text.to_owned(),
            properties: RunProperties {
                font_size: Some(Pt(20.0)),
                ..RunProperties::default()
            },
            field_type: None,
        }],
        properties: props,
        end_para_run_properties: None,
    }
}

#[test]
fn auto_numbers_format_as_their_scheme_writes_them() {
    assert_eq!(format_auto_num(AutoNumScheme::ArabicPeriod, 7), "7.");
    assert_eq!(format_auto_num(AutoNumScheme::ArabicParenBoth, 3), "(3)");
    assert_eq!(format_auto_num(AutoNumScheme::AlphaLcParenBoth, 2), "(b)");
    assert_eq!(format_auto_num(AutoNumScheme::RomanUcParenR, 4), "IV)");
    assert_eq!(format_auto_num(AutoNumScheme::RomanLcParenBoth, 9), "(ix)");
    assert_eq!(
        format_auto_num(AutoNumScheme::RomanUcPeriod, 1944),
        "MCMXLIV."
    );
    assert_eq!(format_auto_num(AutoNumScheme::RomanUcPeriod, 0), ".");
}

/// Labels PowerPoint 16.114 for Mac drew (`testing/powerpoint-probes/not-drawn`,
/// `readings.json` `autonum` and `autonum2`), the Hebrew ones in reading order.
#[test]
fn auto_numbers_are_the_labels_powerpoint_draws() {
    use AutoNumScheme as S;
    let cases: &[(S, u32, &str)] = &[
        (S::AlphaUcPeriod, 27, "AA."),
        (S::AlphaUcPeriod, 28, "BB."),
        (S::AlphaLcPeriod, 53, "aaa."),
        (S::AlphaLcPeriod, 780, "zzzzzzzzzzzzzzzzzzzzzzzzzzzzzz."),
        (S::AlphaLcPeriod, 781, "a."),
        (S::AlphaUcPeriod, 32767, "G."),
        (S::Arabic1Minus, 29, "أأ-"),
        (S::Arabic1Minus, 785, "أ-"),
        (S::Arabic2Minus, 27, "غ-"),
        (S::Arabic2Minus, 28, "ظ-"),
        (S::Hebrew2Minus, 22, "ת-"),
        // The letter first, then the `ת`s (`unprobed-rows`, `effects` slide 16).
        (S::Hebrew2Minus, 23, "את-"),
        (S::Hebrew2Minus, 45, "אתת-"),
        (S::Hebrew2Minus, 400, "ח-"),
        (S::ThaiAlphaPeriod, 41, "ฮ."),
        (S::ThaiAlphaPeriod, 82, "ฮฮฮ."),
        (S::ThaiAlphaParenBoth, 83, "(กกก)"),
        (S::HindiAlphaPeriod, 17, "अअ."),
        (S::HindiAlpha1Period, 29, "ळ."),
        (S::CircleNumWdBlackPlain, 11, "\u{2776}"),
        (S::CircleNumWdWhitePlain, 10, "\u{2469}"),
        (S::CircleNumDbPlain, 20, "\u{2473}"),
        (S::CircleNumDbPlain, 21, "21"),
        (S::ArabicDbPeriod, 10, "１０．"),
        (S::ArabicDbPlain, 7, "７"),
        (S::Ea1ChsPeriod, 21, "二十一."),
        (S::Ea1ChsPlain, 100, "一○○"),
        (S::Ea1ChtPeriod, 19, "十九."),
        (S::Ea1ChtPlain, 20, "二○"),
        (S::Ea1JpnChsDbPeriod, 10, "一○．"),
        (S::Ea1JpnKorPlain, 1010, "一○一○"),
        (S::Ea1JpnKorPeriod, 9, "九."),
        (S::ThaiNumPeriod, 12, "๑๒."),
        (S::ThaiNumParenR, 3, "๓)"),
        (S::ThaiNumParenBoth, 40, "(๔๐)"),
        (S::HindiNumPeriod, 101, "१०१."),
        (S::HindiNumParenR, 12, "१२)"),
        (S::RomanUcPeriod, 4000, "MMMM."),
    ];
    for &(scheme, n, label) in cases {
        assert_eq!(format_auto_num(scheme, n), label, "{scheme:?} {n}");
    }
}

#[test]
fn margins_narrow_every_line_and_indent_the_first() {
    let props = ParagraphProperties {
        margin_left: Some(px(30.0)),
        margin_right: Some(px(10.0)),
        indent: Some(px(12.0)),
        ..ParagraphProperties::default()
    };
    let rooms = paragraph_rooms(
        &[paragraph(props, "words")],
        18.0,
        1.0,
        &HeuristicTextMeasurer,
    );
    assert!((rooms[0].margins - 40.0).abs() < 0.01, "{rooms:?}");
    assert!((rooms[0].first_line_offset - 12.0).abs() < 0.01);
    assert!((rooms[0].tab_origin - 30.0).abs() < 0.01);
    let column = rooms[0].wrap_column(&crate::text_wrap::WrapColumn::new(200.0));
    assert!((column.width - 160.0).abs() < 0.01);
    assert!((column.first_line_width - 148.0).abs() < 0.01);
}

#[test]
fn a_bullet_that_fits_its_hanging_indent_leaves_the_first_line_at_the_margin() {
    let props = ParagraphProperties {
        margin_left: Some(px(40.0)),
        indent: Some(px(-40.0)),
        bullet: Some(BulletType::Char {
            char: "\u{2022}".to_owned(),
        }),
        ..ParagraphProperties::default()
    };
    let rooms = paragraph_rooms(
        &[paragraph(props, "words")],
        18.0,
        1.0,
        &HeuristicTextMeasurer,
    );
    assert!(rooms[0].first_line_offset.abs() < 0.01, "{rooms:?}");
}

#[test]
fn a_bullet_wider_than_its_hanging_indent_pushes_the_first_line() {
    let props = ParagraphProperties {
        margin_left: Some(px(4.0)),
        indent: Some(px(-4.0)),
        bullet: Some(BulletType::AutoNum {
            scheme: AutoNumScheme::ArabicPeriod,
            start_at: 10,
        }),
        ..ParagraphProperties::default()
    };
    let rooms = paragraph_rooms(
        &[paragraph(props, "words")],
        18.0,
        1.0,
        &HeuristicTextMeasurer,
    );
    assert!(rooms[0].first_line_offset > 4.0, "{rooms:?}");
}
