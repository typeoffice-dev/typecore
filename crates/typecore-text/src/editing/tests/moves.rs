//! Where a caret moves.

use super::*;
use crate::editing::{Affinity, Cursor, Heading, Unit};

fn step(e: &EditBody, pos: TextPos, unit: Unit, heading: Heading) -> TextPos {
    e.move_caret(Cursor::from(pos), unit, heading).pos
}

#[test]
fn a_grapheme_step_crosses_a_cluster_whole_and_a_paragraph_end() {
    for (script, lang, text) in SCRIPTS {
        let b = body(
            vec![
                paragraph(vec![run(text, lang)]),
                paragraph(vec![run(text, lang)]),
            ],
            TextVerticalType::Horz,
        );
        let e = edit(&b, (2000.0, 400.0));
        let n = text.chars().count();
        let mut at = TextPos::new(0, 0);
        for i in 1..=n {
            at = step(&e, at, Unit::Grapheme, Heading::Forward);
            assert_eq!(at, TextPos::new(0, i), "{script}");
        }
        assert_eq!(
            step(&e, at, Unit::Grapheme, Heading::Forward),
            TextPos::new(1, 0)
        );
        assert_eq!(
            step(&e, TextPos::new(1, 0), Unit::Grapheme, Heading::Backward),
            at
        );
        // Left to right: the right arrow reads forward.
        assert_eq!(
            step(&e, TextPos::new(0, 2), Unit::Grapheme, Heading::Right),
            TextPos::new(0, 3),
            "{script}"
        );
        assert_eq!(
            step(&e, TextPos::new(0, 2), Unit::Grapheme, Heading::Left),
            TextPos::new(0, 1),
            "{script}"
        );
    }
    // A syllable written as its three jamo is one grapheme.
    let b = body(
        vec![paragraph(vec![run("\u{1112}\u{1161}\u{11AB}글", "ko-KR")])],
        TextVerticalType::Horz,
    );
    let e = edit(&b, (2000.0, 400.0));
    assert_eq!(
        step(&e, TextPos::new(0, 0), Unit::Grapheme, Heading::Forward),
        TextPos::new(0, 3)
    );
    assert_eq!(
        step(&e, TextPos::new(0, 4), Unit::Grapheme, Heading::Backward),
        TextPos::new(0, 3)
    );
    assert_eq!(
        step(&e, TextPos::new(0, 3), Unit::Grapheme, Heading::Backward),
        TextPos::new(0, 0)
    );
}

#[test]
fn the_arrows_step_right_to_left_text_as_it_is_shown() {
    let text = "ab \u{05D0}\u{05D1}\u{05D2} cd";
    let mut b = body(
        vec![paragraph(vec![run(text, "en-US")])],
        TextVerticalType::Horz,
    );
    b.paragraphs[0].runs[0].properties.lang = None;
    let e = EditBody::new(&b, &drawn(&b, (600.0, 200.0), &dejavu()));
    // Inside the Hebrew word the right arrow reads back toward the alef.
    let x = |pos| e.caret(pos).expect("a caret").from.x;
    let from = TextPos::new(0, 5);
    let right = step(&e, from, Unit::Grapheme, Heading::Right);
    assert!(x(right) > x(from), "{right:?}");
    assert!(
        right.offset < from.offset,
        "right is back in Hebrew: {right:?}"
    );
    let left = step(&e, from, Unit::Grapheme, Heading::Left);
    assert!(x(left) < x(from) && left.offset > from.offset, "{left:?}");
}

#[test]
fn a_word_step_stops_where_powerpoint_ends_a_word() {
    let b = body(
        vec![
            paragraph(vec![run("한국어 문장을 편집", "ko-KR")]),
            paragraph(vec![run("日本語の文", "ja-JP")]),
            paragraph(vec![run("我们编辑", "zh-CN")]),
            paragraph(vec![run("我們編輯", "zh-TW")]),
        ],
        TextVerticalType::Horz,
    );
    let e = edit(&b, (2000.0, 400.0));
    let mut at = TextPos::new(0, 0);
    let mut stops = Vec::new();
    for _ in 0..8 {
        at = step(&e, at, Unit::Word, Heading::Forward);
        stops.push((at.paragraph, at.offset));
    }
    assert_eq!(
        stops,
        [
            (0, 3),
            (0, 7),
            (0, 10),
            (1, 1),
            (1, 2),
            (1, 3),
            (1, 4),
            (1, 5)
        ],
        "Korean by its spaces, Japanese a character at a time"
    );
    let mut back = Vec::new();
    let mut at = TextPos::new(0, 10);
    for _ in 0..3 {
        at = step(&e, at, Unit::Word, Heading::Backward);
        back.push(at.offset);
    }
    assert_eq!(back, [8, 4, 0]);
    assert_eq!(
        step(&e, TextPos::new(2, 1), Unit::Word, Heading::Forward),
        TextPos::new(2, 2)
    );
    assert_eq!(
        step(&e, TextPos::new(3, 3), Unit::Word, Heading::Backward),
        TextPos::new(3, 2)
    );
}

#[test]
fn a_line_step_goes_to_the_next_line_the_way_lines_follow_and_keeps_its_goal() {
    for (script, lang, text) in SCRIPTS {
        for vert in VERTS {
            let b = body(
                vec![
                    paragraph(vec![run(text, lang)]),
                    paragraph(vec![run("가", "ko-KR")]),
                    paragraph(vec![run(text, lang)]),
                ],
                vert,
            );
            let e = edit(&b, frame(vert, 2000.0));
            let cross = |pos| {
                let c = e.caret(pos).expect("a caret");
                if vert == TextVerticalType::Horz {
                    c.from.y
                } else {
                    c.from.x
                }
            };
            let from = Cursor::from(TextPos::new(0, 6));
            let short = e.move_caret(from, Unit::Line, Heading::Forward);
            assert_eq!(short.pos.paragraph, 1, "{script} {vert:?}");
            let next = cross(short.pos) - cross(from.pos);
            let expected = match vert {
                TextVerticalType::Horz
                | TextVerticalType::Vert270
                | TextVerticalType::MongolianVert
                | TextVerticalType::WordArtVert => next > 0.0,
                _ => next < 0.0,
            };
            assert!(
                expected,
                "{script} {vert:?}: lines follow one another that way"
            );
            let again = e.move_caret(short, Unit::Line, Heading::Forward);
            assert_eq!(
                again.pos,
                TextPos::new(2, 6),
                "{script} {vert:?}: the goal is kept"
            );
            let back = e.move_caret(again, Unit::Line, Heading::Backward);
            assert_eq!(back.pos.paragraph, 1);
            assert_eq!(
                e.move_caret(
                    Cursor::from(TextPos::new(2, 3)),
                    Unit::Line,
                    Heading::Forward
                )
                .pos,
                e.end(),
                "the last line goes to the body's end"
            );
        }
    }
}

#[test]
fn a_line_edge_is_the_first_and_last_place_on_the_line() {
    for (script, lang, text) in SCRIPTS {
        let b = body(
            vec![paragraph(vec![run(text, lang)])],
            TextVerticalType::Horz,
        );
        let e = edit(&b, (120.0, 400.0));
        let slots = &e.paragraphs[0].slots;
        let k = (1..slots.len())
            .find(|&i| slots[i].line != slots[i - 1].line)
            .expect("the paragraph wraps");
        let end = step(&e, TextPos::new(0, 1), Unit::LineEnd, Heading::Forward);
        assert_eq!(
            end,
            TextPos::new(0, k).leaning(Affinity::Upstream),
            "{script}"
        );
        assert_eq!(
            step(&e, end, Unit::LineStart, Heading::Backward),
            TextPos::new(0, 0)
        );
        let second = step(&e, TextPos::new(0, k), Unit::LineStart, Heading::Backward);
        assert_eq!(second, TextPos::new(0, k), "{script}");
    }
}

#[test]
fn a_paragraph_step_goes_to_its_end_then_the_next_ones() {
    let b = body(
        vec![
            paragraph(vec![run("한국어", "ko-KR")]),
            paragraph(vec![run("日本語", "ja-JP")]),
        ],
        TextVerticalType::Horz,
    );
    let e = edit(&b, (2000.0, 400.0));
    let to_end = step(&e, TextPos::new(0, 1), Unit::Paragraph, Heading::Forward);
    assert_eq!(to_end, TextPos::new(0, 3));
    assert_eq!(
        step(&e, to_end, Unit::Paragraph, Heading::Forward),
        TextPos::new(1, 3)
    );
    assert_eq!(
        step(&e, TextPos::new(1, 2), Unit::Paragraph, Heading::Backward),
        TextPos::new(1, 0)
    );
    assert_eq!(
        step(&e, TextPos::new(1, 0), Unit::Paragraph, Heading::Backward),
        TextPos::new(0, 0)
    );
    assert_eq!(
        step(&e, TextPos::new(0, 1), Unit::BodyEnd, Heading::Forward),
        TextPos::new(1, 3)
    );
    assert_eq!(
        step(&e, TextPos::new(1, 1), Unit::BodyStart, Heading::Backward),
        TextPos::new(0, 0)
    );
}
