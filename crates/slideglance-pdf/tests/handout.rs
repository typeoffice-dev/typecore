//! Handout sheets, read back out of the exported file: the sheets a
//! layout produces, the paper they are cut to, where a slide lands on one
//! and what is drawn beside it.
//!
//! The placements are not compared against the numbers the code wrote.
//! Each one is derived from the file's own `/MediaBox` and the form's own
//! `/BBox`, and then checked against the frame the sheet draws round the
//! slide, which is a second statement of the same rectangle written by a
//! different path.

mod common;

use slideglance_draw::DisplayList;
use slideglance_pdf::{Handout, HandoutSlots, Paper, PdfOptions, PdfPage, export};
use slideglance_pdf_inspect::{Object, Token, names, numbers_after, objects, ref_after, tokens};

use common::{filled, rect};

/// A 960 x 540 slide, which is 720 x 405 pt.
fn slide(fill: &str) -> DisplayList {
    common::slide(vec![filled(
        rect(0.0, 0.0, 960.0, 540.0),
        fill.trim_start_matches('#'),
    )])
}

fn handout(per_page: HandoutSlots, paper: Paper) -> PdfOptions {
    PdfOptions {
        handout: Some(Handout { per_page, paper }),
        ..PdfOptions::default()
    }
}

/// Every page object of the file, in file order.
fn pages(objects: &[Object]) -> Vec<&Object> {
    objects
        .iter()
        .filter(|object| names(&object.dict, "Type", "Page"))
        .collect()
}

/// Every slide written as a form for a sheet to place.
fn forms(objects: &[Object]) -> Vec<&Object> {
    objects
        .iter()
        .filter(|object| names(&object.dict, "Subtype", "Form"))
        .collect()
}

/// The content stream of a page object.
fn contents<'a>(objects: &'a [Object], page: &Object) -> &'a [u8] {
    let id = ref_after(&page.dict, "Contents").expect("a page names its contents");
    objects
        .iter()
        .find(|object| object.number == id)
        .and_then(|object| object.stream.as_deref())
        .expect("the content stream")
}

/// Every `cm` a content stream states, in order.
fn matrices(content: &[u8]) -> Vec<[f64; 6]> {
    let tokens = tokens(content);
    let mut out = Vec::new();
    let mut operands: Vec<f64> = Vec::new();
    for token in tokens {
        match token {
            Token::Num(value) => operands.push(value),
            Token::Op(op) => {
                if op == "cm" && operands.len() >= 6 {
                    let at = operands.len() - 6;
                    let mut matrix = [0.0; 6];
                    matrix.copy_from_slice(&operands[at..]);
                    out.push(matrix);
                }
                operands.clear();
            }
            _ => operands.clear(),
        }
    }
    out
}

/// Every `re` rectangle a content stream states, in order.
fn rects(content: &[u8]) -> Vec<[f64; 4]> {
    let tokens = tokens(content);
    let mut out = Vec::new();
    let mut operands: Vec<f64> = Vec::new();
    for token in tokens {
        match token {
            Token::Num(value) => operands.push(value),
            Token::Op(op) => {
                if op == "re" && operands.len() >= 4 {
                    let at = operands.len() - 4;
                    let mut rect = [0.0; 4];
                    rect.copy_from_slice(&operands[at..]);
                    out.push(rect);
                }
                operands.clear();
            }
            _ => operands.clear(),
        }
    }
    out
}

/// How many lines a content stream draws: one `m` followed by one `l`.
fn line_count(content: &[u8]) -> usize {
    tokens(content)
        .iter()
        .filter(|token| **token == Token::Op("l".to_string()))
        .count()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn a_layout_fills_its_sheets_and_the_last_one_takes_what_is_left() {
    let svg = slide("#336699");
    for (slots, count, sheets) in [
        (HandoutSlots::Two, 5, 3),
        (HandoutSlots::Three, 3, 1),
        (HandoutSlots::Four, 7, 2),
        (HandoutSlots::Six, 13, 3),
        (HandoutSlots::Nine, 13, 2),
    ] {
        let deck: Vec<PdfPage<'_>> = (0..count).map(|_| PdfPage::new(&svg, &[])).collect();
        let out = export(&deck, &handout(slots, Paper::A4)).expect("export");
        let objects = objects(&out.pdf);
        assert_eq!(
            pages(&objects).len(),
            sheets,
            "{slots:?} over {count} slides"
        );
        // One form per slide, named once each, however many sheets.
        assert_eq!(forms(&objects).len(), count);
    }
}

#[test]
fn the_sheet_is_the_paper_the_layout_asks_for() {
    let svg = slide("#336699");
    let deck = [PdfPage::new(&svg, &[])];
    for (slots, paper, expected) in [
        (HandoutSlots::Two, Paper::A4, [595.2756, 841.8898]),
        (HandoutSlots::Six, Paper::A4, [595.2756, 841.8898]),
        (HandoutSlots::Three, Paper::Letter, [612.0, 792.0]),
        // Four is the layout PowerPoint turns on its side.
        (HandoutSlots::Four, Paper::A4, [841.8898, 595.2756]),
        (HandoutSlots::Four, Paper::Letter, [792.0, 612.0]),
    ] {
        let out = export(&deck, &handout(slots, paper)).expect("export");
        let objects = objects(&out.pdf);
        let sheet = pages(&objects)[0];
        let media = numbers_after(&sheet.dict, "MediaBox");
        assert!(
            close(media[2], expected[0]) && close(media[3], expected[1]),
            "{slots:?} on {paper:?}: {media:?}"
        );
    }
}

#[test]
fn a_slide_is_placed_where_its_frame_is_drawn() {
    // The `cm` that places a slide and the `re` that frames it are
    // written by different code paths; the frame is a second statement
    // of where the slide went, so the two agreeing is a reading rather
    // than a restatement of one number.
    let svg = slide("#336699");
    let deck: Vec<PdfPage<'_>> = (0..4).map(|_| PdfPage::new(&svg, &[])).collect();
    let out = export(&deck, &handout(HandoutSlots::Four, Paper::A4)).expect("export");
    let objects = objects(&out.pdf);
    let sheet = pages(&objects)[0];
    let content = contents(&objects, sheet);

    let form = forms(&objects)[0];
    let bbox = numbers_after(&form.dict, "BBox");
    assert!(close(bbox[2], 720.0) && close(bbox[3], 405.0), "{bbox:?}");

    let placed = matrices(content);
    let frames = rects(content);
    assert_eq!(placed.len(), 4, "one `cm` per slide");
    assert_eq!(frames.len(), 4, "one frame per slide");
    for (matrix, frame) in placed.iter().zip(&frames) {
        // The slide is scaled alike on both axes and not turned.
        assert!(close(matrix[0], matrix[3]), "{matrix:?}");
        assert!(close(matrix[1], 0.0) && close(matrix[2], 0.0), "{matrix:?}");
        assert!(
            close(frame[0], matrix[4]) && close(frame[1], matrix[5]),
            "{frame:?} {matrix:?}"
        );
        assert!(close(frame[2], bbox[2] * matrix[0]), "{frame:?} {matrix:?}");
        assert!(close(frame[3], bbox[3] * matrix[3]), "{frame:?} {matrix:?}");
    }

    // Four to a sheet is two columns by two rows, so the slides sit at
    // two lefts and two bottoms, each used twice.
    let mut lefts: Vec<f64> = placed.iter().map(|m| m[4]).collect();
    lefts.sort_by(f64::total_cmp);
    lefts.dedup_by(|a, b| close(*a, *b));
    assert_eq!(lefts.len(), 2, "{placed:?}");
    let mut bottoms: Vec<f64> = placed.iter().map(|m| m[5]).collect();
    bottoms.sort_by(f64::total_cmp);
    bottoms.dedup_by(|a, b| close(*a, *b));
    assert_eq!(bottoms.len(), 2, "{placed:?}");
}

#[test]
fn nine_to_a_sheet_is_three_columns_by_three_rows() {
    let svg = slide("#336699");
    let deck: Vec<PdfPage<'_>> = (0..9).map(|_| PdfPage::new(&svg, &[])).collect();
    let out = export(&deck, &handout(HandoutSlots::Nine, Paper::A4)).expect("export");
    let objects = objects(&out.pdf);
    let written = pages(&objects);
    assert_eq!(written.len(), 1, "nine slides take one sheet");
    let media = numbers_after(&written[0].dict, "MediaBox");
    assert!(
        close(media[2], 595.2756),
        "the sheet is portrait: {media:?}"
    );
    let content = contents(&objects, written[0]);
    let placed = matrices(content);
    assert_eq!(placed.len(), 9, "one `cm` per slide");
    let distinct = |mut values: Vec<f64>| {
        values.sort_by(f64::total_cmp);
        values.dedup_by(|a, b| close(*a, *b));
        values.len()
    };
    assert_eq!(
        distinct(placed.iter().map(|m| m[4]).collect()),
        3,
        "{placed:?}"
    );
    assert_eq!(
        distinct(placed.iter().map(|m| m[5]).collect()),
        3,
        "{placed:?}"
    );
}

#[test]
fn every_slide_of_a_sheet_fits_inside_the_paper() {
    let svg = slide("#336699");
    for slots in [
        HandoutSlots::Two,
        HandoutSlots::Three,
        HandoutSlots::Four,
        HandoutSlots::Six,
        HandoutSlots::Nine,
    ] {
        let deck: Vec<PdfPage<'_>> = (0..slots_count(slots))
            .map(|_| PdfPage::new(&svg, &[]))
            .collect();
        let out = export(&deck, &handout(slots, Paper::A4)).expect("export");
        let objects = objects(&out.pdf);
        let sheet = pages(&objects)[0];
        let media = numbers_after(&sheet.dict, "MediaBox");
        for frame in rects(contents(&objects, sheet)) {
            assert!(
                frame[0] >= 0.0
                    && frame[1] >= 0.0
                    && frame[0] + frame[2] <= media[2] + 0.01
                    && frame[1] + frame[3] <= media[3] + 0.01,
                "{slots:?}: {frame:?} does not fit {media:?}"
            );
        }
    }
}

fn slots_count(slots: HandoutSlots) -> usize {
    match slots {
        HandoutSlots::Two => 2,
        HandoutSlots::Three => 3,
        HandoutSlots::Four => 4,
        HandoutSlots::Six => 6,
        HandoutSlots::Nine => 9,
    }
}

#[test]
fn three_to_a_sheet_rules_the_column_beside_the_slides_and_no_other_layout_does() {
    let svg = slide("#336699");
    for slots in [
        HandoutSlots::Two,
        HandoutSlots::Three,
        HandoutSlots::Four,
        HandoutSlots::Six,
        HandoutSlots::Nine,
    ] {
        let deck: Vec<PdfPage<'_>> = (0..slots_count(slots))
            .map(|_| PdfPage::new(&svg, &[]))
            .collect();
        let out = export(&deck, &handout(slots, Paper::A4)).expect("export");
        let objects = objects(&out.pdf);
        let sheet = pages(&objects)[0];
        let content = contents(&objects, sheet);
        let lines = line_count(content);
        if slots == HandoutSlots::Three {
            assert!(lines > 0, "three-up rules its blank column");
            // The lines lie to the right of every slide, which is what
            // the blank column is.
            let right_edges: Vec<f64> = rects(content).iter().map(|r| r[0] + r[2]).collect();
            let starts: Vec<f64> = tokens(content)
                .windows(3)
                .filter_map(|window| match window {
                    [Token::Num(x), Token::Num(_), Token::Op(op)] if op == "m" => Some(*x),
                    _ => None,
                })
                .collect();
            assert_eq!(starts.len(), lines, "every line starts once");
            for start in &starts {
                assert!(
                    right_edges.iter().all(|edge| *start >= *edge),
                    "a line starts at {start} but a slide reaches {right_edges:?}"
                );
            }
        } else {
            assert_eq!(lines, 0, "{slots:?} rules nothing");
        }
    }
}

#[test]
fn a_notes_page_takes_no_slot_and_follows_the_sheets_at_its_own_size() {
    let svg = slide("#336699");
    let notes_svg = slide("#ffffff");
    let deck = [
        PdfPage::new(&svg, &[]),
        PdfPage {
            notes: true,
            ..PdfPage::new(&notes_svg, &[])
        },
        PdfPage::new(&svg, &[]),
    ];
    let out = export(&deck, &handout(HandoutSlots::Two, Paper::A4)).expect("export");
    let objects = objects(&out.pdf);
    let written = pages(&objects);
    assert_eq!(written.len(), 2, "one sheet for the slides, one notes page");

    let sheet = numbers_after(&written[0].dict, "MediaBox");
    assert!(close(sheet[2], 595.2756), "the sheet is A4: {sheet:?}");
    let notes = numbers_after(&written[1].dict, "MediaBox");
    assert!(
        close(notes[2], 720.0) && close(notes[3], 405.0),
        "the notes page keeps its own size: {notes:?}"
    );
    // Both slides went on the one sheet, and the notes page is drawn
    // directly rather than placed as a form.
    assert_eq!(forms(&objects).len(), 2);
    assert_eq!(matrices(contents(&objects, written[0])).len(), 2);
}

#[test]
fn the_same_deck_twice_is_byte_identical_on_paper() {
    let svg = slide("#336699");
    let deck: Vec<PdfPage<'_>> = (0..5).map(|_| PdfPage::new(&svg, &[])).collect();
    let options = handout(HandoutSlots::Three, Paper::Letter);
    let first = export(&deck, &options).expect("export");
    let second = export(&deck, &options).expect("export");
    assert_eq!(first.pdf, second.pdf);
    assert!(first.undrawn.is_empty(), "{:?}", first.undrawn);
}
