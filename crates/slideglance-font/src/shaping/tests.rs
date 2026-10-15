/// Advances in font units of 2048-unit faces, and the point advance
/// PowerPoint 16.113 for Mac set each at, read from the glyph origins
/// of its PDF export. CJK equality: an ideograph or syllable of a
/// Japanese, Korean, Simplified and Traditional Chinese face each.
const MEASURED: &[(&str, i32, f64, f64)] = &[
    ("Arial space", 569, 16.0, 4.5),
    ("Arial i", 455, 16.0, 3.5),
    ("Arial a", 1139, 16.0, 8.875),
    ("Calibri n", 1076, 16.0, 8.375),
    ("Calibri e", 1019, 16.0, 8.0),
    ("Malgun Gothic 0", 1128, 12.0, 6.625),
    ("Malgun Gothic won sign", 1564, 12.0, 9.125),
    ("Malgun Gothic degree Celsius", 1946, 12.0, 11.375),
    ("Malgun Gothic Hangul (Hang)", 2048, 12.0, 12.0),
    ("Yu Gothic kana (Jpan)", 2048, 12.0, 12.0),
    ("Microsoft YaHei Han (Hans)", 2048, 12.0, 12.0),
    ("Microsoft JhengHei Han (Hant)", 2048, 12.0, 12.0),
];

/// Arabic and Hebrew run right to left; Latin, the four CJK scripts
/// and digits alone do not.
#[test]
fn arabic_and_hebrew_shape_right_to_left() {
    assert!(super::shapes_right_to_left("مرحبا"));
    assert!(super::shapes_right_to_left("שלום"));
    for ltr in ["Hello", "한국어", "日本語", "中文", "漢字", "123"] {
        assert!(!super::shapes_right_to_left(ltr), "{ltr}");
    }
}

#[test]
fn a_glyph_advances_on_powerpoints_eighth_of_a_point_grid() {
    for (what, units, size_pt, expected_pt) in MEASURED {
        let glyph = ShapedGlyph {
            glyph: GlyphId(1),
            cluster: 0,
            x_advance: *units,
            x_offset: 0,
            y_offset: 0,
            y_advance: 0,
            kerning: 0,
        };
        let scale = size_pt * (96.0 / 72.0) / 2048.0;
        let px = glyph_advance_px(&glyph, scale);
        assert!(
            (px * 72.0 / 96.0 - expected_pt).abs() < 1e-9,
            "{what}: {} pt, PowerPoint set {expected_pt} pt",
            px * 72.0 / 96.0
        );
    }
}

use super::*;

fn load_dejavu() -> FontFace {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf");
    FontFace::from_bytes(bytes, 0).expect("parse DejaVuSans.ttf")
}

/// Latin, Greek and Cyrillic text shapes one glyph per character, as
/// PowerPoint draws it: DejaVu Sans carries `fi` and `ffi` ligatures
/// that the shaper's defaults would form. Arabic keeps its joining
/// forms, so lam-alef still becomes one glyph.
#[test]
fn optional_ligatures_are_off_for_latin_and_on_for_arabic() {
    let face = load_dejavu();
    for text in ["office fit", "\u{3bf}ffi", "\u{444}fi"] {
        let glyphs = shape(&face, text, ShapeOptions::default());
        assert_eq!(glyphs.len(), text.chars().count(), "{text}");
    }
    let glyphs = shape(&face, "\u{644}\u{627}", ShapeOptions::default());
    assert_eq!(glyphs.len(), 1, "lam-alef joins");
}

/// Without kerning the shaped advance of a Latin string is the sum
/// of its characters' `hmtx` advances: shaping adds nothing the face
/// does not state.
#[test]
fn an_unkerned_latin_string_advances_by_its_hmtx_widths() {
    let face = load_dejavu();
    let text = "Readable";
    let plain: i64 = text
        .chars()
        .map(|c| i64::from(face.char_hor_advance(c).expect("in DejaVu")))
        .sum();
    assert_eq!(
        shaped_advance(
            &face,
            text,
            ShapeOptions {
                kern: false,
                ..ShapeOptions::default()
            }
        ),
        plain
    );
}

/// A kerned pair shapes narrower than its plain advances by the
/// face's own kern value, and only when the run asks for kerning.
#[test]
fn a_kerned_pair_closes_by_the_faces_kern_value() {
    let face = load_dejavu();
    let plain = shaped_advance(
        &face,
        "AV",
        ShapeOptions {
            kern: false,
            ..ShapeOptions::default()
        },
    );
    let kerned = shaped_advance(
        &face,
        "AV",
        ShapeOptions {
            kern: true,
            ..ShapeOptions::default()
        },
    );
    let inner = face.face();
    let a = inner.glyph_index('A').unwrap();
    let v = inner.glyph_index('V').unwrap();
    let kern = i64::from(face.kern_pair_adjustment(a, v));
    assert!(kern < 0, "DejaVu kerns A-V: {kern}");
    assert_eq!(kerned - plain, kern);
}

/// A kerned glyph carries its pair's adjustment apart from its own
/// advance, and an unkerned one carries none.
#[test]
fn a_kerned_glyph_carries_its_adjustment_apart() {
    let face = load_dejavu();
    let inner = face.face();
    let a = inner.glyph_index('A').unwrap();
    let v = inner.glyph_index('V').unwrap();
    let kern = i32::from(face.kern_pair_adjustment(a, v));
    let own = i32::from(inner.glyph_hor_advance(a).unwrap());
    let kerned = shape(
        &face,
        "AV",
        ShapeOptions {
            kern: true,
            ..ShapeOptions::default()
        },
    );
    assert_eq!(kerned[0].kerning, kern);
    assert_eq!(kerned[0].x_advance, own + kern);
    assert_eq!(kerned[1].kerning, 0);
    let plain = shape(
        &face,
        "AV",
        ShapeOptions {
            kern: false,
            ..ShapeOptions::default()
        },
    );
    assert!(plain.iter().all(|g| g.kerning == 0));
}

/// A kerned glyph's own advance lands on the grid and its kerning is
/// added exactly: Calibri 24 pt `r` (714 units) kerned -42 against `a`
/// steps 8.375 - 0.4921875 pt, as PowerPoint's export shows 7.879
/// (vertical probe, slide 10).
#[test]
fn a_kerned_advance_snaps_the_glyphs_own_advance_and_adds_the_kerning() {
    let glyph = ShapedGlyph {
        glyph: GlyphId(1),
        cluster: 0,
        x_advance: 714 - 42,
        x_offset: 0,
        y_offset: 0,
        y_advance: 0,
        kerning: -42,
    };
    let scale = 24.0 * (96.0 / 72.0) / 2048.0;
    let pt = glyph_advance_px(&glyph, scale) * 72.0 / 96.0;
    assert!((pt - (8.375 - 0.492_187_5)).abs() < 1e-9, "{pt}");
}

/// A character the face lacks comes back as glyph 0 with the width
/// the measurer reserves and the `.notdef` drawn for it is stepped
/// over: the two agree because both read the same advance.
#[test]
fn a_missing_character_is_glyph_zero_at_the_missing_glyph_advance() {
    let face = load_dejavu();
    let glyphs = shape(&face, "\u{AC00}", ShapeOptions::default());
    assert_eq!(glyphs.len(), 1);
    assert_eq!(glyphs[0].glyph, GlyphId(0));
    assert!((f64::from(glyphs[0].x_advance) - face.missing_glyph_advance()).abs() < f64::EPSILON);
}

/// The knob at its default steps a missing character as the shaper
/// did before the knob existed, and `Constant` steps it by the fixed
/// share of the em whatever the face states for glyph 0.
#[test]
fn the_missing_glyph_advance_defaults_to_the_face_and_constant_is_the_ems_share() {
    let face = load_dejavu();
    let plain = shape(&face, "\u{AC00}", ShapeOptions::default());
    let explicit = shape(
        &face,
        "\u{AC00}",
        ShapeOptions {
            missing_glyph: MissingGlyphAdvance::Face,
            ..ShapeOptions::default()
        },
    );
    assert_eq!(plain, explicit, "the default is Face");
    assert_eq!(
        f64::from(plain[0].x_advance),
        face.missing_glyph_advance_by(MissingGlyphAdvance::Face)
    );
    let constant = shape(
        &face,
        "\u{AC00}",
        ShapeOptions {
            missing_glyph: MissingGlyphAdvance::Constant,
            ..ShapeOptions::default()
        },
    );
    let expected =
        (f64::from(face.units_per_em()) * crate::text_path::MISSING_GLYPH_ADVANCE_EM).round();
    assert_eq!(f64::from(constant[0].x_advance), expected);
    assert_eq!(
        face.missing_glyph_advance_by(MissingGlyphAdvance::Constant),
        f64::from(face.units_per_em()) * crate::text_path::MISSING_GLYPH_ADVANCE_EM
    );
    // DejaVu's own `.notdef` advance is the constant's origin, so the
    // two coincide on it; the bundled CJK face states 1.0 em for
    // glyph 0, and there the two policies differ.
    let cjk = load_noto_cjk();
    let own = shape(&cjk, "\u{0E01}", ShapeOptions::default());
    let fixed = shape(
        &cjk,
        "\u{0E01}",
        ShapeOptions {
            missing_glyph: MissingGlyphAdvance::Constant,
            ..ShapeOptions::default()
        },
    );
    assert_eq!(own[0].glyph, GlyphId(0));
    assert_eq!(f64::from(own[0].x_advance), cjk.missing_glyph_advance());
    assert_eq!(
        f64::from(fixed[0].x_advance),
        (f64::from(cjk.units_per_em()) * crate::text_path::MISSING_GLYPH_ADVANCE_EM).round()
    );
    assert_ne!(own[0].x_advance, fixed[0].x_advance);
    let present = shape(
        &face,
        "A",
        ShapeOptions {
            missing_glyph: MissingGlyphAdvance::Constant,
            ..ShapeOptions::default()
        },
    );
    assert_eq!(
        present,
        shape(&face, "A", ShapeOptions::default()),
        "a character the face has is untouched by the policy"
    );
}

/// `kern="0"` turns kerning off at every size, as PowerPoint set the
/// kerning probe's `kern="0"` lines at 10, 14 and 24 pt unkerned.
#[test]
fn a_zero_kern_threshold_never_kerns() {
    let zero = RunProperties {
        kern: Some(slideglance_units::HundredthPt::new(0)),
        ..RunProperties::default()
    };
    for size in [1.0, 10.0, 14.0, 24.0, 96.0] {
        assert!(
            !ShapeOptions::for_run(&zero, size).kern,
            "kerned at {size} pt"
        );
    }
}

/// `Deck` is the decision `for_run` made before the knob existed;
/// `AtOrAbove` and `Never` override the deck's word.
#[test]
fn the_kern_threshold_defaults_to_the_decks_word() {
    let with_attr = RunProperties {
        kern: Some(slideglance_units::HundredthPt::new(1200)),
        ..RunProperties::default()
    };
    let without = RunProperties::default();
    for (props, size) in [(&with_attr, 12.0), (&with_attr, 11.0), (&without, 12.0)] {
        assert_eq!(
            ShapeOptions::for_run(props, size).kern,
            ShapeOptions::for_run_with(props, size, KernThreshold::Deck, MissingGlyphAdvance::Face)
                .kern,
            "Deck is for_run at {size}pt"
        );
        assert_eq!(
            ShapeOptions::for_run(props, size),
            ShapeOptions::for_run_with(
                props,
                size,
                KernThreshold::default(),
                MissingGlyphAdvance::default()
            ),
            "the defaults are for_run at {size}pt"
        );
    }
    assert!(ShapeOptions::for_run(&with_attr, 12.0).kern);
    assert!(!ShapeOptions::for_run(&with_attr, 11.0).kern);
    assert!(!ShapeOptions::for_run(&without, 12.0).kern);
    assert!(KernThreshold::AtOrAbove(12.0).applies(&without, 12.0));
    assert!(!KernThreshold::AtOrAbove(12.0).applies(&without, 11.0));
    assert!(!KernThreshold::Never.applies(&with_attr, 40.0));
}

fn load_noto_cjk() -> FontFace {
    let bytes =
        crate::test_fonts::read("NotoSansCJKkr-Regular.otf").expect("NotoSansCJKkr-Regular.otf");
    FontFace::from_bytes(bytes, 0).expect("parse NotoSansCJKkr-Regular.otf")
}

/// A Hangul syllable standing upright advances the line by its
/// `vmtx` entry, one em in the bundled CJK face, and not by the
/// 920 units it is wide lying in a horizontal line.
#[test]
fn an_upright_hangul_syllable_advances_by_its_vertical_metric() {
    let face = load_noto_cjk();
    let wide = shaped_advance(&face, "\u{D55C}", ShapeOptions::default());
    assert_eq!(wide, 920, "the width lying down");
    assert_eq!(
        upright_advance(&face, "\u{D55C}"),
        1000,
        "the advance standing up"
    );
    let glyphs = shape(&face, "\u{D55C}", ShapeOptions::upright());
    assert_eq!(glyphs.len(), 1);
    assert_eq!(glyphs[0].y_advance, 1000);
    assert_eq!(
        glyphs[0].x_advance, 0,
        "an upright glyph moves the pen down, not along"
    );
}

/// An opening corner bracket standing upright takes its vertical
/// form from the face's `vert` feature, a different glyph from the
/// one it draws lying down.
#[test]
fn an_upright_bracket_takes_its_vertical_form() {
    let face = load_noto_cjk();
    let lying = shape(&face, "\u{300C}", ShapeOptions::default());
    let standing = shape(&face, "\u{300C}", ShapeOptions::upright());
    assert_eq!(lying.len(), 1);
    assert_eq!(standing.len(), 1);
    assert_ne!(lying[0].glyph, GlyphId(0));
    assert_ne!(
        lying[0].glyph, standing[0].glyph,
        "the vertical form is another glyph"
    );
    // A syllable has no vertical form and keeps its glyph.
    let syllable_lying = shape(&face, "\u{D55C}", ShapeOptions::default());
    let syllable_standing = shape(&face, "\u{D55C}", ShapeOptions::upright());
    assert_eq!(syllable_lying[0].glyph, syllable_standing[0].glyph);
}

/// A face with Arabic joining forms, a legacy `kern` table and no
/// `GPOS`: the shape that sends the shaper down its `kern`-table
/// path, as Arial does on macOS.
fn load_arabic_kern() -> FontFace {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/SlideglanceTest-ArabicKern.ttf"
    ))
    .expect("SlideglanceTest-ArabicKern.ttf");
    FontFace::from_bytes(bytes, 0).expect("parse SlideglanceTest-ArabicKern.ttf")
}

/// An Arabic run that asked for no kerning still comes back in
/// visual order on a face whose kerning is a legacy `kern` table:
/// the clusters descend, and the letters carry their joining forms.
/// The Latin pair on the same face stays unkerned when kerning is
/// off and closes by the table's value when it is on.
#[test]
fn an_unkerned_arabic_run_on_a_kern_table_face_keeps_its_visual_order() {
    let face = load_arabic_kern();
    let text = "\u{0639}\u{0631}\u{0628}\u{064A}";
    for kern in [false, true] {
        let options = ShapeOptions {
            kern,
            ..ShapeOptions::default()
        };
        let clusters: Vec<u32> = shape(&face, text, options)
            .iter()
            .map(|g| g.cluster)
            .collect();
        assert_eq!(
            clusters,
            vec![6, 4, 2, 0],
            "kern: {kern}: the last letter is drawn first"
        );
    }
    let isolated: Vec<GlyphId> = text
        .chars()
        .map(|ch| {
            face.face()
                .glyph_index(ch)
                .expect("the face carries the letter")
        })
        .collect();
    let shaped = shape(&face, text, ShapeOptions::default());
    assert_ne!(
        shaped[3].glyph, isolated[0],
        "the first letter takes its initial form, not the isolated one"
    );
    let unkerned = shape(&face, "AV", ShapeOptions::default());
    let kerned = shape(
        &face,
        "AV",
        ShapeOptions {
            kern: true,
            ..ShapeOptions::default()
        },
    );
    let advance_a = i32::from(
        face.face()
            .glyph_hor_advance(isolated_glyph(&face, 'A'))
            .expect("A has an advance"),
    );
    assert_eq!(
        (unkerned[0].x_advance, unkerned[1].x_offset),
        (advance_a, 0),
        "kerning off: `A` steps its hmtx advance and `V` is not moved"
    );
    // Where `V` is drawn: after `A`'s advance, shifted by its own
    // offset. The table's pair closes that by 200 units.
    let drawn_v = |glyphs: &[ShapedGlyph]| glyphs[0].x_advance + glyphs[1].x_offset;
    assert_eq!(
        drawn_v(&unkerned) - drawn_v(&kerned),
        200,
        "kerning on: the pair closes by the table's value"
    );
}

fn isolated_glyph(face: &FontFace, ch: char) -> GlyphId {
    face.face()
        .glyph_index(ch)
        .expect("the face carries the character")
}

/// An Arabic segment shapes right to left: its glyphs come back in
/// visual order, the last letter of the text first.
#[test]
fn an_arabic_segment_shapes_right_to_left() {
    assert_eq!(
        direction_of("\u{0639}\u{0631}\u{0628}\u{064A}"),
        Direction::RightToLeft
    );
    assert_eq!(direction_of("Readable"), Direction::LeftToRight);
    assert_eq!(
        direction_of("\u{05E2}\u{05D1}\u{05E8}"),
        Direction::RightToLeft
    );
}

/// The glyphs `rustybuzz::shape` answers for the buffer and features
/// [`shape_with_context`] makes, through a shaper made for the call:
/// what every shaping was before the face kept its shaper and plans.
fn shaped_afresh(
    face: &FontFace,
    text: &str,
    range: std::ops::Range<usize>,
    options: ShapeOptions,
) -> Vec<ShapedGlyph> {
    shaped_by(face, text, range, options, |features, buffer| {
        rustybuzz::shape(&rustybuzz::Face::from_face(face.face()), features, buffer)
    })
}

/// A face's kept shaper and plans shape exactly what a shaper made
/// afresh shapes, for every string asked of it in turn: Latin with and
/// without kerning at two lengths (a plan kept for one length's ranges
/// must not shape the other), Greek, Cyrillic, Arabic right to left on
/// a legacy `kern` face, pieces shaped inside their context, upright
/// columns, and the missing-glyph step. CJK equality: Korean, Japanese,
/// Simplified and Traditional Chinese each, lying and standing.
#[test]
fn a_kept_shaper_shapes_what_a_fresh_one_shapes() {
    let options = [
        ShapeOptions::default(),
        ShapeOptions {
            kern: true,
            ..ShapeOptions::default()
        },
        ShapeOptions::upright(),
        ShapeOptions {
            missing_glyph: MissingGlyphAdvance::Constant,
            ..ShapeOptions::default()
        },
    ];
    let latin = [
        "AVAV",
        "AVAVAVAV",
        "To AV",
        "office affine",
        "\u{03B1}\u{03B2}\u{03B3} \u{0436}\u{0437}",
    ];
    let arabic = [
        "\u{0639}\u{0631}\u{0628}\u{064A} AV",
        "\u{0645}\u{0631}\u{062D}\u{0628}\u{0627}",
    ];
    let cjk = [
        "\u{D55C}\u{AD6D}\u{C5B4} \u{300C}\u{D14C}\u{C2A4}\u{D2B8}\u{300D}",
        "\u{3072}\u{3089}\u{304C}\u{306A}\u{30AB}\u{30BF}\u{30AB}\u{30CA}",
        "\u{7B80}\u{4F53}\u{4E2D}\u{6587}\u{3002}",
        "\u{7E41}\u{9AD4}\u{4E2D}\u{6587}\u{3002}",
    ];
    let faces = [
        (load_dejavu(), &latin[..]),
        (load_arabic_kern(), &arabic[..]),
        (load_noto_cjk(), &cjk[..]),
    ];
    for (face, texts) in &faces {
        // Twice over, so the second round shapes through plans the
        // first round made.
        for round in 0..2 {
            for text in *texts {
                let middle = text.char_indices().nth(1).map_or(0, |(at, _)| at)
                    ..text.char_indices().nth(3).map_or(text.len(), |(at, _)| at);
                for range in [0..text.len(), middle] {
                    for option in options {
                        assert_eq!(
                            shape_with_context(face, text, range.clone(), option),
                            shaped_afresh(face, text, range.clone(), option),
                            "round {round}: {text:?} {range:?} {option:?}"
                        );
                    }
                }
            }
        }
    }
}
