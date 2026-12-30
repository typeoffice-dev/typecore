//! What a selection, a composition and a deletion around the caret cover.

use typecore_font::text_model::ParagraphAlignment;

use super::*;
use crate::editing::TextSpan;
use crate::writing::Direction;

fn range(a: (usize, usize), b: (usize, usize)) -> TextSpan {
    TextSpan::between(TextPos::new(a.0, a.1), TextPos::new(b.0, b.1))
}

#[test]
fn a_selection_is_one_box_a_line_across_its_strip() {
    for (script, lang, text) in SCRIPTS {
        for vert in VERTS {
            let b = body(vec![paragraph(vec![run(text, lang)])], vert);
            let e = edit(&b, frame(vert, 120.0));
            let n = text.chars().count();
            let rects = e.selection_rects(range((0, 0), (0, n)));
            let lines = e.lines.len();
            assert_eq!(rects.len(), lines, "{script} {vert:?}");
            for (r, line) in rects.iter().zip(0..) {
                assert_eq!(r.line, line);
                let caret = e.caret(TextPos::new(0, 0)).expect("a caret");
                let bounds = r.quad.bounds();
                // Across, each box covers its line's whole strip.
                let (across, strip) = match vert {
                    TextVerticalType::Horz => (bounds.height, caret.to.y - caret.from.y),
                    _ => (bounds.width, caret.to.x - caret.from.x),
                };
                assert!((across - strip).abs() < 1e-6, "{script} {vert:?} {r:?}");
            }
            assert!(e.selection_rects(range((0, 2), (0, 2))).is_empty());
            let one = e.selection_rects(range((0, 1), (0, 2)));
            assert_eq!(one.len(), 1, "{script} {vert:?}");
            let (c1, c2) = (
                e.caret(TextPos::new(0, 1)).expect("a caret"),
                e.caret(TextPos::new(0, 2)).expect("a caret"),
            );
            let bounds = one[0].quad.bounds();
            let (low, high) = match vert {
                TextVerticalType::Horz => (c1.from.x.min(c2.from.x), c1.from.x.max(c2.from.x)),
                _ => (c1.from.y.min(c2.from.y), c1.from.y.max(c2.from.y)),
            };
            let (from, to) = match vert {
                TextVerticalType::Horz => (bounds.x, bounds.right()),
                _ => (bounds.y, bounds.bottom()),
            };
            assert!(
                (from - low).abs() < 1e-6 && (to - high).abs() < 1e-6,
                "{script} {vert:?}"
            );
        }
    }
}

/// A selection of a line spread over its column covers the column: one box from its first letter
/// to its last, the room between them in it.
#[test]
fn a_selection_of_a_spread_line_covers_its_column() {
    for (script, lang, text) in SCRIPTS {
        for vert in [
            TextVerticalType::Horz,
            TextVerticalType::Vert,
            TextVerticalType::EaVert,
        ] {
            let mut b = body(vec![paragraph(vec![run(text, lang)])], vert);
            b.paragraphs[0].properties.alignment = Some(ParagraphAlignment::Dist);
            let e = edit(&b, frame(vert, 125.0));
            let n = text.chars().count();
            let rects = e.selection_rects(range((0, 0), (0, n)));
            assert_eq!(rects.len(), e.lines.len(), "{script} {vert:?}");
            for r in rects {
                let bounds = r.quad.bounds();
                let (start, long) = match vert {
                    TextVerticalType::Horz => (bounds.x, bounds.width),
                    _ => (bounds.y, bounds.height),
                };
                let what = format!("{script} {vert:?} line {}: {bounds:?}", r.line);
                let letters = e.paragraphs[0].slots.iter().filter(|s| s.line == r.line);
                if letters.count() == 1 {
                    // A letter alone has no room to share and stands in the middle.
                    assert!((start + long / 2.0 - 62.5).abs() < 0.2, "{what}");
                    continue;
                }
                // The space a line wraps at is selected with it, past the column.
                let past = if text.contains(' ') { 8.0 } else { 0.2 };
                assert!(
                    start.abs() < 0.2 && (-0.2..past).contains(&(long - 125.0)),
                    "{what}"
                );
            }
        }
    }
}

/// The length a paragraph takes with none of its lines broken holds nothing of the room an
/// alignment spreads over them.
#[test]
fn a_spread_paragraph_is_as_long_unbroken_as_a_left_aligned_one() {
    for (script, lang, text) in SCRIPTS {
        let unbroken = |alignment, along: f64| {
            let mut b = body(
                vec![paragraph(vec![run(text, lang)])],
                TextVerticalType::Horz,
            );
            b.paragraphs[0].properties.alignment = Some(alignment);
            edit(&b, frame(TextVerticalType::Horz, along)).unbroken()
        };
        let whole = unbroken(ParagraphAlignment::L, 125.0);
        for alignment in [ParagraphAlignment::Just, ParagraphAlignment::Dist] {
            for along in [125.0, 2000.0] {
                let ours = unbroken(alignment, along);
                assert!(
                    (ours - whole).abs() < 1e-6,
                    "{script} {alignment:?}: {ours} beside {whole}"
                );
            }
        }
    }
}

#[test]
fn a_selection_over_both_directions_is_a_box_for_each_run() {
    let text = "ab \u{05D0}\u{05D1}\u{05D2} cd";
    let mut b = body(
        vec![paragraph(vec![run(text, "en-US")])],
        TextVerticalType::Horz,
    );
    b.paragraphs[0].runs[0].properties.lang = None;
    let e = EditBody::new(&b, &drawn(&b, (600.0, 200.0), &dejavu()));
    let rects = e.selection_rects(range((0, 1), (0, 5)));
    let directions: Vec<Direction> = rects.iter().map(|r| r.direction).collect();
    assert_eq!(
        directions,
        [Direction::LeftToRight, Direction::RightToLeft],
        "{rects:?}"
    );
}

#[test]
fn a_composition_is_underlined_and_its_clause_marked() {
    for (script, lang, text) in SCRIPTS {
        for vert in VERTS {
            let b = body(vec![paragraph(vec![run(text, lang)])], vert);
            let e = edit(&b, frame(vert, 2000.0));
            let marks = e.composition_marks(range((0, 1), (0, 5)), Some(range((0, 2), (0, 4))));
            let active: Vec<bool> = marks.iter().map(|m| m.active).collect();
            assert_eq!(active, [false, true, false], "{script} {vert:?}");
            let caret = e.caret(TextPos::new(0, 1)).expect("a caret");
            for m in &marks {
                match vert {
                    TextVerticalType::Horz => {
                        assert_eq!(m.from.y, m.to.y);
                        assert!(m.from.y > caret.from.y && m.from.y < caret.to.y, "{m:?}");
                    }
                    _ => {
                        assert_eq!(m.from.x, m.to.x);
                        assert_eq!(m.from.x, caret.from.x.max(caret.to.x), "{script} {vert:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_characters_around_a_caret_cross_a_paragraph_end_as_one() {
    let b = body(
        vec![
            paragraph(vec![run("한국어", "ko-KR")]),
            paragraph(vec![run("日本語", "ja-JP")]),
        ],
        TextVerticalType::Horz,
    );
    let e = edit(&b, (2000.0, 400.0));
    assert_eq!(
        e.surrounding(TextPos::new(1, 1), 2, 1),
        range((0, 3), (1, 2))
    );
    assert_eq!(
        e.surrounding(TextPos::new(0, 1), 5, 9),
        range((0, 0), (1, 3))
    );
    assert_eq!(
        e.surrounding(TextPos::new(0, 3), 0, 1),
        range((0, 3), (1, 0))
    );
}

#[test]
fn the_text_of_a_span_joins_paragraphs_and_line_breaks_by_line_feeds() {
    let b = body(
        vec![
            paragraph(vec![run("Revenue grew", "en-US")]),
            paragraph(vec![run("Costs\u{b}fell", "en-US")]),
        ],
        TextVerticalType::Horz,
    );
    let e = edit(&b, frame(TextVerticalType::Horz, 400.0));
    assert_eq!(e.text(range((0, 8), (1, 8))), "grew\nCosts\nfe");
    assert_eq!(e.text(range((1, 2), (1, 4))), "st");
    assert_eq!(e.text(range((0, 3), (0, 3))), "");
    assert_eq!(
        e.text(range((0, 0), (9, 99))),
        "Revenue grew\nCosts\nfell",
        "clamped"
    );
}
