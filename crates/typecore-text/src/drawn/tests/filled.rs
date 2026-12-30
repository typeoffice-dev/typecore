//! The lines of justified and distributed paragraphs stood over their column, where `PowerPoint`
//! 16.114 for Mac stood their letters (`testing/powerpoint-probes/justified-text`): 14 pt in a
//! box 210 pt wide between its insets, read from the PDF it saved. Liberation Sans advances as
//! the deck's Arial does and a Noto CJK face by an em a letter as its faces do, so the places
//! are compared to a tenth of a point.

use typecore_font::text_model::{
    BulletType, ParagraphAlignment, ParagraphProperties, TabStop, TabStopAlignment,
    TextVerticalType, VerticalAnchor, WrapMode,
};
use typecore_font::{
    BufferFontResolver, CjkPlatform, FontMapping, PairedTextMeasurer, ScriptFontContext,
};

use super::*;
use crate::drawn::char_boxes::char_boxes;

/// The faces the deck's text is set in, each with the language of its runs.
const LATIN: (&str, &str) = ("Liberation Sans", "en-US");
const CHINESE: (&str, &str) = ("Noto Sans CJK SC", "zh-CN");
const JAPANESE: (&str, &str) = ("Noto Sans CJK JP", "ja-JP");
const ARABIC: (&str, &str) = ("Noto Sans Arabic", "ar-SA");
const HINDI: (&str, &str) = ("Noto Sans Devanagari", "hi-IN");

/// The width of the deck's boxes, pt.
const COLUMN: f64 = 210.0;
/// EMU in a point.
const POINT: i64 = 12_700;

const PANGRAM: &str = "The quick brown fox jumps over the lazy dog, and then it sleeps in the warm \
                       sun until the evening comes.";

/// A 14 pt run of `text` in `face`.
fn set(text: &str, (family, lang): (&str, &str)) -> TextRun {
    let mut run = run(text, 14.0);
    run.properties.font_family = Some(family.to_owned());
    run.properties.font_family_ea = Some(family.to_owned());
    run.properties.font_family_cs = Some(family.to_owned());
    run.properties.lang = Some(lang.to_owned());
    run
}

fn aligned(alignment: ParagraphAlignment) -> ParagraphProperties {
    ParagraphProperties {
        alignment: Some(alignment),
        ..ParagraphProperties::default()
    }
}

/// `body` drawn in a frame `wide` by 180 pt by the faces its runs name.
fn drawn_in(body: &TextBody, wide: f64) -> DrawnBody {
    let mut resolver = BufferFontResolver::new();
    for (family, file) in [
        (LATIN.0, "LiberationSans-Regular.ttf"),
        (CHINESE.0, "NotoSansCJKsc-Regular.otf"),
        (JAPANESE.0, "NotoSansCJKjp-Regular.otf"),
        (ARABIC.0, "NotoSansArabic-Variable.ttf"),
        (HINDI.0, "NotoSansDevanagari-Variable.ttf"),
    ] {
        resolver.insert(family, app_font(file));
    }
    let scripts = ScriptFontContext::empty();
    let mapping = FontMapping::new();
    let measurer = PairedTextMeasurer::new(&resolver, &scripts, &mapping, CjkPlatform::Other);
    draw_in(body, (wide * PX_PER_PT, 180.0 * PX_PER_PT), &measurer)
}

/// The characters of each line and where each starts, pt from the frame's left, a space left out;
/// and where the line's last character ends.
fn lines(body: &TextBody, wide: f64) -> Vec<(String, Vec<f64>, f64)> {
    let drawn = drawn_in(body, wide);
    let mut out: Vec<(String, Vec<f64>, f64)> = Vec::new();
    let mut of = None;
    for b in char_boxes(body, &drawn).iter().filter(|b| b.text != ' ') {
        if of != Some(b.line) {
            of = Some(b.line);
            out.push((String::new(), Vec::new(), 0.0));
        }
        let line = out.last_mut().expect("a line is open");
        line.0.push(b.text);
        line.1.push(b.rect.x / PX_PER_PT);
        line.2 = line.2.max(b.rect.right() / PX_PER_PT);
    }
    out
}

/// The lines of `text`, a run in `face`, aligned `alignment` stand their letters `read` pt from
/// the box's left.
#[track_caller]
fn stands(text: &str, face: (&str, &str), alignment: ParagraphAlignment, read: &[&[f64]]) {
    let b = body(vec![paragraph(aligned(alignment), vec![set(text, face)])]);
    assert_lines(&lines(&b, COLUMN), read);
}

/// Each line starts its letters at the places `read` for it, as many of them as are given.
#[track_caller]
fn assert_lines(ours: &[(String, Vec<f64>, f64)], read: &[&[f64]]) {
    assert_eq!(ours.len(), read.len(), "{ours:.2?}");
    for ((text, starts, _), read) in ours.iter().zip(read) {
        assert!(starts.len() >= read.len(), "{text}: {starts:.2?}");
        for (at, (ours, theirs)) in starts.iter().zip(*read).enumerate() {
            assert!(
                (ours - theirs).abs() < 0.1,
                "letter {at} of {text:?} starts at {ours:.2}, PowerPoint's at {theirs}: \
                 {starts:.2?}"
            );
        }
    }
}

#[test]
fn a_justified_lines_words_fill_its_column_and_the_last_line_is_as_long_as_it_is() {
    stands(
        PANGRAM,
        LATIN,
        ParagraphAlignment::Just,
        &[
            &[
                0.0, 8.5, 16.26, 30.48, 38.23, 45.98, 49.1, 56.1, 69.58, 77.33, 81.95, 89.7, 99.83,
                114.05, 117.93, 125.68, 139.15, 142.27, 150.02, 161.64, 169.39, 182.88, 190.63,
                197.63, 205.38,
            ],
            &[
                0.0, 3.88, 11.63, 23.66, 26.78, 34.54, 41.54, 52.82, 60.57, 68.32, 76.07, 84.23,
                91.98, 99.73, 111.77, 115.64, 123.39, 131.15, 143.17, 146.3, 154.46, 161.46,
                164.58, 172.34, 180.09, 187.84, 199.12, 202.25,
            ],
            &[
                0.0, 3.88, 11.63, 27.4, 37.52, 45.27, 49.89, 69.55, 76.55, 84.3, 100.08, 107.83,
                115.58, 119.45, 122.58, 133.73, 137.6, 145.35, 161.12, 168.88, 175.88, 183.63,
                191.38, 194.5, 202.25,
            ],
            &[0.0, 7.0, 14.75, 26.38, 34.13, 41.12],
        ],
    );
}

#[test]
fn a_distributed_paragraph_opens_between_its_letters_and_fills_its_last_line_too() {
    stands(
        PANGRAM,
        LATIN,
        ParagraphAlignment::Dist,
        &[
            &[0.0, 8.5, 16.26, 30.47],
            &[0.0, 3.88, 11.63, 23.66],
            &[
                0.0, 4.05, 11.99, 27.1, 37.4, 45.33, 50.13, 69.12, 76.3, 84.22, 99.32, 107.25,
                115.18, 119.22, 122.53, 133.0, 137.05, 144.98, 160.07, 168.0, 175.17, 183.1,
                191.02, 194.33, 202.25,
            ],
            &[0.0, 40.0, 80.75, 125.37, 166.13, 206.12],
        ],
    );
}

/// Latin words hold their room between them under `justLow` and `thaiDist` alike, the last line
/// as long as it is.
#[test]
fn the_low_and_the_thai_alignment_open_a_latin_line_at_its_spaces() {
    for alignment in [ParagraphAlignment::JustLow, ParagraphAlignment::ThaiDist] {
        stands(
            PANGRAM,
            LATIN,
            alignment,
            &[
                &[0.0, 8.5, 16.25, 30.48, 38.23, 45.98, 49.1, 56.1, 69.58],
                &[0.0, 3.88, 11.63, 23.66, 26.79, 34.54, 41.54, 52.82],
                &[0.0, 3.88, 11.63, 27.4, 37.53, 45.28, 49.9, 69.55],
                &[0.0, 7.0, 14.75, 26.38, 34.13, 41.13],
            ],
        );
    }
}

/// Under `thaiDist` the glyphs of Devanagari move apart by the same share, the letter and the vowel
/// sign of one cluster too; a sign that does not advance stays on its letter and is counted.
#[test]
fn the_thai_alignment_opens_devanagari_glyph_by_glyph() {
    let column = 64.0;
    let of = |alignment| {
        let run = set("मामले में जनता", HINDI);
        let drawn = drawn_in(
            &body(vec![paragraph(aligned(alignment), vec![run])]),
            column,
        );
        assert_eq!(drawn.lines.len(), 2);
        drawn.lines[0].pieces[0].glyphs.clone()
    };
    let (natural, spread) = (of(ParagraphAlignment::L), of(ParagraphAlignment::ThaiDist));
    assert_eq!(natural.len(), spread.len());
    assert!(natural[0].cluster == natural[1].cluster && natural[1].advance > 0.0);
    let last = natural
        .iter()
        .rposition(|g| g.advance > 0.0)
        .expect("a letter");
    let end = natural[last].x + natural[last].advance;
    let share = (column * PX_PER_PT - end) / (natural.len() - 1) as f64;
    let mut letter = 0;
    for (i, (from, to)) in natural.iter().zip(&spread).enumerate() {
        if from.advance > 0.0 {
            letter = i;
        }
        let moved = to.x - from.x;
        assert!(
            (moved - share * letter as f64).abs() < 0.05,
            "glyph {i} moved {moved:.2} px, {letter} letters of {share:.2} px before it"
        );
    }
    assert!(share > 0.5 && spread.iter().any(|g| g.advance == 0.0));
}

/// Lines of ideographs fill the box as they are; the last is distributed letter by letter and
/// stays as long as it is under the others.
#[test]
fn ideographs_share_the_room_letter_by_letter() {
    let text = "人人生而自由，在尊严和权利上一律平等。他们赋有理性和良心，并应以兄弟关系的精神\
                相对待。";
    let full: Vec<f64> = (0..15).map(|i| 14.0 * f64::from(i)).collect();
    let last: Vec<f64> = (0..13).map(|i| 14.0 * f64::from(i)).collect();
    stands(
        text,
        CHINESE,
        ParagraphAlignment::Just,
        &[&full, &full, &last],
    );
    stands(
        text,
        CHINESE,
        ParagraphAlignment::Dist,
        &[
            &full,
            &full,
            &[
                0.0, 16.34, 32.67, 49.01, 65.34, 81.68, 98.01, 114.35, 130.68, 147.02, 163.35,
                179.69, 196.0,
            ],
        ],
    );
}

/// A mark that hangs past the column hangs there still, and what stands before it fills the
/// column: PowerPoint stood the comma ending the third line from 210 to 224 pt. Under `justLow`
/// no mark hangs, so the line breaks as it does with `hangingPunct="0"`.
#[test]
fn a_hanging_mark_stands_past_the_column_its_line_fills() {
    let text = "日本語ABC漢字123かなDEF カタカナ (4) と「引用」、そしてabc漢字と 数字45を並べた\
                長い文で、境目を見る。";
    let runs = || {
        let mut one = set(text, JAPANESE);
        one.properties.font_family = Some(LATIN.0.to_owned());
        vec![one]
    };
    let b = body(vec![paragraph(aligned(ParagraphAlignment::Just), runs())]);
    assert_lines(
        &lines(&b, COLUMN),
        &[
            &[
                0.0, 14.0, 28.0, 42.0, 51.37, 60.75, 70.88, 84.88, 98.88, 106.63, 114.38, 122.12,
                136.12, 150.12, 160.25, 169.62, 182.0, 196.0,
            ],
            &[
                0.0, 14.14, 35.42, 40.18, 48.08, 59.98, 74.12, 88.26, 102.4, 116.54, 130.68,
                144.82, 158.96, 173.1, 187.23, 195.11, 203.0,
            ],
            &[
                0.0, 14.34, 28.69, 50.38, 64.72, 79.07, 87.16, 95.26, 109.61, 123.95, 138.29,
                152.64, 166.98, 181.32, 195.66, 210.0,
            ],
            &[0.0, 14.0, 28.0, 42.0, 56.0, 70.0],
        ],
    );
    let low = body(vec![paragraph(
        aligned(ParagraphAlignment::JustLow),
        runs(),
    )]);
    let mut unhung = body(vec![paragraph(ParagraphProperties::default(), runs())]);
    unhung.paragraphs[0].properties.hanging_punctuation = Some(false);
    let words = |b: &TextBody| -> Vec<String> {
        lines(b, COLUMN)
            .into_iter()
            .map(|(text, ..)| text)
            .collect()
    };
    assert_eq!(words(&low), words(&unhung));
    assert!(
        lines(&low, COLUMN)
            .iter()
            .all(|(.., end)| *end < COLUMN + 0.1)
    );
}

/// Every line a break ends fills its column, one before a last empty line too; a line of one word
/// stands in the middle under `just`.
#[test]
fn a_line_a_break_ends_fills_its_column() {
    let text = "one two three\nfour\nfive six\nseven eight nine ten eleven twelve thirteen\nlast \
                words\n";
    stands(
        text,
        LATIN,
        ParagraphAlignment::Just,
        &[
            &[
                0.0, 7.75, 15.5, 89.88, 93.75, 103.87, 178.25, 182.13, 189.88, 194.51, 202.26,
            ],
            &[93.0, 96.88, 104.63, 112.38],
            &[0.0, 3.88, 7.0, 14.0, 192.88, 199.88, 203.0],
            &[0.0, 7.0, 14.75, 21.75, 29.5, 51.16],
            &[0.0, 3.88, 14.0, 21.75, 24.88, 31.88, 163.5],
            &[0.0, 3.12, 10.88, 17.88, 172.75],
        ],
    );
    stands(
        text,
        LATIN,
        ParagraphAlignment::Dist,
        &[
            &[
                0.0, 17.69, 35.38, 70.01, 83.83, 103.88, 138.51, 152.32, 170.01, 184.57, 202.26,
            ],
            &[0.0, 65.88, 135.63, 205.38],
            &[0.0, 27.33, 53.89, 84.34, 145.99, 176.43, 203.0],
            &[0.0, 8.07, 16.87, 24.94, 33.75, 50.64],
            &[0.0, 12.22, 30.69, 46.8, 58.27, 73.61, 105.07],
            &[
                0.0, 19.13, 42.87, 65.87, 108.75, 134.88, 158.62, 179.24, 202.99,
            ],
        ],
    );
}

/// A word a line broke off alone stands at the start of its column, and at its right in a
/// paragraph read right to left.
#[test]
fn a_word_alone_on_a_wrapped_line_stands_at_the_start() {
    for (rtl, start) in [(false, 0.0), (true, 100.0 - 37.25)] {
        let mut properties = aligned(ParagraphAlignment::Just);
        properties.rtl = rtl;
        let b = body(vec![paragraph(
            properties,
            vec![set("seven photosynthesis", LATIN)],
        )]);
        let ours = lines(&b, 100.0);
        assert_eq!(ours[0].0, "seven");
        assert!((ours[0].1[0] - start).abs() < 0.1, "rtl {rtl}: {ours:.2?}");
    }
}

/// What stands behind a line's last tab is spread and all before it stays; a line whose tab
/// leaves nothing to open behind it stays as it is.
#[test]
fn a_line_opens_behind_its_last_tab() {
    let b = body(vec![paragraph(
        aligned(ParagraphAlignment::Just),
        vec![set(
            "one two\tthree four five six seven eight nine ten",
            LATIN,
        )],
    )]);
    assert_lines(
        &lines(&b, COLUMN),
        &[
            &[
                0.0, 7.75, 15.5, 27.12, 31.0, 41.12, 72.0, 75.88, 83.63, 88.26, 96.01, 118.21,
                122.09, 129.84, 137.59, 156.67, 160.55, 163.67, 170.67, 192.88, 199.88, 203.0,
            ],
            &[0.0, 7.0, 14.75, 21.75, 29.5, 41.12],
        ],
    );
    let mut stopped = aligned(ParagraphAlignment::Just);
    stopped.tab_stops = vec![TabStop {
        position: Emu::new(100 * POINT),
        alignment: TabStopAlignment::L,
    }];
    let b = body(vec![paragraph(stopped, vec![set("one\ttwo\nend", LATIN)])]);
    assert_lines(
        &lines(&b, COLUMN),
        &[&[0.0, 7.75, 15.5, 100.0, 103.88], &[0.0, 7.75]],
    );
}

/// The spaces a paragraph opens with keep their width, and so do those it ends in; those a line
/// wraps at take no room.
#[test]
fn the_spaces_at_a_lines_ends_are_not_widened() {
    let b = body(vec![
        paragraph(
            aligned(ParagraphAlignment::Just),
            vec![set(
                "one two three four five six      seven eight nine ten eleven     twelve thirteen   ",
                LATIN,
            )],
        ),
        paragraph(
            aligned(ParagraphAlignment::Just),
            vec![set(
                "   one two three four five six seven eight nine ten",
                LATIN,
            )],
        ),
    ]);
    assert_lines(
        &lines(&b, COLUMN),
        &[
            &[0.0, 7.75, 15.5, 37.33, 41.2, 51.32, 73.15],
            &[0.0, 7.0, 14.75, 21.75, 29.5, 51.16],
            &[0.0, 3.88, 14.0, 21.75, 24.88, 31.88, 43.5],
            &[11.62, 19.38, 27.13, 46.62, 50.5, 60.62, 80.12],
            &[0.0, 7.0, 14.75, 21.75, 29.5, 41.12],
        ],
    );
}

/// The room is what the bullet, the margins and the first line's indent leave of the column.
#[test]
fn a_line_fills_what_its_margins_leave() {
    let mut bulleted = aligned(ParagraphAlignment::Just);
    bulleted.bullet = Some(BulletType::Char {
        char: "•".to_owned(),
    });
    bulleted.margin_left = Some(Emu::new(342_900));
    bulleted.indent = Some(Emu::new(-228_600));
    let words = "one two three four five six seven eight nine ten eleven tw";
    let b = body(vec![paragraph(bulleted, vec![set(words, LATIN)])]);
    assert_lines(
        &lines(&b, COLUMN),
        &[
            &[27.0, 34.75, 42.5, 58.92, 62.8, 72.92, 89.35],
            &[27.0, 34.0, 41.75, 48.75, 56.5, 71.41],
            &[27.0, 30.88],
        ],
    );
    let mut indented = aligned(ParagraphAlignment::Just);
    indented.margin_left = Some(Emu::new(127_000));
    indented.margin_right = Some(Emu::new(190_500));
    indented.indent = Some(Emu::new(381_000));
    let b = body(vec![paragraph(indented, vec![set(words, LATIN)])]);
    assert_lines(
        &lines(&b, COLUMN),
        &[
            &[40.0, 47.75, 55.5, 71.38, 75.25, 85.37, 101.25],
            &[10.0, 17.0, 20.12, 40.79],
            &[10.0, 17.75, 20.88, 28.63, 35.63, 43.38, 55.0, 58.88],
        ],
    );
}

/// A block centred by `anchorCtr` whose lines fill the column is as wide as the column, so it
/// stands where the column does.
#[test]
fn a_centred_block_of_filled_lines_keeps_its_column() {
    let text = "one two three four\nfive six\nseven eight nine";
    let left_of = |alignment| {
        let mut b = body(vec![paragraph(aligned(alignment), vec![set(text, LATIN)])]);
        b.body_properties.anchor_center = true;
        lines(&b, COLUMN)[0].1[0]
    };
    assert!(left_of(ParagraphAlignment::L) > 10.0);
    assert!(left_of(ParagraphAlignment::Just).abs() < 0.01);
}

/// A box that does not wrap has no column to fill.
#[test]
fn a_body_that_does_not_wrap_spreads_nothing() {
    let text = "one two three\nfour five six";
    let drawn = |alignment| {
        let mut b = body(vec![paragraph(aligned(alignment), vec![set(text, LATIN)])]);
        b.body_properties.wrap = WrapMode::None;
        lines(&b, COLUMN)
    };
    for alignment in [ParagraphAlignment::Just, ParagraphAlignment::Dist] {
        assert_eq!(drawn(alignment), drawn(ParagraphAlignment::L));
    }
}

/// A turned body fills the length its lines run along, in every vertical writing.
#[test]
fn a_turned_line_fills_the_length_it_runs_along() {
    for vert in [
        TextVerticalType::Vert,
        TextVerticalType::Vert270,
        TextVerticalType::EaVert,
        TextVerticalType::MongolianVert,
    ] {
        let mut b = body(vec![paragraph(
            aligned(ParagraphAlignment::Dist),
            vec![set("日本語の文 one two", JAPANESE)],
        )]);
        b.body_properties.vert = vert;
        let drawn = drawn_in(&b, 60.0);
        let boxes = char_boxes(&b, &drawn);
        let (top, bottom) = boxes.iter().fold((f64::MAX, f64::MIN), |(top, bottom), c| {
            (top.min(c.rect.y), bottom.max(c.rect.bottom()))
        });
        assert_eq!(drawn.lines.len(), 1, "{vert:?}");
        assert!(top.abs() < 0.2, "{vert:?} starts at {top}");
        assert!(
            (bottom / PX_PER_PT - 180.0).abs() < 0.2,
            "{vert:?} ends at {bottom}"
        );
    }
}

/// A piece reaches over the room its characters are given: its highlight, underline and link
/// cover the spaces, and one box meets the next.
#[test]
fn a_piece_reaches_over_the_room_it_is_given() {
    let b = body(vec![paragraph(
        aligned(ParagraphAlignment::Dist),
        vec![
            set("one two ", LATIN),
            set("three", LATIN),
            set(" four", LATIN),
        ],
    )]);
    let drawn = drawn_in(&b, COLUMN);
    assert_eq!(drawn.lines.len(), 1);
    let mut pen = 0.0;
    for piece in &drawn.lines[0].pieces {
        assert!((piece.x - pen).abs() < 1e-6, "{}: {pen}", piece.text);
        pen = piece.x + piece.width;
    }
    assert!((pen / PX_PER_PT - COLUMN).abs() < 0.1, "{pen}");
    let boxes = char_boxes(&b, &drawn);
    assert_eq!(boxes.len(), "one two three four".len());
    for pair in boxes.windows(2) {
        assert!(
            (pair[0].rect.right() - pair[1].rect.x).abs() < 1e-6,
            "{pair:?}"
        );
    }
}

/// The room is the drawing's alone: a spread body is as tall, breaks where it does and shrinks as
/// far as a left-aligned one.
#[test]
fn a_spread_body_is_laid_out_as_a_left_aligned_one() {
    let drawn = |alignment, scale: f64| {
        let mut b = body(vec![
            paragraph(aligned(alignment), vec![set(PANGRAM, LATIN)]),
            paragraph(aligned(alignment), vec![set("last words", LATIN)]),
        ]);
        b.body_properties.anchor = VerticalAnchor::B;
        b.body_properties.font_scale = scale;
        let drawn = drawn_in(&b, COLUMN);
        drawn
            .lines
            .iter()
            .map(|line| {
                let text: String = line.pieces.iter().map(|p| p.text.as_str()).collect();
                (text, line.baseline, line.size_pt)
            })
            .collect::<Vec<_>>()
    };
    for scale in [1.0, 0.625] {
        for alignment in [
            ParagraphAlignment::Just,
            ParagraphAlignment::JustLow,
            ParagraphAlignment::Dist,
            ParagraphAlignment::ThaiDist,
        ] {
            assert_eq!(
                drawn(alignment, scale),
                drawn(ParagraphAlignment::L, scale),
                "{alignment:?} at {scale}"
            );
        }
    }
}

/// An Arabic word alone on a line aligned `justLow` is drawn out over the whole column: the room
/// goes into one of its joints and kashidas cover it, so the word stays joined.
#[test]
fn an_arabic_word_is_drawn_out_over_its_column_and_stays_joined() {
    let first_line = |alignment| {
        let text = "\u{648}\u{627}\u{644}\u{643}\u{631}\u{627}\u{645}\u{629} \
                    \u{648}\u{627}\u{644}\u{62D}\u{642}\u{648}\u{642}";
        let mut b = body(vec![paragraph(aligned(alignment), vec![set(text, ARABIC)])]);
        b.paragraphs[0].properties.rtl = true;
        let drawn = drawn_in(&b, 80.0);
        assert_eq!(drawn.lines.len(), 2, "a word a line");
        let mut glyphs: Vec<(f64, f64, u16)> = drawn.lines[0]
            .pieces
            .iter()
            .flat_map(|p| &p.glyphs)
            .filter(|g| g.advance > 0.0)
            .map(|g| (g.x / PX_PER_PT, (g.x + g.advance) / PX_PER_PT, g.id))
            .collect();
        glyphs.sort_by(|a, b| a.0.total_cmp(&b.0));
        glyphs
    };
    let as_it_is = first_line(ParagraphAlignment::R);
    let drawn_out = first_line(ParagraphAlignment::JustLow);
    assert!(as_it_is[0].0 > 20.0, "{as_it_is:.2?}");
    assert!(drawn_out[0].0.abs() < 0.1, "{drawn_out:.2?}");
    let end = drawn_out.iter().map(|g| g.1).fold(0.0, f64::max);
    assert!((end - 80.0).abs() < 0.1, "{drawn_out:.2?}");
    // No more is open between two letters than there was, and what is added draws one glyph.
    let widest = |glyphs: &[(f64, f64, u16)]| {
        glyphs
            .windows(2)
            .map(|pair| pair[1].0 - pair[0].1)
            .fold(0.0, f64::max)
    };
    assert!(
        widest(&drawn_out) < widest(&as_it_is) + 0.05,
        "{drawn_out:.2?}"
    );
    let mut added: Vec<u16> = drawn_out.iter().map(|g| g.2).collect();
    for (_, _, id) in &as_it_is {
        let at = added
            .iter()
            .position(|a| a == id)
            .expect("every letter is drawn");
        added.remove(at);
    }
    assert!(added.len() > 3, "{drawn_out:.2?}");
    added.dedup();
    assert_eq!(added.len(), 1, "{drawn_out:.2?}");
}
