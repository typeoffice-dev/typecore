use super::*;
use crate::shaping::{ShapeOptions, shape};

fn noto(file: &str) -> FontFace {
    let bytes = crate::test_fonts::read(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    FontFace::from_bytes(bytes, 0).unwrap_or_else(|e| panic!("{file}: {e:?}"))
}

/// The glyph `face` stands `ch` upright in, under `forms`.
fn upright(face: &FontFace, ch: char, forms: VerticalForms) -> GlyphId {
    let mut buf = [0_u8; 4];
    let glyphs = shape(
        face,
        ch.encode_utf8(&mut buf),
        ShapeOptions::upright_with(forms),
    );
    assert_eq!(glyphs.len(), 1, "{ch}");
    glyphs[0].glyph
}

fn glyph(face: &FontFace, ch: char) -> GlyphId {
    face.glyph_index(ch)
        .unwrap_or_else(|| panic!("the face maps {ch}"))
}

/// Noto Sans CJK KR's `vert` lookups: the one covering the brackets and
/// stops covers glyph ranges, the one covering `！` and `？` lists its
/// glyphs. PowerPoint draws each mark as the probe read it: `「`, `、`,
/// `ー`, `（` and `〈` as they lie; `。`, `）` and `】`, each its range's
/// last glyph, as the vertical form of its range's first (`、`, `（`,
/// `〈`); `，`, a range of its own, `！` and `？` in their own forms. The
/// specification's reading turns every one.
#[test]
fn powerpoint_reads_a_range_coverage_by_its_last_glyphs() {
    let face = noto("NotoSansCJKkr-Regular.otf");
    let cases = [
        ('「', '「', '\u{FE41}'),
        ('」', '」', '\u{FE42}'),
        ('、', '、', '\u{FE11}'),
        ('。', '\u{FE11}', '\u{FE12}'),
        ('，', '\u{FE10}', '\u{FE10}'),
        ('ー', 'ー', 'ー'),
        ('（', '（', '\u{FE35}'),
        ('）', '\u{FE35}', '\u{FE36}'),
        ('【', '【', '\u{FE3B}'),
        ('】', '\u{FE3F}', '\u{FE3C}'),
        ('〈', '〈', '\u{FE3F}'),
        ('！', '\u{FE15}', '\u{FE15}'),
        ('？', '\u{FE16}', '\u{FE16}'),
    ];
    for (ch, powerpoint, specification) in cases {
        assert_eq!(
            upright(&face, ch, VerticalForms::PowerPoint),
            glyph(&face, powerpoint),
            "{ch} as PowerPoint draws it"
        );
        if specification != 'ー' {
            assert_eq!(
                upright(&face, ch, VerticalForms::Specification),
                glyph(&face, specification),
                "{ch} by the specification"
            );
        }
    }
    // A syllable has no vertical form either way.
    for forms in [VerticalForms::PowerPoint, VerticalForms::Specification] {
        assert_eq!(upright(&face, '한', forms), glyph(&face, '한'));
    }
}

/// The forms extracted for a face read the face as the drawing does: Noto
/// Sans CJK KR named and drawn by itself stands every character of the
/// covered blocks in the same glyph whether its forms come from the table
/// (`data/extract-metrics.py`) or from its own lookups at run time.
#[test]
fn the_extracted_forms_read_a_face_as_the_drawing_does() {
    let face = noto("NotoSansCJKkr-Regular.otf");
    let named = crate::extracted_metrics::extracted_face("Noto Sans CJK KR", 400, false)
        .expect("Noto Sans CJK KR is extracted");
    assert!(!named.vertical_forms.is_empty());
    let mut compared = 0;
    for range in [
        0x2000..0x2070_u32,
        0x3000..0x3100,
        0xFE10..0xFE50,
        0xFF00..0xFFF0,
    ] {
        for ch in range.filter_map(char::from_u32) {
            if face.glyph_index(ch).is_none() {
                continue;
            }
            let lying = glyph(&face, ch);
            compared += 1;
            assert_eq!(
                upright_glyph(&face, ch, lying, VerticalForms::Named(named.vertical_forms)),
                upright_glyph(&face, ch, lying, VerticalForms::PowerPoint),
                "U+{:04X}",
                u32::from(ch)
            );
        }
    }
    assert!(compared > 300, "{compared}");
}

/// The marks of the probe each face draws in a vertical form, PowerPoint
/// 16.113.4 for Mac (`testing/powerpoint-probes/vertical-text`, `forms`:
/// every mark between ideographs at 14 pt in Japanese, Korean and
/// Simplified Chinese runs, which drew alike), against the extracted
/// forms: `X` drawn in its own form, `X>Y` in the form of `Y`. A mark the
/// face does not map is drawn in another face and left out. CJK
/// equality: Korean (Malgun Gothic, Batang, Gulim), Japanese (Yu Gothic,
/// Yu Mincho, Meiryo, MS Gothic, MS Mincho), Simplified (Microsoft YaHei,
/// DengXian, SimSun) and Traditional Chinese (Microsoft JhengHei), and
/// the Noto faces of the app set and of `~/Library/Fonts`: the Simplified
/// Chinese faces draw `？` as the vertical `：` leading its range, and the
/// Traditional Chinese faces leave `。` and `，` lying.
#[test]
fn each_face_stands_the_marks_powerpoint_drew_in_vertical_forms() {
    const MARKS: &str = "「」、。，ー（）『』【】〈〉！？～";
    let readings: [(&str, &str); 21] = [
        ("Malgun Gothic", "「 」 、 。 ， （ ） 『 』 【 】 〈 〉"),
        ("Batang", "「 」 、 。 ， （ ） 『 』 【 】 〈 〉"),
        ("Gulim", "「 」 、 。 ， （ ） 『 』 【 】 〈 〉"),
        ("Yu Gothic", "】>〜"),
        ("Yu Mincho", "】>〜"),
        ("Meiryo", "「 」 、 。 ， ー （ ） 『 』 【 】 〈 〉 ～"),
        ("MS Gothic", "「 」 、 。 ， ー （ ） 『 』 【 】 〈 〉 ～"),
        ("MS Mincho", "「 」 、 。 ， ー （ ） 『 』 【 】 〈 〉 ～"),
        (
            "Microsoft YaHei",
            "「 」 、 。 ， ー （ ） 『 』 【 】 〈 〉 ！ ？ ～",
        ),
        (
            "DengXian",
            "「 」 、 。 ， ー （ ） 『 』 【 】 〈 〉 ！ ？ ～",
        ),
        (
            "SimSun",
            "「 」 、 。 ， ー （ ） 『 』 【 】 〈 〉 ！ ？ ～",
        ),
        (
            "Microsoft JhengHei",
            "「 」 、 。 ， ー （ ） 『 』 【 】 〈 〉 ！ ？",
        ),
        ("Noto Sans CJK KR", "。>、 ， ）>（ 】>〈 ！ ？"),
        ("Noto Sans CJK JP", "。>、 ， ）>（ 】>〈"),
        ("Noto Serif CJK KR", "。>、 ， ）>（ 】>〈 ！ ？"),
        ("Noto Sans CJK SC", "。>、 ， ）>（ 】>〈 ！ ？>："),
        ("Noto Serif CJK SC", "。>、 ， ）>（ 】>〈 ！ ？>："),
        ("Noto Sans SC", "。>、 ， ）>（ 】>〈 ！ ？>："),
        ("Noto Sans CJK TC", "）>（ 】>〈"),
        ("Noto Serif CJK TC", "）>（ 】>〈"),
        ("Noto Sans TC", "）>（ 】>〈"),
    ];
    assert_eq!(forms_against(MARKS, &readings), Vec::<String>::new());
}

/// The quotation marks, double angle and tortoise-shell brackets, colon
/// and semicolon the Noto faces stand upright, PowerPoint 16.113.4 for Mac
/// (`testing/powerpoint-probes/vertical-text`, `forms`, the `extra`
/// boxes, alike in the three run languages): the Chinese faces draw `”`
/// in its vertical form and every other mark lying, Noto Sans CJK KR draws
/// `：` and `；` in theirs and Noto Sans CJK JP `：`. `…` is left out:
/// PowerPoint turns it sideways with the line rather than standing it.
#[test]
fn the_noto_faces_stand_the_quotes_and_colons_as_powerpoint_drew_them() {
    const MARKS: &str = "‘’“”《》〔〕：；";
    let readings = [
        ("Noto Sans CJK SC", "”"),
        ("Noto Serif CJK SC", "”"),
        ("Noto Sans SC", "”"),
        ("Noto Sans CJK TC", "”"),
        ("Noto Serif CJK TC", "”"),
        ("Noto Sans TC", "”"),
        ("Noto Sans CJK KR", "： ；"),
        ("Noto Sans CJK JP", "："),
    ];
    assert_eq!(forms_against(MARKS, &readings), Vec::<String>::new());
}

/// Each family whose extracted forms of `marks` differ from PowerPoint's
/// reading (`X` drawn in its own form, `X>Y` in the form of `Y`).
fn forms_against(marks: &str, readings: &[(&str, &str)]) -> Vec<String> {
    let mut wrong = Vec::new();
    for &(family, read) in readings {
        let face = crate::extracted_metrics::extracted_face(family, 400, false)
            .unwrap_or_else(|| panic!("{family} is extracted"));
        let ours: Vec<String> = marks
            .chars()
            .filter_map(|mark| {
                let at = face.vertical_forms.binary_search_by_key(&mark, |&(c, _)| c);
                at.ok().map(|at| match face.vertical_forms[at] {
                    (c, d) if c == d => c.to_string(),
                    (c, d) => format!("{c}>{d}"),
                })
            })
            .collect();
        if ours.join(" ") != read {
            wrong.push(format!(
                "{family}: ours {}, PowerPoint {read}",
                ours.join(" ")
            ));
        }
    }
    wrong
}
