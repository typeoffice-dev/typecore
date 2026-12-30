//! `wordArtVert`: characters stacked upright in columns (SlideGlance 1's
//! `text/stacked.rs` tests and the stacked `text/path_mode` tests).

use typecore_font::text_model::{
    ParagraphAlignment, ParagraphProperties, TextVerticalType, VerticalAnchor, WrapMode,
};
use typecore_font::{FontStyle, Kinsoku};

use super::*;
use crate::drawn::layout::is_stacked;
use crate::drawn::stacked::{
    CellPx, ColumnCells, StackedColumns, cell_of_column, cell_px, hangs, stacked_body,
    stacked_words,
};

fn stacked(runs: Vec<&str>) -> TextBody {
    let mut b = body(vec![paragraph(
        ParagraphProperties::default(),
        runs.into_iter().map(|t| run(t, 18.0)).collect(),
    )]);
    b.body_properties.vert = TextVerticalType::WordArtVert;
    b.body_properties.wrap = WrapMode::None;
    b
}

#[test]
fn every_character_takes_a_line_and_runs_never_share_one() {
    let s = stacked_body(&stacked(vec!["ab", "", "c\nd"]));
    let texts: Vec<&str> = s.paragraphs[0]
        .runs
        .iter()
        .map(|r| r.text.as_str())
        .collect();
    assert_eq!(texts, vec!["a\nb", "", "\nc\nd"]);
    assert_eq!(s.body_properties.vert, TextVerticalType::WordArtVert);
    assert_eq!(stacked_body(&s), s, "stacking twice changes nothing");
    assert_eq!(s.body_properties.wrap, WrapMode::Square);
}

/// The properties of a run in DejaVu Sans.
fn dejavu_run() -> RunProperties {
    run("H", 18.0).properties
}

fn cell(pitch: f64, descent: f64) -> CellPx {
    CellPx {
        pitch,
        descent,
        across: pitch,
    }
}

/// The columns PowerPoint draws for Malgun Gothic in a box 614.4 px tall
/// (corpus `vertical-wordArtVert`): a 24 pt title column of two characters
/// pitched 49.6 px, then 18 pt text pitched 37.25 px, sixteen to a column.
#[test]
fn characters_flow_into_columns_left_to_right() {
    let mut columns = StackedColumns::new(614.4);
    assert!(!columns.place(cell(49.6, 8.0), true, false));
    assert!((columns.baseline() - 41.6).abs() < 1e-9);
    assert!(!columns.place(cell(49.6, 8.0), false, false));
    assert!((columns.baseline() - 91.2).abs() < 1e-9);
    let mut opened = Vec::new();
    for i in 0..20 {
        if columns.place(cell(37.25, 6.0), i == 0, false) {
            opened.push((i, columns.x(), columns.baseline()));
        }
    }
    assert_eq!(opened, [(0, 49.6, 31.25), (16, 86.85, 31.25)]);
}

#[test]
fn a_character_that_may_not_open_a_column_hangs() {
    let mut columns = StackedColumns::new(100.0);
    for _ in 0..4 {
        assert!(!columns.place(cell(25.0, 5.0), false, false));
    }
    assert!(!columns.place(cell(25.0, 5.0), false, true), "hangs");
    assert!((columns.baseline() - 120.0).abs() < 1e-9);
    assert!(
        columns.place(cell(25.0, 5.0), false, false),
        "the next opens a column"
    );
}

/// The full stop and the comma of each CJK script may not open a column,
/// and an ideograph or a Hangul syllable may (CJK equality).
#[test]
fn closing_punctuation_hangs_in_every_cjk_script() {
    let rules = Kinsoku::default();
    for lang in ["ja-JP", "ko-KR", "zh-CN", "zh-TW"] {
        let props = RunProperties {
            lang: Some(lang.to_owned()),
            ..RunProperties::default()
        };
        for mark in ["\u{3002}", "\u{3001}", "\u{FF0C}"] {
            assert!(hangs(mark, &props, &rules), "{lang} {mark}");
        }
        for letter in ["\u{5B57}", "\u{D55C}"] {
            assert!(!hangs(letter, &props, &rules), "{lang} {letter}");
        }
    }
}

#[test]
fn a_mark_steps_by_its_own_advance() {
    let measurer = HeuristicTextMeasurer;
    let props = RunProperties::default();
    let style = FontStyle::default();
    let face = cell_px(&measurer, "\u{65E5}", &props, 18.0);
    for mark in ["「", "、", "。", "（", "《", "【", "ー", "～", "［", "｛"] {
        let c = cell_px(&measurer, mark, &props, 18.0);
        let own = measurer.measure_upright_advance(mark, 18.0, style, &props, None);
        assert!((c.pitch - own).abs() < 1e-9, "{mark}: {c:?}");
        assert!((c.across - face.across).abs() < 1e-9, "{mark}: {c:?}");
    }
    for mark in ["…", "‥", "―"] {
        let c = cell_px(&measurer, mark, &props, 18.0);
        let width = measurer.measure_run_width(mark, 18.0, style, &props, None);
        assert!((c.pitch - width).abs() < 1e-9, "{mark}: {c:?}");
    }
    for character in ["，", "・", "！", "？", "日", "한", "字", ""] {
        assert_eq!(
            cell_px(&measurer, character, &props, 18.0),
            face,
            "{character}"
        );
    }
}

#[test]
fn a_short_cell_keeps_the_columns_width() {
    let short = CellPx {
        pitch: 24.0,
        descent: 8.0,
        across: 40.0,
    };
    let mut columns = StackedColumns::new(600.0);
    columns.place(cell(40.0, 8.0), true, false);
    columns.place(short, false, false);
    assert!((columns.baseline() - 56.0).abs() < 1e-9);
    assert!((columns.x_for(24.0) - 8.0).abs() < 1e-9);
    let mut opened = StackedColumns::new(600.0);
    opened.place(short, true, false);
    assert!((opened.x_for(24.0) - 8.0).abs() < 1e-9);
}

#[test]
fn a_character_stands_centred_across_its_column() {
    let mut columns = StackedColumns::new(600.0);
    columns.place(cell(40.0, 8.0), true, false);
    assert!((columns.x_for(24.0) - 8.0).abs() < 1e-9);
    columns.place(cell(30.0, 6.0), true, false);
    assert!((columns.x_for(10.0) - 50.0).abs() < 1e-9);
}

#[test]
fn only_the_word_art_verts_stack() {
    assert!(is_stacked(TextVerticalType::WordArtVert));
    assert!(is_stacked(TextVerticalType::WordArtVertRtl));
    for vert in [
        TextVerticalType::Horz,
        TextVerticalType::Vert,
        TextVerticalType::Vert270,
        TextVerticalType::EaVert,
        TextVerticalType::MongolianVert,
    ] {
        assert!(!is_stacked(vert), "{vert:?}");
    }
}

/// The characters of `text` a table cell's stacked columns `height` by `width` pt draw,
/// each with its column's left edge, 12 pt Calibri's 17.08 pt cells
/// ([`typecore_font::stacked_cell_of`]).
fn cell_columns(text: &str, height: f64, width: f64, rtl: bool) -> Vec<(char, f64)> {
    const PITCH: f64 = 17.08;
    let chars: Vec<String> = text.chars().map(String::from).collect();
    let lines: Vec<(&str, f64)> = chars.iter().map(|c| (c.as_str(), PITCH)).collect();
    let words = stacked_words(&lines);
    let mut columns = StackedColumns::new(height)
        .across(width, rtl)
        .taking_words(true);
    let mut out = Vec::new();
    for (i, (c, word)) in chars.iter().zip(words).enumerate() {
        let cell = CellPx {
            pitch: PITCH,
            descent: 3.0,
            across: PITCH,
        };
        columns.place_in_words(cell, i == 0, false, word);
        if columns.shows() && c != " " {
            out.push((c.chars().next().unwrap_or(' '), columns.x()));
        }
    }
    out
}

/// PowerPoint 16.113.4 for Mac stacked a table cell's words a column each, 17 pt apart,
/// and left out the columns whose left edge stands past the text area
/// (`testing/powerpoint-probes/vrt-variants`, `wordart-vert-cells`): a cell 127.8 pt tall
/// and 53.1 pt wide between its margins drew `vert`, `over`, `three` and `rows,`; one
/// lower than a character drew `turn` a letter a column, and `tur` right to left.
#[test]
fn a_stacked_table_cell_stands_a_word_a_column_and_cuts_what_starts_past_it() {
    let text = "vert over three rows, past what they declare";
    let drawn = cell_columns(text, 127.8, 53.1, false);
    let column = |k: usize| -> String {
        let x = 17.08 * k as f64;
        drawn
            .iter()
            .filter(|(_, at)| (at - x).abs() < 0.01)
            .map(|(c, _)| *c)
            .collect()
    };
    assert_eq!(
        [column(0), column(1), column(2), column(3)],
        ["vert", "over", "three", "rows,"].map(String::from)
    );
    assert_eq!(drawn.len(), 4 + 4 + 5 + 5);
    let low: String = cell_columns("turned text that breaks", 10.8, 53.1, false)
        .iter()
        .map(|(c, _)| *c)
        .collect();
    assert_eq!(low, "turn");
    let rtl = cell_columns("turned text that breaks", 10.8, 53.1, true);
    let letters: String = rtl.iter().map(|(c, _)| *c).collect();
    assert_eq!(letters, "tur");
    assert!(rtl[0].1 > rtl[1].1 && rtl[1].1 > rtl[2].1, "{rtl:?}");
}

/// A stacked box stacks its characters upright in one column: the two `H`s
/// share their x and the second stands one of the face's cells below the
/// first, and nothing turns.
#[test]
fn a_word_art_vert_box_stacks_its_glyphs_in_one_upright_column() {
    let measurer = dejavu();
    let drawn = draw_in(&stacked(vec!["HH"]), (960.0, 540.0), &measurer);
    assert_eq!(drawn.turn, typecore_draw::Affine::IDENTITY);
    let all = pieces(&drawn);
    assert_eq!(all.len(), 2);
    assert!((all[0].glyphs[0].x - all[1].glyphs[0].x).abs() < 0.01);
    let pitch = measurer.stacked_cell("H", &dejavu_run()).pitch * 18.0 * PX_PER_PT;
    assert!((all[1].baseline - all[0].baseline - pitch).abs() < 0.01);
}

/// A stacked column holds as many characters as the box's height does and
/// the next opens a column to the right, back at the top: in a box 70 px
/// tall, cells of 32.6 px hold two, so the third `H` stands one cell right
/// of the first at the first's height.
#[test]
fn a_word_art_vert_box_flows_its_characters_into_columns() {
    let measurer = dejavu();
    let mut body = stacked(vec!["HHH"]);
    body.body_properties.wrap = WrapMode::Square;
    let drawn = draw_in(&body, (960.0, 70.0), &measurer);
    let all = pieces(&drawn);
    assert_eq!(all.len(), 3);
    let pitch = measurer.stacked_cell("H", &dejavu_run()).pitch * 18.0 * PX_PER_PT;
    assert!(2.0 * pitch < 70.0 && 3.0 * pitch > 70.0, "{pitch}");
    assert!((all[2].glyphs[0].x - all[0].glyphs[0].x - pitch).abs() < 0.01);
    assert!((all[2].baseline - all[0].baseline).abs() < 0.01);
}

/// A stacked box that does not wrap stands each paragraph in one column however short
/// the box (PowerPoint 16.114, `testing/powerpoint-probes/autofit`, `wordArtVert`
/// `wrap="none"`): `HHH` in a box 70 px tall keeps its three `H`s in one column, one cell
/// apart, and a second paragraph opens the second column; the columns are recorded.
#[test]
fn a_word_art_vert_box_that_does_not_wrap_keeps_a_paragraph_in_one_column() {
    let measurer = dejavu();
    let mut body = stacked(vec!["HHH"]);
    body.paragraphs.push(paragraph(
        ParagraphProperties::default(),
        vec![run("H", 18.0)],
    ));
    let drawn = draw_in(&body, (960.0, 70.0), &measurer);
    let all = pieces(&drawn);
    assert_eq!(all.len(), 4);
    let pitch = measurer.stacked_cell("H", &dejavu_run()).pitch * 18.0 * PX_PER_PT;
    assert!((all[2].glyphs[0].x - all[0].glyphs[0].x).abs() < 0.01);
    assert!((all[2].baseline - all[0].baseline - 2.0 * pitch).abs() < 0.01);
    assert!((all[3].glyphs[0].x - all[0].glyphs[0].x - pitch).abs() < 0.01);
    assert_eq!(drawn.stacked.len(), 2, "{:?}", drawn.stacked);
    assert!((drawn.stacked[0].length - 3.0 * pitch).abs() < 1e-9);
    assert_eq!((drawn.stacked[1].paragraph, drawn.stacked[1].line), (1, 0));
}

/// The baselines of `drawn`'s glyphs, column by column: each piece's x and baseline.
fn placed(drawn: &DrawnBody) -> Vec<(f64, f64)> {
    pieces(drawn)
        .iter()
        .map(|p| (p.glyphs[0].x, p.baseline))
        .collect()
}

/// A stacked column stands along its length by its paragraph's alignment: `r` ends it at
/// the foot of the box, `ctr` centres it, the column running above the box when longer
/// (PowerPoint 16.114, `Flow::align_stacked`).
#[test]
fn a_stacked_column_stands_by_its_paragraphs_alignment() {
    let measurer = dejavu();
    let cell = cell_px(&measurer, "H", &dejavu_run(), 18.0);
    let at = |alignment: Option<ParagraphAlignment>, height: f64| {
        let mut body = stacked(vec!["HHH"]);
        body.paragraphs[0].properties.alignment = alignment;
        placed(&draw_in(&body, (960.0, height), &measurer))
    };
    let top = at(None, 200.0);
    assert!(
        (top[0].1 - (cell.pitch - cell.descent)).abs() < 0.01,
        "{top:?}"
    );
    let end = at(Some(ParagraphAlignment::R), 200.0);
    assert!((end[2].1 - (200.0 - cell.descent)).abs() < 0.01, "{end:?}");
    let spare = 200.0 - 3.0 * cell.pitch;
    let middle = at(Some(ParagraphAlignment::Ctr), 200.0);
    assert!(
        (middle[0].1 - top[0].1 - spare / 2.0).abs() < 0.01,
        "{middle:?}"
    );
    // In a box shorter than the column, which does not wrap, the column runs above it.
    let above = at(Some(ParagraphAlignment::R), 40.0);
    assert!(
        (above[2].1 - (40.0 - cell.descent)).abs() < 0.01,
        "{above:?}"
    );
    assert!(above[0].1 < 0.0, "{above:?}");
}

/// The columns of a box 180 pt tall stand their cells where PowerPoint 16.114 stood them, 14 pt
/// Arial in cells of 18.24 pt and Malgun Gothic in cells of 21.72 pt
/// (`testing/powerpoint-probes/line-ends`): `dist` puts the same room after every cell, a column's
/// last left out, `just` after the spaces among Latin words and after every cell of Korean ones,
/// and none in the paragraph's last column.
#[test]
fn a_stacked_column_fills_the_box_by_its_paragraphs_alignment() {
    let set = |alignment, (text, lang): (&str, &str), ends_paragraph| {
        let pitch = if lang == "ko-KR" { 21.72 } else { 18.24 };
        let first = if lang == "ko-KR" { 18.04 } else { 14.04 };
        let props = RunProperties {
            lang: Some(lang.to_owned()),
            ..RunProperties::default()
        };
        let mut cells = ColumnCells::new(Some(alignment));
        for ch in text.chars() {
            cells.push(cell_of_column(Some(ch), cell(pitch, 4.0), 14.0, &props));
        }
        let length = pitch * text.chars().count() as f64;
        cells
            .moves(180.0, length, (true, ends_paragraph))
            .iter()
            .enumerate()
            .map(|(i, (dy, _))| first + pitch * i as f64 + dy)
            .collect::<Vec<_>>()
    };
    let stands = |ours: Vec<f64>, read: &[(usize, f64)]| {
        for &(cell, y) in read {
            assert!(
                (ours[cell] - y).abs() < 0.3,
                "cell {cell} at {y}: {ours:.2?}"
            );
        }
    };
    let (just, dist) = (ParagraphAlignment::Just, ParagraphAlignment::Dist);
    for alignment in [
        just,
        ParagraphAlignment::JustLow,
        ParagraphAlignment::ThaiDist,
    ] {
        stands(
            set(alignment, ("one two ", "en-US"), false),
            &[(0, 14.04), (1, 32.28), (2, 50.52), (4, 139.32), (6, 175.8)],
        );
        stands(
            set(alignment, ("four five", "en-US"), true),
            &[(3, 68.76), (5, 105.24)],
        );
    }
    stands(
        set(just, ("three ", "en-US"), false),
        &[(0, 14.04), (4, 87.0)],
    );
    stands(
        set(dist, ("one two ", "en-US"), false),
        &[(0, 13.92), (1, 41.04), (2, 67.92), (4, 121.92), (6, 175.68)],
    );
    stands(
        set(dist, ("three ", "en-US"), false),
        &[(0, 13.92), (1, 54.48), (2, 94.8), (3, 135.36), (4, 175.68)],
    );
    stands(
        set(dist, ("six", "en-US"), true),
        &[(0, 13.92), (1, 94.8), (2, 175.68)],
    );
    stands(
        set(just, ("모든 국민은 법", "ko-KR"), false),
        &[
            (0, 18.04),
            (1, 40.6),
            (3, 85.96),
            (4, 108.52),
            (5, 131.08),
            (7, 176.2),
        ],
    );
    stands(
        set(just, ("누구든지 성별", "ko-KR"), true),
        &[(1, 39.76), (6, 148.36)],
    );
    stands(
        set(dist, ("누구든지 성별", "ko-KR"), true),
        &[(1, 44.44), (2, 70.84), (3, 97.24), (5, 149.8), (6, 176.2)],
    );
}

/// A mark that hangs starts at the foot of a column that is spread, what stands before it filling
/// the column.
#[test]
fn a_mark_hanging_past_a_spread_column_starts_at_its_foot() {
    let props = RunProperties {
        lang: Some("ja-JP".to_owned()),
        ..RunProperties::default()
    };
    let mut cells = ColumnCells::new(Some(ParagraphAlignment::Just));
    for ch in "いる。".chars() {
        cells.push(cell_of_column(Some(ch), cell(20.0, 4.0), 14.0, &props));
    }
    let moves = cells.moves(50.0, 60.0, (true, false));
    assert_eq!(moves, [(0.0, 5.0), (5.0, 5.0), (10.0, 0.0)]);
}

/// The columns of a stacked body hold what they held, each spread over the box's height, and a
/// column that does not wrap is not spread.
#[test]
fn a_stacked_body_spreads_its_columns_as_drawn() {
    let measurer = dejavu();
    let cell = cell_px(&measurer, "H", &dejavu_run(), 18.0);
    let at = |alignment, wrap| {
        let mut body = stacked(vec!["HHHHH"]);
        body.paragraphs[0].properties.alignment = Some(alignment);
        body.body_properties.wrap = wrap;
        placed(&draw_in(&body, (960.0, 3.5 * cell.pitch), &measurer))
    };
    let left = at(ParagraphAlignment::L, WrapMode::Square);
    let spread = at(ParagraphAlignment::Dist, WrapMode::Square);
    let columns = |of: &[(f64, f64)]| of.iter().map(|(x, _)| *x).collect::<Vec<_>>();
    assert_eq!(columns(&left), columns(&spread));
    let foot = 3.5 * cell.pitch - cell.descent;
    for (first, last) in [(0, 2), (3, 4)] {
        assert_eq!(left[first].1, spread[first].1);
        assert!((spread[last].1 - foot).abs() < 0.01, "{spread:?}");
    }
    assert!((spread[1].1 - left[1].1 - 0.25 * cell.pitch).abs() < 0.01);
    assert_eq!(
        at(ParagraphAlignment::Dist, WrapMode::None),
        at(ParagraphAlignment::L, WrapMode::None)
    );
}

/// A stacked box's anchor moves its columns across the box: `b` to its right edge and
/// `ctr` to its middle, and for `wordArtVertRtl`, whose columns start at the right, to
/// its left edge and its middle; the columns' top stays put (PowerPoint 16.114,
/// `Flow::anchor_stacked`).
#[test]
fn a_stacked_boxs_anchor_moves_its_columns_across() {
    let measurer = dejavu();
    let cell = cell_px(&measurer, "H", &dejavu_run(), 18.0);
    let at = |vert: TextVerticalType, anchor: VerticalAnchor| {
        let mut body = stacked(vec!["HH"]);
        body.paragraphs.push(paragraph(
            ParagraphProperties::default(),
            vec![run("H", 18.0)],
        ));
        body.body_properties.vert = vert;
        body.body_properties.anchor = anchor;
        let drawn = draw_in(&body, (400.0, 200.0), &measurer);
        let p = placed(&drawn);
        let left = p.iter().map(|(x, _)| *x).fold(f64::INFINITY, f64::min);
        (left, p[0].1)
    };
    let spare = 400.0 - 2.0 * cell.across;
    let (left_t, top_t) = at(TextVerticalType::WordArtVert, VerticalAnchor::T);
    let (left_b, top_b) = at(TextVerticalType::WordArtVert, VerticalAnchor::B);
    let (left_c, _) = at(TextVerticalType::WordArtVert, VerticalAnchor::Ctr);
    assert!((left_b - left_t - spare).abs() < 0.01, "{left_t} {left_b}");
    assert!(
        (left_c - left_t - spare / 2.0).abs() < 0.01,
        "{left_t} {left_c}"
    );
    assert!((top_b - top_t).abs() < 0.01, "{top_t} {top_b}");
    let (rtl_t, _) = at(TextVerticalType::WordArtVertRtl, VerticalAnchor::T);
    let (rtl_b, _) = at(TextVerticalType::WordArtVertRtl, VerticalAnchor::B);
    assert!((rtl_t - left_b).abs() < 0.01, "{rtl_t} {left_b}");
    assert!((rtl_b - left_t).abs() < 0.01, "{rtl_b} {left_t}");
}
