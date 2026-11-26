//! A paragraph a clipped body cuts off whole: no line of it is drawn, and
//! its caret stands where the body overflowing would draw its first line,
//! past the frame's edge, as PowerPoint 16.114's text ranges place it
//! (`testing/powerpoint-probes/caret-places`, the `cut_*` boxes).

use slideglance_font::text_model::{ParagraphAlignment, VerticalAnchor, VerticalOverflow};

use super::*;
use crate::editing::{Cursor, Heading, Unit};

/// Four one-line paragraphs, `vert`, cut `overflow`, aligned `align`, drawn
/// by DejaVu Sans in a frame `w` by `h` px.
fn four(
    vert: TextVerticalType,
    overflow: VerticalOverflow,
    align: ParagraphAlignment,
    frame: (f64, f64),
) -> (EditBody, DrawnBody) {
    four_anchored(vert, overflow, align, VerticalAnchor::T, frame)
}

/// `four`, anchored at `anchor`.
fn four_anchored(
    vert: TextVerticalType,
    overflow: VerticalOverflow,
    align: ParagraphAlignment,
    anchor: VerticalAnchor,
    (w, h): (f64, f64),
) -> (EditBody, DrawnBody) {
    let paragraphs = ["first line", "second line", "third line", "fourth line"]
        .iter()
        .map(|t| {
            let mut p = paragraph(vec![run(t, "en-US")]);
            p.properties.alignment = Some(align);
            p
        })
        .collect();
    let mut b = body(paragraphs, vert);
    b.body_properties.vertical_overflow = overflow;
    b.body_properties.anchor = anchor;
    let d = drawn(&b, (w, h), &dejavu());
    (EditBody::new(&b, &d), d)
}

/// Where a place's caret stands across its line and along it.
fn at(e: &EditBody, pos: TextPos, vert: TextVerticalType) -> (f64, f64) {
    let c = e.caret(pos).expect("a caret");
    match vert {
        TextVerticalType::Horz => (c.from.y, c.from.x),
        _ => (c.from.x, c.from.y),
    }
}

#[test]
fn a_paragraph_cut_off_whole_has_a_caret_past_the_frame_on_the_lines_that_follow() {
    for overflow in [VerticalOverflow::Clip, VerticalOverflow::Ellipsis] {
        let (e, d) = four(
            TextVerticalType::Horz,
            overflow,
            ParagraphAlignment::L,
            (300.0, 60.0),
        );
        let drawn_paragraphs: Vec<usize> = d.lines.iter().map(|l| l.paragraph).collect();
        assert_eq!(drawn_paragraphs, vec![0, 1], "{overflow:?}: two lines fit");
        let tops: Vec<f64> = (0..4)
            .map(|p| at(&e, TextPos::new(p, 0), TextVerticalType::Horz).0)
            .collect();
        let step = tops[1] - tops[0];
        assert!(step > 10.0, "{overflow:?} {tops:?}");
        for p in 2..4 {
            assert!(
                (tops[p] - tops[p - 1] - step).abs() < 1.5,
                "{overflow:?}: paragraph {p} follows a line on: {tops:?}"
            );
            assert!(tops[p] > 40.0, "{overflow:?}: past the frame's bottom");
            for offset in [0, 3, e.paragraph_len(p)] {
                let (_, along) = at(&e, TextPos::new(p, offset), TextVerticalType::Horz);
                assert!(along.abs() < 1e-6, "{overflow:?}: at its line's start");
            }
        }
        // A line step goes on into the cut paragraphs, and a press below
        // the frame lands in them.
        let moved = e.move_caret(
            Cursor::from(TextPos::new(1, 2)),
            Unit::Line,
            Heading::Forward,
        );
        assert_eq!(moved.pos.paragraph, 2, "{overflow:?}");
        let c = e.caret(TextPos::new(3, 0)).expect("a caret");
        let below = Point::new(5.0, (c.from.y + c.to.y) / 2.0);
        assert_eq!(e.hit(below).paragraph, 3, "{overflow:?}");
    }
}

#[test]
fn a_cut_paragraph_starts_where_its_alignment_puts_its_words() {
    let (e, _) = four(
        TextVerticalType::Horz,
        VerticalOverflow::Clip,
        ParagraphAlignment::Ctr,
        (300.0, 60.0),
    );
    let kept = at(&e, TextPos::new(1, 0), TextVerticalType::Horz).1;
    let kept_end = at(
        &e,
        TextPos::new(1, e.paragraph_len(1)),
        TextVerticalType::Horz,
    )
    .1;
    assert!(
        ((kept + kept_end) / 2.0 - 150.0).abs() < 1.0,
        "a kept line is centred: {kept} {kept_end}"
    );
    let cut = at(&e, TextPos::new(2, 0), TextVerticalType::Horz).1;
    assert!(
        cut > 20.0 && cut < 150.0,
        "the cut paragraph starts at its centred words' left: {cut}"
    );
}

#[test]
fn a_vertical_body_cuts_its_paragraphs_off_past_its_left_edge() {
    let (e, d) = four(
        TextVerticalType::Vert,
        VerticalOverflow::Clip,
        ParagraphAlignment::L,
        (60.0, 300.0),
    );
    assert!(d.lines.len() < 4, "the frame cuts columns off");
    let first_cut = d.lines.len();
    let (column, along) = at(&e, TextPos::new(first_cut, 0), TextVerticalType::Vert);
    assert!(column < 0.0, "left of the frame: {column}");
    assert!(along.abs() < 1e-6, "at its column's top: {along}");
}

#[test]
fn a_body_cut_off_whole_has_a_caret_in_every_paragraph() {
    let (e, d) = four(
        TextVerticalType::Horz,
        VerticalOverflow::Clip,
        ParagraphAlignment::L,
        (300.0, 5.0),
    );
    assert!(d.lines.is_empty(), "nothing fits");
    let tops: Vec<f64> = (0..4)
        .map(|p| at(&e, TextPos::new(p, 0), TextVerticalType::Horz).0)
        .collect();
    for pair in tops.windows(2) {
        assert!(pair[1] > pair[0] + 10.0, "{tops:?}");
    }
}

/// PowerPoint 16.114 draws a bottom-anchored clipped body as its first lines
/// standing at the frame's bottom, while its text ranges stand the whole
/// block there (`testing/powerpoint-probes/bottom-clip`). The carets follow
/// the drawing: a kept paragraph's caret is on the line drawn, and the
/// paragraphs cut off follow the last line drawn, a line step apart.
#[test]
fn a_bottom_anchored_clipped_body_has_its_carets_on_the_drawn_lines() {
    for anchor in [VerticalAnchor::B, VerticalAnchor::Ctr] {
        let (e, d) = four_anchored(
            TextVerticalType::Horz,
            VerticalOverflow::Clip,
            ParagraphAlignment::L,
            anchor,
            (300.0, 60.0),
        );
        let drawn_paragraphs: Vec<usize> = d.lines.iter().map(|l| l.paragraph).collect();
        assert_eq!(
            drawn_paragraphs,
            vec![0, 1],
            "{anchor:?}: the first two are kept"
        );
        let tops: Vec<f64> = (0..4)
            .map(|p| at(&e, TextPos::new(p, 0), TextVerticalType::Horz).0)
            .collect();
        for (p, line) in d.lines.iter().enumerate() {
            let c = e.caret(TextPos::new(p, 0)).expect("a caret");
            assert!(
                c.from.y.min(c.to.y) < line.baseline && line.baseline < c.from.y.max(c.to.y) + 1e-6,
                "{anchor:?}: paragraph {p}'s caret spans its drawn baseline {}: {tops:?}",
                line.baseline
            );
        }
        let step = tops[1] - tops[0];
        assert!(step > 10.0, "{anchor:?} {tops:?}");
        for p in 2..4 {
            assert!(
                (tops[p] - tops[p - 1] - step).abs() < 1.5,
                "{anchor:?}: paragraph {p} follows a line on: {tops:?}"
            );
        }
    }
}
