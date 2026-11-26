//! Where a body's lines are drawn is where the layout places them
//! (SlideGlance 1's `placed_lines_are_the_lines_the_renderer_draws` and
//! `placed_lines_break_where_the_deck_says_they_break`): the layout sizes a
//! box by the same figures, so a box it reserved holds the words where they
//! are drawn, broken where the deck's line-breaking rules break them.

use slideglance_font::text_model::{
    AutoFit, BulletType, KinsokuSets, ParagraphProperties, SpacingValue, TextBody, VerticalAnchor,
};
use slideglance_font::{HeuristicTextMeasurer, Kinsoku, KinsokuLevel, TextMeasurer};
use slideglance_units::{Emu, HundredthPt};

use super::{PX_PER_PT, body, paragraph, run};
use crate::drawn::frame::placement;
use crate::drawn::layout::body_layout;
use crate::drawn::prepare::prepare;
use crate::drawn::{DrawRequest, DrawnBody, draw_body};

/// `body` drawn in a `w` by `h` px frame at the counter-scale `correction`.
fn drawn(
    body: &TextBody,
    (w, h): (f64, f64),
    correction: f64,
    kinsoku: &Kinsoku,
    measurer: &dyn TextMeasurer,
) -> DrawnBody {
    let none = |_: usize, _: usize| false;
    draw_body(
        &DrawRequest {
            body,
            width: w,
            height: h,
            correction,
            is_table_cell: false,
            kinsoku,
            equations: None,
            highlighted: &none,
        },
        measurer,
    )
}

/// Two left-aligned paragraphs of wrapping words at 18 pt, inset as a text
/// box is, changed by `edit`.
fn case(anchor: VerticalAnchor, spacing: Option<f64>, edit: &dyn Fn(&mut TextBody)) -> TextBody {
    let props = ParagraphProperties {
        line_spacing: spacing,
        bullet: Some(BulletType::None),
        ..ParagraphProperties::default()
    };
    let mut b = body(vec![
        paragraph(
            props.clone(),
            vec![run(
                "a wrapping sentence long enough to take several lines in this narrow box",
                18.0,
            )],
        ),
        paragraph(props, vec![run("and a second paragraph", 18.0)]),
    ]);
    let bp = &mut b.body_properties;
    bp.anchor = anchor;
    bp.margin_left = Emu::new(91_440);
    bp.margin_right = Emu::new(91_440);
    bp.margin_top = Emu::new(45_720);
    bp.margin_bottom = Emu::new(45_720);
    edit(&mut b);
    b
}

#[test]
fn placed_lines_are_the_lines_the_renderer_draws() {
    let plain = |_: &mut TextBody| {};
    let mut cases: Vec<(&str, TextBody, (f64, f64), f64)> = Vec::new();
    for (name, anchor, spacing) in [
        ("top", VerticalAnchor::T, None),
        ("centre", VerticalAnchor::Ctr, None),
        ("bottom", VerticalAnchor::B, None),
        (
            "centre with stated spacing",
            VerticalAnchor::Ctr,
            Some(150_000.0),
        ),
    ] {
        cases.push((name, case(anchor, spacing, &plain), (384.0, 192.0), 1.0));
    }
    cases.push((
        "normAutofit",
        case(VerticalAnchor::T, None, &|b| {
            b.body_properties.auto_fit = AutoFit::NormAutofit;
            b.body_properties.font_scale = 0.625;
            b.body_properties.ln_spc_reduction = 0.1;
        }),
        (384.0, 96.0),
        1.0,
    ));
    cases.push((
        "anchorCtr",
        case(VerticalAnchor::T, None, &|b| {
            b.body_properties.anchor_center = true;
        }),
        (384.0, 192.0),
        1.0,
    ));
    cases.push((
        "inside a scaled group",
        case(VerticalAnchor::Ctr, None, &plain),
        (384.0, 192.0),
        0.4,
    ));
    // Every case is run and every failure collected, so one break in the
    // shared placement shows which bodies it reaches.
    let measurer = HeuristicTextMeasurer;
    let kinsoku = Kinsoku::default();
    let mut failures = Vec::new();
    for (name, body, size, correction) in cases {
        let lines = drawn(&body, size, correction, &kinsoku, &measurer).lines;
        let prepared = prepare(&body, size).body;
        let layout = body_layout(&prepared, size, &kinsoku, &measurer, correction);
        let placed = placement(&prepared, &layout, &kinsoku, false, &measurer);
        if placed.len() != lines.len() {
            failures.push(format!(
                "{name}: {} lines placed, {} drawn",
                placed.len(),
                lines.len()
            ));
            continue;
        }
        for (i, (place, line)) in placed.iter().zip(&lines).enumerate() {
            if (place.baseline - line.baseline).abs() >= 0.5 {
                failures.push(format!(
                    "{name}: line {i} baseline placed {}, drawn {}",
                    place.baseline, line.baseline
                ));
            }
            if (place.anchor_x - line.words.0).abs() >= 0.5 {
                failures.push(format!(
                    "{name}: line {i} x placed {}, drawn {}",
                    place.anchor_x, line.words.0
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The deck's own line-breaking sets reach the drawing and the placement
/// alike: the sets here forbid opening a line with `X`, which no built-in
/// table mentions, so both take the character before it down.
#[test]
fn placed_lines_break_where_the_deck_says_they_break() {
    let props = ParagraphProperties {
        bullet: Some(BulletType::None),
        ..ParagraphProperties::default()
    };
    let mut b = body(vec![paragraph(
        props,
        vec![run("가나다라마바사아자차Xㅏㅑㅓ", 20.0)],
    )]);
    b.body_properties.margin_top = Emu::new(0);
    let kinsoku = Kinsoku::of(
        KinsokuLevel::Strict,
        Some(KinsokuSets {
            lang: None,
            no_start_chars: "X".to_owned(),
            no_end_chars: String::new(),
        }),
    );
    let size = (10.0 * 20.0 * PX_PER_PT, 192.0);
    let measurer = HeuristicTextMeasurer;
    let lines = drawn(&b, size, 1.0, &kinsoku, &measurer).lines;
    let first_drawn: usize = lines
        .first()
        .expect("a drawn first line")
        .pieces
        .iter()
        .map(|p| p.text.chars().count())
        .sum();
    let prepared = prepare(&b, size).body;
    let layout = body_layout(&prepared, size, &kinsoku, &measurer, 1.0);
    let placed = placement(&prepared, &layout, &kinsoku, false, &measurer);
    let first = placed.first().expect("a placed first line");
    assert_eq!(first.line.end - first.line.start, first_drawn);
    // `X` may not open the second line, so the first line gives up the
    // character before it.
    assert!(first_drawn < 10, "{first_drawn}");
}

/// Three paragraphs with a space before and after each, held `anchor`,
/// with `@spcFirstLastPara` as `first_last` says and every line spaced
/// `spacing`.
fn spaced_case(anchor: VerticalAnchor, first_last: bool, spacing: Option<f64>) -> TextBody {
    let pts = |value: i64| {
        Some(SpacingValue::Pts {
            value: HundredthPt::new(value),
        })
    };
    let props = ParagraphProperties {
        line_spacing: spacing,
        space_before: pts(1800),
        space_after: pts(900),
        bullet: Some(BulletType::None),
        ..ParagraphProperties::default()
    };
    let mut b = body(vec![
        paragraph(props.clone(), vec![run("first paragraph", 18.0)]),
        paragraph(props.clone(), vec![run("second paragraph", 18.0)]),
        paragraph(props, vec![run("last paragraph", 18.0)]),
    ]);
    let bp = &mut b.body_properties;
    bp.anchor = anchor;
    bp.spc_first_last_para = first_last;
    bp.margin_left = Emu::new(91_440);
    bp.margin_right = Emu::new(91_440);
    bp.margin_top = Emu::new(45_720);
    bp.margin_bottom = Emu::new(45_720);
    b
}

/// A block held at the middle or the foot is held by the same height in
/// the drawing and in the layout's placement, with
/// `@spcFirstLastPara` set or not: the lines a caret and a measurement
/// stand on are the lines the renderer draws.
#[test]
fn placed_lines_are_held_by_the_first_and_last_spacing_as_drawn() {
    let measurer = HeuristicTextMeasurer;
    let kinsoku = Kinsoku::default();
    let size = (384.0, 240.0);
    let mut failures = Vec::new();
    for anchor in [VerticalAnchor::T, VerticalAnchor::Ctr, VerticalAnchor::B] {
        for first_last in [false, true] {
            for spacing in [None, Some(80_000.0), Some(150_000.0)] {
                let name = format!("{anchor:?} fl={first_last} spacing={spacing:?}");
                let body = spaced_case(anchor, first_last, spacing);
                let lines = drawn(&body, size, 1.0, &kinsoku, &measurer).lines;
                let prepared = prepare(&body, size).body;
                let layout = body_layout(&prepared, size, &kinsoku, &measurer, 1.0);
                let placed = placement(&prepared, &layout, &kinsoku, false, &measurer);
                if placed.len() != lines.len() {
                    failures.push(format!(
                        "{name}: {} lines placed, {} drawn",
                        placed.len(),
                        lines.len()
                    ));
                    continue;
                }
                for (i, (place, line)) in placed.iter().zip(&lines).enumerate() {
                    if (place.baseline - line.baseline).abs() >= 0.5 {
                        failures.push(format!(
                            "{name}: line {i} baseline placed {}, drawn {}",
                            place.baseline, line.baseline
                        ));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
