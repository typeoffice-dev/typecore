//! The layout tree laid out by taffy and read back as whole-EMU frames.

use typecore_font::text_model::{Paragraph, ParagraphProperties, RunProperties, TextRun};
use typecore_font::{HeuristicTextMeasurer, Kinsoku};
use typecore_layout::taffy::prelude::*;
use typecore_layout::taffy::{Clear, Direction, Float};
use typecore_layout::{Frame, LayoutError, LayoutNode, LeafSize, MeasureConstraint, layout};
use typecore_text::body::{MeasureConstraint as TextConstraint, MeasureContext, TextRequest};
use typecore_units::Pt;

mod cells;
mod edit;
mod fit;
mod placement;
mod snap;
mod spacing;
mod tracks;

const EMU_PER_PX: f64 = 9525.0;

type Node = LayoutNode<&'static str, TextRequest>;

fn ctx() -> MeasureContext<'static> {
    MeasureContext::new(Box::new(HeuristicTextMeasurer), Kinsoku::default())
}

fn words(text: &str, size_pt: f64) -> TextRequest {
    TextRequest::new(
        vec![Paragraph {
            runs: vec![TextRun {
                text: text.to_owned(),
                properties: RunProperties {
                    font_size: Some(Pt::new(size_pt)),
                    font_family: Some("Arial".into()),
                    ..RunProperties::default()
                },
                field_type: None,
            }],
            properties: ParagraphProperties::default(),
            end_para_run_properties: None,
        }],
        Pt::new(size_pt),
    )
}

/// Text measured in px and answered in EMU, as the document build measures it.
fn measure_text<'c>(
    ctx: &'c mut MeasureContext<'static>,
) -> impl FnMut(&TextRequest, MeasureConstraint) -> Result<LeafSize, String> + 'c {
    move |request, c| {
        let m = ctx.measure_text(
            request,
            TextConstraint {
                width: c.width.map(|w| w / EMU_PER_PX),
                height: c.height.map(|h| h / EMU_PER_PX),
            },
        );
        Ok(LeafSize {
            width: m.width * EMU_PER_PX,
            height: m.height * EMU_PER_PX,
        })
    }
}

fn no_leaves(_: &TextRequest, _: MeasureConstraint) -> Result<LeafSize, String> {
    Ok(LeafSize::default())
}

fn sized(w: f32, h: f32) -> Style {
    Style {
        size: Size {
            width: length(w),
            height: length(h),
        },
        ..Style::default()
    }
}

fn boxed(key: &'static str, style: Style) -> Node {
    LayoutNode::container(key, style, vec![])
}

/// A line wider than 8,388,608 EMU, where `f32` holds only whole EMU, placed far from
/// the origin: its frame, written to whole EMU and read back as a column, holds the
/// words on the one line they were measured on.
#[test]
fn an_auto_width_text_frame_holds_its_line_when_read_back() {
    let mut ctx = ctx();
    let line =
        "A single line of words long enough to run past eight point seven inches across a slide";
    let root = LayoutNode::container(
        "slide",
        Style {
            padding: Rect {
                left: length(9_525_000.0),
                right: zero(),
                top: zero(),
                bottom: zero(),
            },
            align_items: AlignItems::START,
            ..Style::default()
        },
        vec![LayoutNode::leaf(
            "text",
            Style::default(),
            words(line, 24.0),
        )],
    );
    let frames = layout(&root, (None, None), measure_text(&mut ctx))
        .unwrap()
        .frames;
    let frame = frames["text"];
    assert_eq!(frame.x, 9_525_000);
    assert!(frame.cx > 8_388_608, "the line is only {} EMU", frame.cx);

    let request = words(line, 24.0);
    let read_back = ctx.measure_text(
        &request,
        TextConstraint {
            width: Some(frame.cx as f64 / EMU_PER_PX),
            height: None,
        },
    );
    assert_eq!(read_back.lines.len(), 1);
}

/// A leaf at a definite width is as tall as its words measure at that width.
#[test]
fn a_leaf_at_a_definite_width_is_as_tall_as_its_words() {
    let mut ctx = ctx();
    let text = "Words enough to wrap onto several lines in a narrow column of a slide";
    let width = 1_905_000.0; // 200 px
    let root = LayoutNode::container(
        "slide",
        Style {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::START,
            ..sized(9_144_000.0, 6_858_000.0)
        },
        vec![LayoutNode::leaf(
            "text",
            Style {
                size: Size {
                    width: length(width),
                    height: auto(),
                },
                ..Style::default()
            },
            words(text, 18.0),
        )],
    );
    let frames = layout(&root, (None, None), measure_text(&mut ctx))
        .unwrap()
        .frames;
    let measured = ctx.measure_text(
        &words(text, 18.0),
        TextConstraint {
            width: Some(width / EMU_PER_PX),
            height: None,
        },
    );
    assert!(measured.lines.len() > 1);
    assert_eq!(frames["text"].cx, width as i64);
    assert_eq!(
        frames["text"].cy,
        (measured.height * EMU_PER_PX).ceil() as i64
    );
}

/// An exact half EMU goes to the even whole EMU, on a position and on a size.
#[test]
fn an_exact_half_rounds_to_the_even_emu() {
    let root = LayoutNode::container(
        "root",
        Style {
            padding: Rect {
                left: length(0.5),
                right: zero(),
                top: length(1.5),
                bottom: zero(),
            },
            align_items: AlignItems::START,
            ..Style::default()
        },
        vec![boxed("a", sized(2.5, 3.5))],
    );
    let frames = layout(&root, (None, None), no_leaves).unwrap().frames;
    assert_eq!(
        frames["a"],
        Frame {
            x: 0,
            y: 2,
            cx: 2,
            cy: 4
        }
    );
}

/// A row shares its width less its gaps among its growing children, which tile it.
#[test]
fn a_row_tiles_its_width_less_the_gaps() {
    let child = |k| {
        boxed(
            k,
            Style {
                flex_grow: 1.0,
                flex_basis: length(0.0),
                ..Style::default()
            },
        )
    };
    let root = LayoutNode::container(
        "row",
        Style {
            gap: Size {
                width: length(100_000.0),
                height: zero(),
            },
            ..sized(1_000_000.0, 500_000.0)
        },
        vec![child("a"), child("b"), child("c")],
    );
    let f = layout(&root, (None, None), no_leaves).unwrap().frames;
    let (a, b, c) = (f["a"], f["b"], f["c"]);
    assert_eq!(a.x, 0);
    assert!((b.x - (a.x + a.cx) - 100_000).abs() <= 1);
    assert!((c.x - (b.x + b.cx) - 100_000).abs() <= 1);
    assert!((c.x + c.cx - 1_000_000).abs() <= 1);
    assert!((a.cx - 266_667).abs() <= 1 && (b.cx - a.cx).abs() <= 1);
    assert_eq!(a.cy, 500_000);
}

/// A column stacks its children in order, each below the last and the gap.
#[test]
fn a_column_stacks_its_children() {
    let root = LayoutNode::container(
        "column",
        Style {
            flex_direction: FlexDirection::Column,
            gap: Size {
                width: zero(),
                height: length(50_000.0),
            },
            ..Style::default()
        },
        vec![
            boxed("a", sized(300_000.0, 200_000.0)),
            boxed("b", sized(300_000.0, 100_000.0)),
        ],
    );
    let f = layout(&root, (None, None), no_leaves).unwrap().frames;
    assert_eq!(f["b"].y, 250_000);
    assert_eq!(f["column"].cy, 350_000);
}

/// Grid tracks share the width by their fractions, and a span takes both.
#[test]
fn grid_tracks_share_the_width_and_a_span_takes_both() {
    let root = LayoutNode::container(
        "grid",
        Style {
            display: Display::Grid,
            grid_template_columns: vec![fr(1.0), fr(2.0)],
            grid_template_rows: vec![length(100_000.0), length(100_000.0)],
            ..sized(900_000.0, 200_000.0)
        },
        vec![
            boxed("one", Style::default()),
            boxed("two", Style::default()),
            boxed(
                "wide",
                Style {
                    grid_column: Line {
                        start: span(2),
                        end: GridPlacement::Auto,
                    },
                    ..Style::default()
                },
            ),
        ],
    );
    let f = layout(&root, (None, None), no_leaves).unwrap().frames;
    assert_eq!((f["one"].x, f["one"].cx), (0, 300_000));
    assert_eq!((f["two"].x, f["two"].cx), (300_000, 600_000));
    assert_eq!(
        (f["wide"].x, f["wide"].y, f["wide"].cx),
        (0, 100_000, 900_000)
    );
}

fn absolute(left: f32, top: f32) -> Style {
    Style {
        position: Position::Absolute,
        inset: Rect {
            left: length(left),
            top: length(top),
            right: auto(),
            bottom: auto(),
        },
        ..sized(100_000.0, 100_000.0)
    }
}

/// A layer child sits at its inset from the layer, or from the element it is anchored to,
/// and its own children move with it.
#[test]
fn a_layer_child_is_placed_from_the_layer_or_from_its_anchor() {
    // The layer is `position: relative`, which is what makes it the containing block of
    // its absolutely positioned children; taffy's default is `static`, as CSS's is.
    let layer = LayoutNode::container(
        "layer",
        Style {
            position: Position::Relative,
            padding: Rect {
                left: length(1_000.0),
                right: zero(),
                top: zero(),
                bottom: zero(),
            },
            ..sized(2_000_000.0, 1_000_000.0)
        },
        vec![
            boxed("target", absolute(500_000.0, 400_000.0)),
            boxed("free", absolute(100_000.0, 50_000.0)),
            LayoutNode::container(
                "badge",
                absolute(20_000.0, 10_000.0),
                vec![boxed("dot", absolute(5_000.0, 5_000.0))],
            )
            .anchored("target"),
        ],
    );
    let root = LayoutNode::container(
        "slide",
        Style {
            padding: Rect {
                left: length(300_000.0),
                right: zero(),
                top: length(200_000.0),
                bottom: zero(),
            },
            ..Style::default()
        },
        vec![layer],
    );
    let f = layout(&root, (None, None), no_leaves).unwrap().frames;
    assert_eq!((f["layer"].x, f["layer"].y), (300_000, 200_000));
    assert_eq!((f["free"].x, f["free"].y), (400_000, 250_000));
    assert_eq!((f["target"].x, f["target"].y), (800_000, 600_000));
    assert_eq!((f["badge"].x, f["badge"].y), (820_000, 610_000));
    assert_eq!((f["dot"].x, f["dot"].y), (825_000, 615_000));
}

#[test]
fn anchors_that_go_nowhere_or_round_in_a_circle_are_refused() {
    let unknown = LayoutNode::container(
        "layer",
        Style::default(),
        vec![boxed("a", absolute(0.0, 0.0)).anchored("missing")],
    );
    assert_eq!(
        layout(&unknown, (None, None), no_leaves).unwrap_err(),
        LayoutError::UnknownAnchor {
            node: "a",
            anchor: "missing"
        }
    );

    let circle = LayoutNode::container(
        "layer",
        Style::default(),
        vec![
            boxed("a", absolute(0.0, 0.0)).anchored("b"),
            boxed("b", absolute(0.0, 0.0)).anchored("a"),
        ],
    );
    assert!(matches!(
        layout(&circle, (None, None), no_leaves).unwrap_err(),
        LayoutError::AnchorCycle(keys) if keys.contains(&"a") && keys.contains(&"b")
    ));

    let own_child = LayoutNode::container(
        "layer",
        Style::default(),
        vec![
            LayoutNode::container(
                "a",
                absolute(0.0, 0.0),
                vec![boxed("inner", absolute(0.0, 0.0))],
            )
            .anchored("inner"),
        ],
    );
    assert!(matches!(
        layout(&own_child, (None, None), no_leaves).unwrap_err(),
        LayoutError::AnchorCycle(_)
    ));

    let in_flow = LayoutNode::container(
        "row",
        Style::default(),
        vec![
            boxed("a", Style::default()),
            boxed("b", Style::default()).anchored("a"),
        ],
    );
    assert_eq!(
        layout(&in_flow, (None, None), no_leaves).unwrap_err(),
        LayoutError::AnchorInFlow("b")
    );
}
