//! Where a caret stands and which place a point picks.

use typecore_draw::Affine;
use typecore_font::text_model::ParagraphAlignment;

use super::*;
use crate::drawn::char_boxes::char_boxes;
use crate::editing::Affinity;
use crate::editing::words::grapheme_bounds;
use crate::writing::Direction;

/// Every place of a one-paragraph body at a grapheme boundary, leaning
/// downstream, and upstream where that stands its caret elsewhere.
pub(super) fn places(body: &EditBody) -> Vec<TextPos> {
    let text = &body.paragraphs[0].text;
    grapheme_bounds(text)
        .into_iter()
        .flat_map(|o| {
            let (down, up) = (
                TextPos::new(0, o),
                TextPos::new(0, o).leaning(Affinity::Upstream),
            );
            let distinct = body.caret(up) != body.caret(down);
            std::iter::once(down).chain(distinct.then_some(up))
        })
        .collect()
}

/// A press on every place's caret (`at` its middle) picks that place:
/// a caret standing there, and the same place where no other place's caret
/// stands with it, the last of those that do.
pub(super) fn assert_hits_back(e: &EditBody, at: impl Fn(TextPos) -> Point, what: &str) {
    let all = places(e);
    let line_of = |p: TextPos| e.caret(p).map(|c| (c.from, c.to));
    for pos in &all {
        let hit = e.hit(at(*pos));
        assert_eq!(line_of(hit), line_of(*pos), "{what} {pos:?}");
        let together: Vec<TextPos> = all
            .iter()
            .copied()
            .filter(|p| line_of(*p) == line_of(*pos))
            .collect();
        let last = together.iter().copied().max().expect("the place itself");
        assert_eq!(
            (hit.offset, hit.affinity),
            (last.offset, last.affinity),
            "{what} {pos:?}"
        );
        if together.len() == 1 {
            assert_eq!(hit.offset, pos.offset, "{what} {pos:?}");
        }
    }
}

#[test]
fn every_place_is_hit_back_from_its_caret_in_every_script_and_writing() {
    for (script, lang, text) in SCRIPTS {
        for vert in VERTS {
            let b = body(vec![paragraph(vec![run(text, lang)])], vert);
            let e = edit(&b, frame(vert, 120.0));
            assert!(e.lines.len() > 1, "{script} {vert:?} wraps");
            assert_hits_back(&e, |p| middle(&e, p), &format!("{script} {vert:?}"));
        }
    }
}

/// A caret on a line an alignment spreads over its column stands where its letter does, and a
/// press there picks it, whatever the room between two letters.
#[test]
fn every_place_of_a_spread_line_is_hit_back_from_its_caret() {
    for alignment in [
        ParagraphAlignment::Just,
        ParagraphAlignment::JustLow,
        ParagraphAlignment::Dist,
        ParagraphAlignment::ThaiDist,
    ] {
        for (script, lang, text) in SCRIPTS {
            for vert in VERTS {
                let mut b = body(vec![paragraph(vec![run(text, lang)])], vert);
                b.paragraphs[0].properties.alignment = Some(alignment);
                let e = edit(&b, frame(vert, 125.0));
                let what = format!("{alignment:?} {script} {vert:?}");
                assert!(e.lines.len() > 1, "{what} wraps");
                assert_hits_back(&e, |p| middle(&e, p), &what);
            }
        }
    }
}

#[test]
fn a_caret_lies_across_its_line_and_moves_the_way_characters_advance() {
    for (script, lang, text) in SCRIPTS {
        for vert in VERTS {
            let b = body(vec![paragraph(vec![run(text, lang)])], vert);
            let e = edit(&b, frame(vert, 2000.0));
            let (first, second) = (
                e.caret(TextPos::new(0, 0)).expect("a caret"),
                e.caret(TextPos::new(0, 1)).expect("a caret"),
            );
            let (along, across) = match vert {
                TextVerticalType::Horz => (second.from.x - first.from.x, first.to.y - first.from.y),
                _ => (second.from.y - first.from.y, first.to.x - first.from.x),
            };
            assert!(across > 0.0, "{script} {vert:?}: {first:?}");
            match vert {
                TextVerticalType::Horz => assert_eq!(first.from.x, first.to.x),
                _ => assert_eq!(first.from.y, first.to.y),
            }
            let advances_up = vert == TextVerticalType::Vert270;
            assert_eq!(
                along < 0.0,
                advances_up,
                "{script} {vert:?}: {first:?} {second:?}"
            );
        }
    }
}

#[test]
fn an_empty_paragraph_has_a_caret_on_its_own_line() {
    for (script, lang, text) in SCRIPTS {
        for vert in VERTS {
            let b = body(
                vec![
                    paragraph(vec![run(text, lang)]),
                    paragraph(Vec::new()),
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
            let (above, empty, below) = (
                cross(TextPos::new(0, 0)),
                cross(TextPos::new(1, 0)),
                cross(TextPos::new(2, 0)),
            );
            assert!(
                (above < empty && empty < below) || (above > empty && empty > below),
                "{script} {vert:?}: {above} {empty} {below}"
            );
            assert_eq!(e.hit(middle(&e, TextPos::new(1, 0))), TextPos::new(1, 0));
        }
    }
}

#[test]
fn an_empty_body_has_a_caret_at_its_alignment() {
    let mut b = body(vec![paragraph(Vec::new())], TextVerticalType::Horz);
    b.paragraphs[0].properties.alignment = Some(ParagraphAlignment::Ctr);
    let e = edit(&b, (400.0, 200.0));
    let c = e
        .caret(TextPos::new(0, 0))
        .expect("an empty body takes a caret");
    assert!((c.from.x - 200.0).abs() < 1e-6, "{c:?}");
    assert_eq!(e.hit(Point::new(10.0, 10.0)), TextPos::new(0, 0));
}

#[test]
fn a_wrapped_line_ends_upstream_and_the_next_starts_downstream() {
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
        let down = e.caret(TextPos::new(0, k)).expect("a caret");
        let up = e
            .caret(TextPos::new(0, k).leaning(Affinity::Upstream))
            .expect("a caret");
        assert!(up.from.y < down.from.y, "{script}: {up:?} {down:?}");
        assert!(
            up.from.x > down.from.x,
            "{script}: the end of a line, the start of the next"
        );
        // A press past the end of the first line is its end.
        let past = Point::new(119.0, (up.from.y + up.to.y) / 2.0);
        assert_eq!(
            e.hit(past),
            TextPos::new(0, k).leaning(Affinity::Upstream),
            "{script}"
        );
    }
}

#[test]
fn the_place_after_a_line_break_starts_the_next_line() {
    let b = body(
        vec![
            paragraph(vec![run("가나\n", "ko-KR")]),
            paragraph(vec![run("다\n\n라", "ko-KR")]),
        ],
        TextVerticalType::Horz,
    );
    let e = edit(&b, (400.0, 400.0));
    let y = |pos| e.caret(pos).expect("a caret").from.y;
    let x = |pos| e.caret(pos).expect("a caret").from.x;
    assert!(
        y(TextPos::new(0, 3)) > y(TextPos::new(0, 2)),
        "a break ends the paragraph"
    );
    assert_eq!(
        x(TextPos::new(0, 3)),
        x(TextPos::new(0, 0)),
        "at the line's start"
    );
    let lines = [0, 2, 3].map(|o| y(TextPos::new(1, o)));
    assert!(lines[0] < lines[1] && lines[1] < lines[2], "{lines:?}");
    assert!(y(TextPos::new(0, 3)) < y(TextPos::new(1, 0)));
}

#[test]
fn a_right_to_left_run_stands_its_caret_at_its_leading_edge() {
    let text = "ab \u{05D0}\u{05D1}\u{05D2} cd";
    let mut b = body(
        vec![paragraph(vec![run(text, "en-US")])],
        TextVerticalType::Horz,
    );
    b.paragraphs[0].runs[0].properties.lang = None;
    let d = drawn(&b, (600.0, 200.0), &dejavu());
    let boxes = char_boxes(&b, &d);
    let alef = boxes.iter().find(|c| c.offset == 3).expect("alef is drawn");
    assert_eq!(alef.direction, Direction::RightToLeft);
    assert_eq!(boxes[0].direction, Direction::LeftToRight);
    let e = EditBody::new(&b, &d);
    let before_alef = e.caret(TextPos::new(0, 3)).expect("a caret");
    assert_eq!(before_alef.direction, Direction::RightToLeft);
    assert!(
        (before_alef.from.x - alef.rect.right()).abs() < 1e-9,
        "{before_alef:?} {alef:?}"
    );
    // Hebrew reads right to left: the alef stands right of the bet.
    let bet = boxes.iter().find(|c| c.offset == 4).expect("bet is drawn");
    assert!(bet.rect.x < alef.rect.x);
    assert_hits_back(&e, |p| middle(&e, p), "Hebrew");
}

#[test]
fn a_turned_shape_hits_and_carets_through_its_turn() {
    let (_, lang, text) = SCRIPTS[0];
    for vert in VERTS {
        let b = body(vec![paragraph(vec![run(text, lang)])], vert);
        let e = edit(&b, frame(vert, 120.0));
        let at = Affine::translate(300.0, 80.0).then(Affine::rotate(30.0, 0.0, 0.0));
        let placed = e.placed(at);
        for pos in places(&e) {
            let c = placed.caret(pos).expect("a caret");
            let mid = Point::new((c.from.x + c.to.x) / 2.0, (c.from.y + c.to.y) / 2.0);
            assert_eq!(placed.hit(mid), e.hit(middle(&e, pos)), "{vert:?} {pos:?}");
        }
        assert_hits_back(&e, |p| middle(&e, p), &format!("{vert:?}"));
        // The caret turns with the shape: no longer upright.
        let c = placed.caret(TextPos::new(0, 0)).expect("a caret");
        assert!((c.from.x - c.to.x).abs() > 1e-3 && (c.from.y - c.to.y).abs() > 1e-3);
    }
}

/// In a body of two columns a press lands in the column it is made in,
/// though the columns' lines stand at the same heights.
#[test]
fn a_press_lands_in_the_column_it_is_made_in() {
    let (_, lang, text) = SCRIPTS[0];
    let long = [text; 6].join(" ");
    let mut b = body(
        vec![paragraph(vec![run(&long, lang)])],
        TextVerticalType::Horz,
    );
    b.body_properties.num_col = 2;
    let e = edit(&b, (480.0, 140.0));
    let slots = &e.paragraphs[0].slots;
    let lefts: Vec<f64> = e.lines.iter().map(|l| l.along.0).collect();
    assert!(
        lefts.iter().any(|x| *x >= 240.0) && lefts.iter().any(|x| *x < 240.0),
        "the text fills both columns: {lefts:?}"
    );
    assert!(slots.iter().any(|s| e.lines[s.line].along.0 >= 240.0));
    assert_hits_back(&e, |p| middle(&e, p), "two columns");
}
