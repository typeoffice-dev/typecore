//! The space a container keeps between its items and inside its frame: its gaps and padding as
//! laid out, the band each gap covers, and how many items stand side by side.

use typecore_layout::{Axis, GapBand, Laid, Spacing};

use super::*;

const CM: f32 = 360_000.0;

fn cm(v: f32) -> i64 {
    (v * CM) as i64
}

/// The frame at `(x, y)` as wide and as tall as `cx` by `cy`, in centimetres.
fn frame(x: f32, y: f32, cx: f32, cy: f32) -> Frame {
    Frame {
        x: cm(x),
        y: cm(y),
        cx: cm(cx),
        cy: cm(cy),
    }
}

fn gap(across: f32, down: f32) -> Size<LengthPercentage> {
    Size {
        width: length(across * CM),
        height: length(down * CM),
    }
}

fn padded(all: f32) -> Rect<LengthPercentage> {
    let side = length(all * CM);
    Rect {
        left: side,
        right: side,
        top: side,
        bottom: side,
    }
}

/// A container `box` of `style` holding boxes of `sizes`, in centimetres, laid out.
fn holding(style: Style, sizes: &[(f32, f32)]) -> Laid<&'static str> {
    let children = ["a", "b", "c", "d", "e"]
        .iter()
        .zip(sizes)
        .map(|(key, (w, h))| {
            let style = Style {
                flex_shrink: 0.0,
                ..sized(w * CM, h * CM)
            };
            boxed(key, style)
        })
        .collect();
    let root = LayoutNode::container("box", style, children);
    layout(&root, (None, None), no_leaves).unwrap()
}

fn between(axis: Axis, area: Frame) -> GapBand {
    GapBand {
        axis,
        area,
        overlaps: false,
    }
}

#[test]
fn the_gaps_of_a_row_stand_between_its_items_across_the_room_inside_its_padding() {
    let laid = holding(
        Style {
            gap: gap(1.0, 0.0),
            padding: padded(0.5),
            ..sized(24.0 * CM, 3.0 * CM)
        },
        &[(4.0, 1.0), (4.0, 2.0), (4.0, 1.0)],
    );
    assert_eq!(
        laid.nodes["box"].spacing,
        Some(Spacing {
            gap: (cm(1.0), 0),
            padding: [cm(0.5); 4],
        })
    );
    assert_eq!(laid.nodes["a"].spacing, Some(Spacing::default()));
    assert_eq!(laid.content(&"box"), Some(frame(0.5, 0.5, 23.0, 2.0)));
    assert_eq!(
        laid.gaps(&"box"),
        [
            between(Axis::Row, frame(4.5, 0.5, 1.0, 2.0)),
            between(Axis::Row, frame(9.5, 0.5, 1.0, 2.0)),
        ]
    );
    assert_eq!(laid.content(&"none"), None);
    assert_eq!(laid.gaps(&"none"), []);
}

#[test]
fn a_column_and_a_reversed_row_keep_the_same_bands_between_neighbours() {
    let column = holding(
        Style {
            flex_direction: FlexDirection::Column,
            gap: gap(0.0, 0.5),
            ..sized(6.0 * CM, 10.0 * CM)
        },
        &[(4.0, 1.0), (4.0, 2.0)],
    );
    assert_eq!(
        column.gaps(&"box"),
        [between(Axis::Column, frame(0.0, 1.0, 6.0, 0.5))]
    );
    // b stands left of a: 16 to 20 cm and 21 to 24 cm.
    let reversed = holding(
        Style {
            flex_direction: FlexDirection::RowReverse,
            gap: gap(1.0, 0.0),
            ..sized(24.0 * CM, 2.0 * CM)
        },
        &[(3.0, 1.0), (4.0, 1.0)],
    );
    assert_eq!(
        reversed.gaps(&"box"),
        [between(Axis::Row, frame(20.0, 0.0, 1.0, 2.0))]
    );
}

/// Within a line a band is as tall as the line's items; between two lines it runs across the
/// room of the container.
#[test]
fn a_wrapping_row_has_the_gaps_of_each_line_and_those_between_its_lines() {
    let laid = holding(
        Style {
            flex_wrap: FlexWrap::Wrap,
            align_content: AlignContent::START,
            gap: gap(1.0, 0.5),
            ..sized(12.0 * CM, 8.0 * CM)
        },
        &[(5.0, 1.0), (5.0, 2.0), (5.0, 1.0), (5.0, 1.0)],
    );
    assert_eq!(laid.frames["c"], frame(0.0, 2.5, 5.0, 1.0));
    assert_eq!(
        laid.gaps(&"box"),
        [
            between(Axis::Row, frame(5.0, 0.0, 1.0, 2.0)),
            between(Axis::Row, frame(5.0, 2.5, 1.0, 1.0)),
            between(Axis::Column, frame(0.0, 2.0, 12.0, 0.5)),
        ]
    );
    assert_eq!(laid.abreast(&"box"), 2);
}

#[test]
fn a_gap_is_longer_than_the_shortest_item_taken_from_nothing() {
    let row = |across: f32| {
        let style = Style {
            gap: gap(across, 0.0),
            ..sized(24.0 * CM, 2.0 * CM)
        };
        holding(style, &[(4.0, 2.0), (3.0, 2.0), (5.0, 1.0)])
    };
    let laid = row(-1.0);
    assert_eq!(laid.gap_limit(&"box", Axis::Row), Some(cm(-3.0)));
    assert_eq!(laid.gap_limit(&"box", Axis::Column), None);
    assert!(laid.gaps_below_limit(&"box").is_empty());
    assert_eq!(laid.gap_limit(&"a", Axis::Row), None);
    for across in [-3.0, -4.0] {
        let below = row(across).gaps_below_limit(&"box");
        assert_eq!(below, [(Axis::Row, cm(-3.0))]);
    }
    // Two lines: across the flow the narrower one counts.
    let wrapped = Style {
        flex_wrap: FlexWrap::Wrap,
        align_content: AlignContent::START,
        ..sized(8.0 * CM, 9.0 * CM)
    };
    let laid = holding(wrapped, &[(4.0, 2.0), (4.0, 2.0), (4.0, 1.0)]);
    assert_eq!(laid.gap_limit(&"box", Axis::Column), Some(cm(-1.0)));
}

/// Items closer than nothing cover each other: the band is the part both cover.
#[test]
fn a_gap_below_nothing_is_the_part_both_items_cover() {
    let laid = holding(
        Style {
            gap: gap(-1.0, 0.0),
            ..sized(24.0 * CM, 2.0 * CM)
        },
        &[(4.0, 2.0), (4.0, 2.0)],
    );
    assert_eq!(laid.frames["b"].x, cm(3.0));
    assert_eq!(laid.nodes["box"].spacing.unwrap().gap, (cm(-1.0), 0));
    assert_eq!(
        laid.gaps(&"box"),
        [GapBand {
            axis: Axis::Row,
            area: frame(3.0, 0.0, 1.0, 2.0),
            overlaps: true,
        }]
    );
}

/// A gap written as a percent is one of the room inside the padding, which is where taffy puts
/// the items.
#[test]
fn a_gap_in_percent_is_a_share_of_the_room_inside_the_padding() {
    let laid = holding(
        Style {
            gap: Size {
                width: percent(0.1),
                height: zero(),
            },
            padding: padded(2.0),
            ..sized(24.0 * CM, 6.0 * CM)
        },
        &[(4.0, 2.0), (4.0, 2.0)],
    );
    let across = laid.nodes["box"].spacing.unwrap().along(Axis::Row);
    assert_eq!(across, cm(2.0));
    assert_eq!(laid.frames["b"].x, laid.frames["a"].x + cm(4.0) + across);
}

#[test]
fn a_grids_gaps_stand_between_its_tracks_across_all_of_them() {
    let laid = holding(
        Style {
            display: Display::Grid,
            grid_template_columns: vec![length(2.0 * CM), length(3.0 * CM), length(2.0 * CM)],
            grid_auto_rows: vec![length(CM)],
            align_content: AlignContent::START,
            gap: gap(0.5, 0.25),
            ..sized(20.0 * CM, 10.0 * CM)
        },
        &[(1.0, 1.0); 4],
    );
    assert_eq!(
        laid.gaps(&"box"),
        [
            between(Axis::Row, frame(2.0, 0.0, 0.5, 2.25)),
            between(Axis::Row, frame(5.5, 0.0, 0.5, 2.25)),
            between(Axis::Column, frame(0.0, 1.0, 8.0, 0.25)),
        ]
    );
    assert_eq!(laid.abreast(&"box"), 3);
}

/// A column that wraps stands its lines side by side; a flow in blocks, an empty container and
/// a key of no container count one.
#[test]
fn how_many_items_stand_side_by_side_follows_the_flow() {
    let column = |wrap| {
        holding(
            Style {
                flex_direction: FlexDirection::Column,
                flex_wrap: wrap,
                ..sized(20.0 * CM, 3.0 * CM)
            },
            &[(2.0, 2.0); 3],
        )
    };
    assert_eq!(column(FlexWrap::NoWrap).abreast(&"box"), 1);
    assert_eq!(column(FlexWrap::Wrap).abreast(&"box"), 3);
    let row = holding(Style::default(), &[(2.0, 2.0); 4]);
    assert_eq!(row.abreast(&"box"), 4);
    // Lines of one item each, the lower ones shorter and begun farther along where the lines
    // are centred.
    for (justify, direction) in [
        (JustifyContent::START, FlexDirection::Row),
        (JustifyContent::CENTER, FlexDirection::Row),
        (JustifyContent::START, FlexDirection::RowReverse),
    ] {
        let stacked = holding(
            Style {
                flex_direction: direction,
                flex_wrap: FlexWrap::Wrap,
                justify_content: justify,
                align_content: AlignContent::START,
                ..sized(6.0 * CM, 9.0 * CM)
            },
            &[(6.0, 2.0), (4.0, 2.0), (4.0, 2.0)],
        );
        assert_eq!(stacked.abreast(&"box"), 1, "{justify:?} {direction:?}");
    }
    let block = Style {
        display: Display::Block,
        ..Style::default()
    };
    assert_eq!(holding(block, &[(2.0, 2.0); 4]).abreast(&"box"), 1);
    assert_eq!(holding(Style::default(), &[]).abreast(&"box"), 1);
    assert_eq!(row.abreast(&"none"), 1);
}

/// An item alone on its line is a line to a drag, which goes before or after it by the half of
/// it the point is in.
#[test]
fn a_drag_over_lines_of_one_item_goes_beside_the_item_it_is_over() {
    let laid = holding(
        Style {
            flex_wrap: FlexWrap::Wrap,
            align_content: AlignContent::START,
            ..sized(6.0 * CM, 9.0 * CM)
        },
        &[(6.0, 2.0); 3],
    );
    let over = |x| {
        let place = laid.insertion(&"box", cm(x), cm(3.0), None).unwrap();
        (place.index, place.before)
    };
    assert_eq!(over(1.0), (1, Some("b")));
    assert_eq!(over(5.0), (2, Some("c")));
}

/// A row in right-to-left text runs leftward, and one reversed in it runs rightward again, so a
/// drag counts their places the way they stand.
#[test]
fn a_row_in_right_to_left_text_counts_its_places_from_the_right() {
    let row = |flex_direction| {
        holding(
            Style {
                direction: Direction::Rtl,
                flex_direction,
                gap: gap(1.0, 0.0),
                ..sized(24.0 * CM, 2.0 * CM)
            },
            &[(4.0, 1.0), (4.0, 1.0)],
        )
    };
    // a at 20 to 24 cm, b at 15 to 19 cm.
    let laid = row(FlexDirection::Row);
    assert_eq!(laid.frames["a"].x, cm(20.0));
    let place = laid.insertion(&"box", cm(18.5), cm(0.5), None).unwrap();
    assert_eq!((place.index, place.before), (1, Some("b")));
    // a at 0 to 4 cm, b at 5 to 9 cm.
    let laid = row(FlexDirection::RowReverse);
    assert_eq!(laid.frames["a"].x, 0);
    let place = laid.insertion(&"box", cm(5.5), cm(0.5), None).unwrap();
    assert_eq!((place.index, place.before), (1, Some("b")));
}
