//! The white space a line ends in: not drawn, past the line's words by its
//! advance, as PowerPoint 16.114 lays it out
//! (`testing/powerpoint-probes/caret-places`, the `trail_*` boxes): a caret
//! after a space a line wraps at stands past it, a run of them reaches past
//! the frame, and alignment leaves them out.

use typecore_font::text_model::{BulletType, ParagraphAlignment, TabStop, TabStopAlignment};

use super::*;
use crate::drawn::marks::line_end_spaces;
use crate::editing::{Affinity, Slot, TextSpan};

/// Where character `offset` of paragraph `paragraph` stands.
fn slot(e: &EditBody, paragraph: usize, offset: usize) -> Slot {
    e.paragraphs[paragraph].slots[offset]
}

/// How far a slot reaches along its line.
fn reach(s: Slot) -> f64 {
    (s.trail - s.lead).abs()
}

/// `text` in one run of `lang`, `vert`, drawn by DejaVu Sans in a frame
/// `along` px long on its lines' axis, aligned `align`.
fn spaced(text: &str, vert: TextVerticalType, along: f64, align: ParagraphAlignment) -> EditBody {
    let mut p = paragraph(vec![run(text, "en-US")]);
    p.properties.alignment = Some(align);
    let b = body(vec![p], vert);
    EditBody::new(&b, &drawn(&b, frame(vert, along), &dejavu()))
}

/// The offsets of the characters standing on each of a paragraph's lines.
fn lines_of(e: &EditBody, paragraph: usize) -> Vec<Vec<usize>> {
    let p = &e.paragraphs[paragraph];
    p.lines
        .iter()
        .map(|line| {
            (0..p.text.len())
                .filter(|i| p.slots[*i].line == *line)
                .collect()
        })
        .collect()
}

#[test]
fn the_longest_line_with_none_broken_is_as_long_at_every_width() {
    let long = |text: &str, along: f64| {
        let e = spaced(text, TextVerticalType::Horz, along, ParagraphAlignment::L);
        e.unbroken()
    };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} against {b}");
    let words = "alpha beta gamma delta";
    let e = spaced(words, TextVerticalType::Horz, 1000.0, ParagraphAlignment::L);
    assert_eq!(lines_of(&e, 0).len(), 1);
    let whole = (slot(&e, 0, 21).trail - slot(&e, 0, 0).lead).abs();
    near(e.unbroken(), whole);
    near(long(words, 200.0), whole);
    near(long(words, 60.0), whole);
    // The white space at its end takes its room, wrapped or not, and a line break ends a line.
    let ended = long("alpha beta gamma delta  ", 1000.0);
    assert!(ended > whole);
    near(long("alpha beta gamma delta  ", 60.0), ended);
    near(long("alpha beta gamma delta\nalpha", 60.0), whole);
    assert!(long("alpha beta\ngamma delta", 1000.0) < whole);
    near(long("", 60.0), 0.0);
}

/// A space in the font and at the size of a line's last run stands behind every line a break or
/// the paragraph ends, whatever size the paragraph's mark states; the mark's behind no words.
#[test]
fn the_end_of_a_cells_line_takes_a_space_behind_it() {
    let measurer = dejavu();
    let sized = |text: &str, size: f64| {
        let mut run = run(text, "en-US");
        run.properties.font_size = Some(Pt::new(size));
        run
    };
    let long = |runs: Vec<TextRun>, mark: Option<f64>| {
        let mut p = paragraph(runs);
        p.end_para_run_properties = mark.map(|size| sized("", size).properties);
        let b = body(vec![p], TextVerticalType::Horz);
        let request = DrawRequest {
            body: &b,
            width: 400.0,
            height: 100.0,
            correction: 1.0,
            is_table_cell: true,
            kinsoku: &Kinsoku::default(),
            equations: None,
            highlighted: &|_, _| false,
        };
        let ends = line_end_spaces(&request, &measurer);
        let e = EditBody::new(&b, &draw_body(&request, &measurer));
        (e.unbroken(), e.with_line_ends(ends).unbroken())
    };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} against {b}");
    let one = |text: &str, mark| long(vec![sized(text, 18.0)], mark);
    let (bare, ended) = one("alpha", None);
    let space = ended - bare;
    assert!(space > 0.0);
    near(one("alpha", Some(36.0)).1, ended);
    near(one("", None).1, space);
    near(one("", Some(36.0)).1, 2.0 * space);
    near(one("alpha  ", None).1, bare + 3.0 * space);
    // The longest line, with the break after it or before it.
    let whole = one("alpha beta", None).1;
    near(one("alpha beta\nalpha", None).1, whole);
    near(one("alpha\nalpha beta", None).1, whole);
    // The last run of a line decides, not the one before it nor the break's.
    let runs = vec![sized("alpha", 18.0), sized("a", 36.0), sized("\n", 18.0)];
    let (bare, ended) = long(runs, None);
    near(ended - bare, 2.0 * space);
}

#[test]
fn the_margins_and_the_indent_of_a_paragraph_are_counted_beside_its_words() {
    let px = |n: i64| Some(Emu::new(n * 9525));
    let long = |properties: ParagraphProperties| {
        let mut p = paragraph(vec![run("alpha", "en-US")]);
        p.properties = properties;
        edit(&body(vec![p], TextVerticalType::Horz), (400.0, 100.0)).unbroken()
    };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} against {b}");
    let bare = long(ParagraphProperties::default());
    let margins = ParagraphProperties {
        margin_left: px(20),
        margin_right: px(5),
        indent: px(8),
        ..ParagraphProperties::default()
    };
    near(long(margins.clone()), bare + 33.0);
    let hung = ParagraphProperties {
        indent: px(-12),
        ..margins
    };
    near(long(hung.clone()), bare + 13.0);
    let bullet = ParagraphProperties {
        bullet: Some(BulletType::Char { char: "•".into() }),
        ..hung
    };
    near(long(bullet), bare + 25.0);
    // The insets of the frame are counted at both ends of its lines.
    let mut inset = body(
        vec![paragraph(vec![run("alpha", "en-US")])],
        TextVerticalType::Horz,
    );
    inset.body_properties.margin_left = Emu::new(9 * 9525);
    inset.body_properties.margin_right = Emu::new(4 * 9525);
    inset.body_properties.margin_top = Emu::new(50 * 9525);
    near(edit(&inset, (400.0, 100.0)).unbroken(), bare + 13.0);
}

#[test]
fn a_space_a_line_wraps_at_takes_its_advance_and_a_caret_after_it_stands_past_it() {
    for vert in [TextVerticalType::Horz, TextVerticalType::Vert] {
        let e = spaced("alpha beta gamma delta", vert, 200.0, ParagraphAlignment::L);
        let lines = lines_of(&e, 0);
        assert_eq!(lines.len(), 2, "{vert:?}: alpha beta | gamma delta");
        // `alpha beta ` on the first line, the space it wraps at its last.
        assert_eq!(lines[0], (0..=10).collect::<Vec<_>>(), "{vert:?}");
        let inner = slot(&e, 0, 5);
        let wrap = slot(&e, 0, 10);
        assert!(reach(inner) > 1.0, "{vert:?} a drawn space has room");
        assert!(
            (reach(wrap) - reach(inner)).abs() < 1e-6,
            "{vert:?} the space the line wraps at advances as the drawn one does: {} {}",
            reach(wrap),
            reach(inner)
        );
        assert!(
            (wrap.lead - slot(&e, 0, 9).trail).abs() < 1e-6,
            "{vert:?} it starts where the words end"
        );
        let up = middle(&e, TextPos::new(0, 11).leaning(Affinity::Upstream));
        let before = middle(&e, TextPos::new(0, 10));
        let past = match vert {
            TextVerticalType::Horz => (up.x - before.x, up.y - before.y),
            _ => (up.y - before.y, up.x - before.x),
        };
        assert!(
            (past.0 - reach(inner)).abs() < 1e-6 && past.1.abs() < 1e-6,
            "{vert:?} the caret after the space stands its advance past the caret before it: {past:?}"
        );
        // The next line starts downstream.
        assert_eq!(slot(&e, 0, 11).line, e.paragraphs[0].lines[1], "{vert:?}");
        // A press past the space picks the line's end after it; one between
        // the letters and the space's middle picks the place before it.
        let far = match vert {
            TextVerticalType::Horz => Point::new(up.x + 30.0, up.y),
            _ => Point::new(up.x, up.y + 30.0),
        };
        assert_eq!(
            e.hit(far),
            TextPos::new(0, 11).leaning(Affinity::Upstream),
            "{vert:?}"
        );
        let near = Point::new(
            before.x + (up.x - before.x) * 0.25,
            before.y + (up.y - before.y) * 0.25,
        );
        assert_eq!(e.hit(near).offset, 10, "{vert:?}");
        // A selection over the space covers its advance.
        let rects = e.selection_rects(TextSpan::between(
            TextPos::new(0, 10),
            TextPos::new(0, 11).leaning(Affinity::Upstream),
        ));
        assert_eq!(rects.len(), 1, "{vert:?}");
        let bounds = rects[0].quad.bounds();
        let long = match vert {
            TextVerticalType::Horz => bounds.width,
            _ => bounds.height,
        };
        assert!((long - reach(inner)).abs() < 1e-6, "{vert:?} {long}");
    }
}

#[test]
fn every_space_a_line_ends_in_steps_on_past_the_frame() {
    let spaces = " ".repeat(40);
    let e = spaced(
        &format!("alpha{spaces}beta"),
        TextVerticalType::Horz,
        150.0,
        ParagraphAlignment::L,
    );
    let lines = lines_of(&e, 0);
    assert_eq!(lines.len(), 2, "alpha and its spaces | beta");
    assert_eq!(lines[0], (0..45).collect::<Vec<_>>());
    let step = reach(slot(&e, 0, 5));
    assert!(step > 1.0);
    for i in 5..45 {
        let s = slot(&e, 0, i);
        assert!((reach(s) - step).abs() < 1e-6, "space {i}");
        assert!(
            (s.lead - slot(&e, 0, i - 1).trail).abs() < 1e-6,
            "space {i}"
        );
    }
    let end = middle(&e, TextPos::new(0, 45).leaning(Affinity::Upstream));
    assert!(
        end.x > 150.0 + 20.0 * step,
        "the last space ends past the frame: {}",
        end.x
    );
}

#[test]
fn alignment_leaves_the_spaces_out_and_they_hang_past_the_words() {
    let left = spaced(
        "alpha beta gamma delta",
        TextVerticalType::Horz,
        200.0,
        ParagraphAlignment::L,
    );
    let words = slot(&left, 0, 9).trail - slot(&left, 0, 0).lead;
    let space = reach(slot(&left, 0, 10));
    let centre = spaced(
        "alpha beta gamma delta",
        TextVerticalType::Horz,
        200.0,
        ParagraphAlignment::Ctr,
    );
    let start = slot(&centre, 0, 0).lead;
    assert!(
        (start - (200.0 - words) / 2.0).abs() < 0.5,
        "centred on its words alone: {start} {words}"
    );
    let right = spaced(
        "alpha beta gamma delta",
        TextVerticalType::Horz,
        200.0,
        ParagraphAlignment::R,
    );
    let hung = slot(&right, 0, 10);
    assert!(
        (slot(&right, 0, 9).trail - 200.0).abs() < 0.5,
        "the words end at the edge"
    );
    assert!(
        (hung.trail - (slot(&right, 0, 9).trail + space)).abs() < 1e-6,
        "the space hangs past the edge"
    );
}

#[test]
fn the_spaces_a_paragraph_ends_in_take_their_advances() {
    let b = body(
        vec![
            paragraph(vec![run("alpha   ", "en-US")]),
            paragraph(vec![run("beta", "en-US")]),
        ],
        TextVerticalType::Horz,
    );
    let e = EditBody::new(&b, &drawn(&b, (300.0, 400.0), &dejavu()));
    let word_end = slot(&e, 0, 4).trail;
    let step = reach(slot(&e, 0, 5));
    assert!(step > 1.0);
    let end = middle(&e, TextPos::new(0, 8));
    assert!(
        (end.x - (word_end + 3.0 * step)).abs() < 1e-6,
        "the paragraph's end stands after its three spaces: {} {word_end} {step}",
        end.x
    );
}

#[test]
fn a_line_that_does_not_wrap_draws_its_spaces_with_their_advances() {
    let mut b = body(
        vec![paragraph(vec![run("alpha   ", "en-US")])],
        TextVerticalType::Horz,
    );
    b.body_properties.wrap = typecore_font::text_model::WrapMode::None;
    let e = EditBody::new(&b, &drawn(&b, (60.0, 400.0), &dejavu()));
    let word_end = slot(&e, 0, 4).trail;
    let step = reach(slot(&e, 0, 5));
    assert!(step > 1.0);
    for i in 5..8 {
        assert!((reach(slot(&e, 0, i)) - step).abs() < 1e-6, "space {i}");
    }
    assert!((slot(&e, 0, 7).trail - (word_end + 3.0 * step)).abs() < 1e-6);
}

#[test]
fn a_right_to_left_line_ends_its_spaces_on_its_left() {
    let mut p = paragraph(vec![run("שלום עולם שלום עולם", "he-IL")]);
    p.properties.rtl = true;
    let b = body(vec![p], TextVerticalType::Horz);
    let e = EditBody::new(&b, &drawn(&b, (150.0, 400.0), &dejavu()));
    let lines = lines_of(&e, 0);
    assert!(lines.len() > 1, "it wraps");
    let last = *lines[0].last().expect("a first line");
    assert_eq!(
        e.paragraphs[0].text[last], ' ',
        "the first line ends in its space"
    );
    let s = slot(&e, 0, last);
    let words_left = lines[0][..lines[0].len() - 1]
        .iter()
        .map(|i| slot(&e, 0, *i).lead.min(slot(&e, 0, *i).trail))
        .fold(f64::INFINITY, f64::min);
    assert!(s.trail < s.lead, "it advances leftward");
    assert!(
        (s.lead - words_left).abs() < 1e-6,
        "from the words' left end"
    );
    assert!(reach(s) > 1.0);
}

#[test]
fn a_line_that_holds_only_spaces_steps_on_by_each() {
    for align in [ParagraphAlignment::L, ParagraphAlignment::R] {
        let e = spaced("a\n   \nb", TextVerticalType::Horz, 300.0, align);
        let a = slot(&e, 0, 0);
        let start = if align == ParagraphAlignment::L {
            a.lead
        } else {
            a.trail
        };
        for i in 2..5 {
            let s = slot(&e, 0, i);
            assert!(reach(s) > 1.0, "{align:?} space {i}: {s:?}");
            let before = if i == 2 {
                start
            } else {
                slot(&e, 0, i - 1).trail
            };
            assert!((s.lead - before).abs() < 1e-6, "{align:?} space {i}: {s:?}");
        }
        let end = middle(&e, TextPos::new(0, 5));
        assert!(
            (end.x - slot(&e, 0, 4).trail).abs() < 1e-6,
            "{align:?} the caret behind them: {}",
            end.x
        );
    }
}

#[test]
fn a_tab_reaches_to_the_text_it_sets() {
    for alignment in [
        TabStopAlignment::L,
        TabStopAlignment::Ctr,
        TabStopAlignment::R,
        TabStopAlignment::Dec,
    ] {
        let mut p = paragraph(vec![run("ab\t1.5", "en-US")]);
        p.properties.tab_stops = vec![TabStop {
            position: Emu::new(200 * 9525),
            alignment,
        }];
        let b = body(vec![p], TextVerticalType::Horz);
        let e = EditBody::new(&b, &drawn(&b, (400.0, 400.0), &dejavu()));
        let tab = slot(&e, 0, 2);
        assert!(
            (tab.lead - slot(&e, 0, 1).trail).abs() < 1e-6,
            "{alignment:?}"
        );
        assert!(
            (tab.trail - slot(&e, 0, 3).lead).abs() < 1e-6,
            "{alignment:?}"
        );
        assert!(reach(tab) > 100.0, "{alignment:?}: {tab:?}");
    }
}
