//! Faces and measured values the shaping tests share.

use super::*;

/// Advances in font units of 2048-unit faces, and the point advance
/// PowerPoint 16.113 for Mac set each at, read from the glyph origins
/// of its PDF export. CJK equality: an ideograph or syllable of a
/// Japanese, Korean, Simplified and Traditional Chinese face each.
pub(super) const MEASURED: &[(&str, i32, f64, f64)] = &[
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

pub(super) fn load_dejavu() -> FontFace {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf");
    FontFace::from_bytes(bytes, 0).expect("parse DejaVuSans.ttf")
}

pub(super) fn load_noto_cjk() -> FontFace {
    let bytes =
        crate::test_fonts::read("NotoSansCJKkr-Regular.otf").expect("NotoSansCJKkr-Regular.otf");
    FontFace::from_bytes(bytes, 0).expect("parse NotoSansCJKkr-Regular.otf")
}

/// A face with Arabic joining forms, a legacy `kern` table and no
/// `GPOS`: the shape that sends the shaper down its `kern`-table
/// path, as Arial does on macOS.
pub(super) fn load_arabic_kern() -> FontFace {
    let bytes = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/SlideglanceTest-ArabicKern.ttf"
    ))
    .expect("SlideglanceTest-ArabicKern.ttf");
    FontFace::from_bytes(bytes, 0).expect("parse SlideglanceTest-ArabicKern.ttf")
}

pub(super) fn isolated_glyph(face: &FontFace, ch: char) -> GlyphId {
    face.face()
        .glyph_index(ch)
        .expect("the face carries the character")
}

/// The glyphs `rustybuzz::shape` answers for the buffer and features
/// [`shape_with_context`] makes, through a shaper made for the call:
/// what every shaping was before the face kept its shaper and plans.
pub(super) fn shaped_afresh(
    face: &FontFace,
    text: &str,
    range: std::ops::Range<usize>,
    options: ShapeOptions,
) -> Vec<ShapedGlyph> {
    shaped_by(face, text, range, options, |features, buffer| {
        rustybuzz::shape(&rustybuzz::Face::from_face(face.face()), features, buffer)
    })
}
