//! Stacked (`wordArtVert`, `wordArtVertRtl`) and `mongolianVert` bodies:
//! the order their characters and columns stand in, as PowerPoint 16.114
//! lays them out (`testing/powerpoint-probes/caret-places`, the `stack_*`
//! and `mongol_*` boxes), and the places, moves and selections over them.

use super::carets::assert_hits_back;
use super::*;
use crate::editing::{Cursor, Heading, Slot, TextSpan, Unit};

/// Where character `offset` of paragraph `paragraph` stands.
fn slot(e: &EditBody, paragraph: usize, offset: usize) -> Slot {
    e.paragraphs[paragraph].slots[offset]
}

/// Where a line stands across: the middle of its strip.
fn across(e: &EditBody, line: usize) -> f64 {
    let (a, b) = e.lines[line].cross;
    (a + b) / 2.0
}

/// The columns of paragraph `paragraph`, each with the offsets standing in
/// it, in text order.
fn columns(e: &EditBody, paragraph: usize) -> Vec<(usize, Vec<usize>)> {
    let p = &e.paragraphs[paragraph];
    p.lines
        .iter()
        .map(|line| {
            (
                *line,
                (0..p.text.len())
                    .filter(|i| p.slots[*i].line == *line)
                    .collect(),
            )
        })
        .collect()
}

/// Every column of `paragraph` holds its characters top to bottom, each
/// standing below the last and reaching down, and the columns follow one
/// another toward `rightward` (or leftward), each starting at the top.
fn assert_columns(e: &EditBody, paragraph: usize, rightward: bool, what: &str) {
    let cols = columns(e, paragraph);
    let mut tops = Vec::new();
    for (line, offsets) in &cols {
        assert!(
            !offsets.is_empty(),
            "{what}: column {line} holds characters"
        );
        for pair in offsets.windows(2) {
            let (a, b) = (slot(e, paragraph, pair[0]), slot(e, paragraph, pair[1]));
            assert!(a.trail > a.lead, "{what}: {} reaches down", pair[0]);
            assert!(
                b.lead >= a.trail - 1e-6,
                "{what}: {} stands below {}",
                pair[1],
                pair[0]
            );
        }
        tops.push(slot(e, paragraph, offsets[0]).lead);
    }
    for pair in cols.windows(2) {
        let (a, b) = (across(e, pair[0].0), across(e, pair[1].0));
        assert!(
            if rightward { b > a } else { b < a },
            "{what}: columns {a} then {b}"
        );
    }
    for top in &tops {
        assert!(
            (top - tops[0]).abs() < 1e-6,
            "{what}: columns start together"
        );
    }
}

/// Every place of `paragraph` picks itself back from its caret's middle,
/// and the last place of each column moves to the next column by a line.
fn assert_places(e: &EditBody, paragraph: usize, what: &str) {
    let cols = columns(e, paragraph);
    for (line, offsets) in &cols {
        for offset in offsets {
            let pos = TextPos::new(paragraph, *offset);
            let hit = e.hit(middle(e, pos));
            assert_eq!(
                e.caret(hit).map(|c| c.from),
                e.caret(pos).map(|c| c.from),
                "{what}: {pos:?}"
            );
            let caret = e.caret(pos).expect("a caret");
            assert!(
                (caret.from.y - caret.to.y).abs() < 1e-6,
                "{what}: a caret lies across its column"
            );
            assert!(
                caret.from.x <= across(e, *line) && across(e, *line) <= caret.to.x,
                "{what}: in its column"
            );
        }
    }
    for pair in cols.windows(2) {
        let from = Cursor::from(TextPos::new(paragraph, pair[0].1[0]));
        let moved = e.move_caret(from, Unit::Line, Heading::Forward);
        let line = e.place(moved.pos).expect("a place").line;
        assert_eq!(
            line, pair[1].0,
            "{what}: a line step goes to the next column"
        );
    }
    let n = e.paragraph_len(paragraph);
    let rects = e.selection_rects(TextSpan::between(
        TextPos::new(paragraph, 0),
        TextPos::new(paragraph, n),
    ));
    assert_eq!(rects.len(), cols.len(), "{what}: one box a column");
}

#[test]
fn a_stacked_body_stands_its_characters_down_columns_left_to_right() {
    let b = body(
        vec![
            paragraph(vec![run("AB가나日本", "ko-KR")]),
            paragraph(vec![run("C 다", "ko-KR")]),
        ],
        TextVerticalType::WordArtVert,
    );
    let e = edit(&b, (300.0, 600.0));
    assert_eq!(e.paragraphs[0].lines.len(), 1, "one column: AB가나日本");
    assert_eq!(
        e.paragraphs[1].lines.len(),
        1,
        "one column: C, the space, 다"
    );
    assert_columns(&e, 0, true, "stack_mixed 0");
    assert_columns(&e, 1, true, "stack_mixed 1");
    assert!(
        across(&e, e.paragraphs[1].lines[0]) > across(&e, e.paragraphs[0].lines[0]),
        "each paragraph opens a column right of the last"
    );
    // The space takes a cell between C and 다, as PowerPoint gives it.
    let (c, space, da) = (slot(&e, 1, 0), slot(&e, 1, 1), slot(&e, 1, 2));
    assert!(
        space.trail - space.lead > 10.0,
        "the space has a cell: {space:?}"
    );
    assert!(space.lead >= c.trail - 1e-6 && da.lead >= space.trail - 1e-6);
    assert_places(&e, 0, "stack_mixed 0");
    assert_places(&e, 1, "stack_mixed 1");
    assert_hits_back(&e, |p| middle(&e, p), "stack_mixed");
}

#[test]
fn a_stacked_body_wraps_into_columns_left_to_right_and_rtl_right_to_left() {
    for (vert, rightward) in [
        (TextVerticalType::WordArtVert, true),
        (TextVerticalType::WordArtVertRtl, false),
    ] {
        let b = body(
            vec![paragraph(vec![run("가나다라마바사아", "ko-KR")])],
            vert,
        );
        let e = edit(&b, (400.0, 80.0));
        let cols = columns(&e, 0);
        assert!(cols.len() > 2, "{vert:?} wraps into columns: {cols:?}");
        assert_columns(&e, 0, rightward, &format!("{vert:?}"));
        assert_places(&e, 0, &format!("{vert:?}"));
        assert_hits_back(&e, |p| middle(&e, p), &format!("{vert:?}"));
        // The first column stands at the frame's left (right for
        // wordArtVertRtl), its first character at the top.
        let first = across(&e, cols[0].0);
        let last = across(&e, cols[cols.len() - 1].0);
        assert!(
            if rightward {
                first < last
            } else {
                first > last
            },
            "{vert:?}"
        );
    }
}

#[test]
fn a_mongolian_body_turns_its_lines_down_and_follows_them_left_to_right() {
    let b = body(
        vec![paragraph(vec![run("alpha beta gamma delta", "en-US")])],
        TextVerticalType::MongolianVert,
    );
    let e = EditBody::new(&b, &drawn(&b, (400.0, 200.0), &dejavu()));
    let cols = columns(&e, 0);
    assert_eq!(cols.len(), 2, "alpha beta | gamma delta: {cols:?}");
    assert_eq!(cols[0].1, (0..=10).collect::<Vec<_>>());
    assert_columns(&e, 0, true, "mongol_latin");
    assert_places(&e, 0, "mongol_latin");
    assert_hits_back(&e, |p| middle(&e, p), "mongol_latin");
    // The space the first column wraps at takes its advance down it.
    let (inner, wrap) = (slot(&e, 0, 5), slot(&e, 0, 10));
    assert!((wrap.trail - wrap.lead - (inner.trail - inner.lead)).abs() < 1e-6);
    let b = body(
        vec![
            paragraph(vec![run("한국어 문장을", "ko-KR")]),
            paragraph(vec![run("편집합니다", "ko-KR")]),
        ],
        TextVerticalType::MongolianVert,
    );
    let e = edit(&b, (400.0, 100.0));
    assert_columns(&e, 0, true, "mongol_ko 0");
    let last_of_first = *e.paragraphs[0].lines.last().expect("a column");
    assert!(
        across(&e, e.paragraphs[1].lines[0]) > across(&e, last_of_first),
        "the next paragraph's column stands right of the last"
    );
    assert_places(&e, 0, "mongol_ko 0");
    assert_places(&e, 1, "mongol_ko 1");
}

#[test]
fn a_space_opening_a_stacked_column_takes_that_columns_first_cell() {
    let b = body(
        vec![paragraph(vec![run("가나 다라", "ko-KR")])],
        TextVerticalType::WordArtVert,
    );
    let e = edit(&b, (400.0, 80.0));
    let (na, space, da) = (slot(&e, 0, 1), slot(&e, 0, 2), slot(&e, 0, 3));
    let top = slot(&e, 0, 0).lead;
    assert_ne!(
        na.line,
        space.line,
        "the first column holds 가나: {:?}",
        columns(&e, 0)
    );
    assert_eq!(space.line, da.line, "the space opens the next column");
    assert!((space.lead - top).abs() < 1e-6, "at its top");
    assert!(space.trail > space.lead + 10.0, "a cell down it");
    assert!((da.lead - space.trail).abs() < 1e-6);
}
