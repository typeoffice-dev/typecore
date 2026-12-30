//! Characters boxed where the drawing draws them (SlideGlance 1's
//! `char_boxes_start_where_the_renderer_starts_the_line`,
//! `placed_lines_are_the_lines_the_renderer_draws`,
//! `char_boxes_follow_vertical_bodies_as_drawn` and
//! `char_boxes_follow_a_stacked_body_as_drawn`).

use typecore_font::text_model::{
    ParagraphProperties, TextCaps, TextVerticalType, TextWarp, WrapMode,
};

use super::*;
use crate::drawn::char_boxes::{CharBox, char_boxes};

fn boxes(body: &TextBody, frame: (f64, f64)) -> (DrawnBody, Vec<CharBox>) {
    let drawn = draw_in(body, frame, &dejavu());
    let boxes = char_boxes(body, &drawn);
    (drawn, boxes)
}

fn text(boxes: &[CharBox]) -> String {
    boxes.iter().map(|b| b.text).collect()
}

#[test]
fn every_box_starts_where_its_glyph_is_drawn_and_a_lines_boxes_meet() {
    let b = body(vec![
        paragraph(
            ParagraphProperties::default(),
            vec![run("Hello ", 18.0), run("world", 24.0)],
        ),
        paragraph(ParagraphProperties::default(), vec![run("Again", 18.0)]),
    ]);
    let (drawn, boxes) = boxes(&b, (960.0, 540.0));
    assert_eq!(text(&boxes), "Hello worldAgain");
    let firsts: Vec<(usize, usize, usize)> = boxes
        .iter()
        .map(|b| (b.paragraph, b.run, b.offset))
        .filter(|&(_, _, offset)| offset == 0 || offset == 6)
        .collect();
    assert_eq!(firsts, [(0, 0, 0), (0, 1, 6), (1, 0, 0)]);
    // Each box starts at the left edge of the glyphs its character's
    // cluster draws.
    let glyph_lefts: Vec<f64> = drawn
        .lines
        .iter()
        .flat_map(|l| &l.pieces)
        .flat_map(|p| {
            let mut starts: Vec<usize> = p.glyphs.iter().map(|g| g.cluster).collect();
            starts.dedup();
            starts
                .into_iter()
                .map(|c| {
                    p.glyphs
                        .iter()
                        .filter(|g| g.cluster == c)
                        .map(|g| g.x)
                        .fold(f64::INFINITY, f64::min)
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let box_lefts: Vec<f64> = boxes.iter().map(|b| b.rect.x).collect();
    assert_eq!(box_lefts, glyph_lefts);
    // The boxes of one line meet, and stand on its strip around its
    // baseline.
    for pair in boxes.windows(2).filter(|w| w[0].line == w[1].line) {
        assert!(
            (pair[0].rect.right() - pair[1].rect.x).abs() < 1e-9,
            "{pair:?}"
        );
    }
    for b in &boxes {
        let baseline = drawn.lines[b.line].baseline;
        assert!(b.rect.y < baseline && b.rect.bottom() > baseline, "{b:?}");
    }
    assert!((boxes[6].size - 24.0 * PX_PER_PT).abs() < 1e-9);
    // Both runs share the strip of the line's largest size.
    assert_eq!(boxes[0].rect.height, boxes[6].rect.height);
}

#[test]
fn a_wrapped_paragraph_counts_on_across_its_lines_and_the_space_it_breaks_at_has_no_box() {
    let b = body(vec![paragraph(
        ParagraphProperties::default(),
        vec![run("alpha beta gamma delta", 18.0)],
    )]);
    let (drawn, boxes) = boxes(&b, (120.0, 540.0));
    assert!(drawn.lines.len() > 1, "the paragraph wraps");
    let offsets: Vec<usize> = boxes.iter().map(|b| b.offset).collect();
    let text: Vec<char> = "alpha beta gamma delta".chars().collect();
    for b in &boxes {
        assert_eq!(b.text, text[b.offset]);
    }
    assert!(offsets.windows(2).all(|w| w[0] < w[1]), "{offsets:?}");
    let lines: Vec<usize> = boxes.iter().map(|b| b.line).collect();
    assert_eq!(lines.first(), Some(&0));
    assert_eq!(lines.last(), Some(&(drawn.lines.len() - 1)));
    // A space a line ends in is not drawn, so it has no box.
    let line_ends: Vec<&CharBox> = boxes
        .windows(2)
        .filter(|w| w[0].line != w[1].line)
        .map(|w| &w[0])
        .collect();
    assert!(line_ends.iter().all(|b| b.text != ' '), "{line_ends:?}");
}

#[test]
fn a_tab_is_one_box_and_a_capital_counts_as_the_letter_it_draws() {
    let mut b = body(vec![paragraph(
        ParagraphProperties::default(),
        vec![run("a\tb", 18.0), run("cd", 18.0)],
    )]);
    b.body_properties.wrap = WrapMode::None;
    b.paragraphs[0].runs[1].properties.caps = Some(TextCaps::All);
    let (drawn, boxes) = boxes(&b, (960.0, 540.0));
    assert_eq!(text(&boxes), "a\tbcd", "the body's own characters");
    assert_eq!(
        boxes.iter().map(|b| b.offset).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4]
    );
    let tab = boxes[1];
    let piece = &drawn.lines[0].pieces[0];
    assert_eq!(piece.text, "a    b", "the drawing's tab");
    assert!(tab.rect.width > boxes[0].rect.width * 2.0, "{tab:?}");
    assert!((tab.rect.right() - boxes[2].rect.x).abs() < 1e-9);
}

/// `\u{df}` keeps its letter in small capitals and a ligature is drawn as its first letter's
/// capital, so each is one box of the character it is written as.
#[test]
fn small_capitals_have_a_box_for_each_character_written() {
    let written = "Stra\u{df}e \u{fb01}x";
    let mut b = body(vec![paragraph(
        ParagraphProperties::default(),
        vec![run(written, 18.0)],
    )]);
    b.paragraphs[0].runs[0].properties.caps = Some(TextCaps::Small);
    let (_, boxes) = boxes(&b, (960.0, 540.0));
    assert_eq!(text(&boxes), written);
}

#[test]
fn a_vertical_bodys_boxes_run_down_its_column() {
    let mut b = body(vec![paragraph(
        ParagraphProperties::default(),
        vec![run("Down", 18.0)],
    )]);
    b.body_properties.vert = TextVerticalType::Vert;
    let (drawn, boxes) = boxes(&b, (200.0, 400.0));
    assert_eq!(text(&boxes), "Down");
    // Turned a quarter: the column is as wide as the line's strip and each
    // character as tall as its advance.
    for pair in boxes.windows(2) {
        assert!((pair[0].rect.x - pair[1].rect.x).abs() < 1e-9, "one column");
        assert!(
            (pair[0].rect.bottom() - pair[1].rect.y).abs() < 1e-9,
            "{pair:?}"
        );
    }
    let unturned = draw_in(
        &body(vec![paragraph(
            ParagraphProperties::default(),
            vec![run("Down", 18.0)],
        )]),
        (400.0, 200.0),
        &dejavu(),
    );
    let line = &unturned.lines[0];
    assert!((boxes[0].rect.width - 1.2 * line.size_pt * PX_PER_PT).abs() < 1e-9);
    assert_ne!(drawn.turn, typecore_draw::Affine::IDENTITY);
}

#[test]
fn a_stacked_bodys_offsets_count_its_own_characters() {
    let mut b = body(vec![paragraph(
        ParagraphProperties::default(),
        vec![run("AB", 18.0), run("C", 18.0)],
    )]);
    b.body_properties.vert = TextVerticalType::WordArtVert;
    b.body_properties.wrap = WrapMode::None;
    let (_, boxes) = boxes(&b, (200.0, 400.0));
    assert_eq!(text(&boxes), "ABC");
    assert_eq!(
        boxes.iter().map(|b| (b.run, b.offset)).collect::<Vec<_>>(),
        [(0, 0), (0, 1), (1, 2)],
        "the breaks the stacking puts between them are not counted"
    );
    let lines: Vec<usize> = boxes.iter().map(|b| b.line).collect();
    assert!(lines.windows(2).all(|w| w[0] < w[1]), "a line each");
    assert!(boxes[0].rect.y < boxes[1].rect.y, "down the column");
}

#[test]
fn a_warped_body_has_no_boxes() {
    let mut b = body(vec![paragraph(
        ParagraphProperties::default(),
        vec![run("Arch", 18.0)],
    )]);
    b.body_properties.prst_tx_warp = Some(TextWarp {
        preset: "textArchUp".to_owned(),
        adjust_values: Default::default(),
        from_word_art: false,
    });
    let (_, boxes) = boxes(&b, (300.0, 200.0));
    assert!(boxes.is_empty());
}
