//! What a selection, a composition and a deletion around the caret cover.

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
