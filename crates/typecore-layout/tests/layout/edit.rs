//! What an editor asks of a laid-out tree while dragging: the container under the pointer,
//! the place among its children, the node an inset is measured from, the grid cell, the
//! smallest size an item's words allow, the items laid out smaller than authored and how far
//! they reach past their layout.

use typecore_layout::{Arrangement, Axis, Insertion, NodeKind, Overflow, Shrunk, TOLD};

use super::*;

const CM: f32 = 360_000.0;

/// A row of `n` boxes, each `width` wide, in a `room`-wide row with a 1 cm gap.
fn row(style: Style, n: usize, width: f32, room: f32) -> Node {
    LayoutNode::container(
        "row",
        Style {
            display: Display::Flex,
            gap: Size {
                width: length(CM),
                height: zero(),
            },
            ..Style {
                size: Size {
                    width: length(room),
                    height: length(2.0 * CM),
                },
                ..style
            }
        },
        ["a", "b", "c", "d", "e"][..n]
            .iter()
            .map(|k| boxed(k, sized(width, CM)))
            .collect(),
    )
}

#[test]
fn a_drag_in_a_row_goes_before_the_first_child_whose_centre_is_past_the_pointer() {
    // Three 4 cm boxes at 0, 5 and 10 cm.
    let laid = layout(
        &row(Style::default(), 3, 4.0 * CM, 24.0 * CM),
        (None, None),
        no_leaves,
    )
    .unwrap();
    let cm = |v: f32| (v * CM) as i64;
    // Between a's centre (2 cm) and b's (7 cm): before b, the line in the gap at 4.5 cm.
    assert_eq!(
        laid.insertion(&"row", cm(3.0), cm(0.5), None),
        Some(Insertion {
            container: "row",
            index: 1,
            before: Some("b"),
            line: ((cm(4.5), 0), (cm(4.5), cm(1.0))),
        })
    );
    // Past every centre: at the end, the line on c's right edge.
    let end = laid.insertion(&"row", cm(13.0), cm(0.5), None).unwrap();
    assert_eq!((end.index, end.before, end.line.0.0), (3, None, cm(14.0)));
    // Dragging a itself to the end: a is left out, so the end is the second place.
    let moved = laid
        .insertion(&"row", cm(13.0), cm(0.5), Some(&"a"))
        .unwrap();
    assert_eq!((moved.index, moved.before), (2, None));
    // Before every centre: the first place, the line on a's left edge.
    let first = laid
        .insertion(&"row", cm(0.5), cm(0.5), Some(&"c"))
        .unwrap();
    assert_eq!(
        (first.index, first.before, first.line.0.0),
        (0, Some("a"), 0)
    );
}

/// A place the caller does not take is passed over for the nearest one it does, and several
/// dragged elements are all left out.
#[test]
fn a_drag_goes_to_the_nearest_place_it_may() {
    // Four 4 cm boxes at 0, 5, 10 and 15 cm.
    let laid = layout(
        &row(Style::default(), 4, 4.0 * CM, 24.0 * CM),
        (None, None),
        no_leaves,
    )
    .unwrap();
    let cm = |v: f32| (v * CM) as i64;
    type Open<'a> = &'a dyn Fn(Option<&str>, Option<&str>) -> bool;
    let place = |x: f32, dragged: &[&&'static str], open: Open<'_>| {
        laid.insertion_where(&"row", cm(x), cm(0.5), dragged, |before, after| {
            open(before.copied(), after.copied())
        })
        .map(|i| (i.index, i.before, i.line.0.0))
    };
    // Nothing goes between b and c: a goes before b or after c, whichever is nearer.
    let whole =
        |before: Option<&str>, after: Option<&str>| (before, after) != (Some("b"), Some("c"));
    assert_eq!(place(9.4, &[&"a"], &whole), Some((0, Some("b"), cm(5.0))));
    assert_eq!(place(10.1, &[&"a"], &whole), Some((2, Some("d"), cm(14.5))));
    // b goes beside c alone, wherever the pointer is.
    let beside =
        |before: Option<&str>, after: Option<&str>| before == Some("c") || after == Some("c");
    assert_eq!(place(0.5, &[&"b"], &beside), Some((1, Some("c"), cm(7.0))));
    assert_eq!(
        place(23.0, &[&"b"], &beside),
        Some((2, Some("d"), cm(14.5)))
    );
    assert_eq!(place(9.4, &[&"a"], &|_, _| false), None);
    // a and c dragged together stand among b and d.
    let any = |_: Option<&str>, _: Option<&str>| true;
    assert_eq!(
        place(9.4, &[&"a", &"c"], &any),
        Some((1, Some("d"), cm(12.0)))
    );
}

#[test]
fn a_reversed_row_counts_its_places_from_the_right() {
    let style = Style {
        flex_direction: FlexDirection::RowReverse,
        ..Style::default()
    };
    // a at 20 to 24 cm, b at 15 to 19 cm, c at 10 to 14 cm.
    let laid = layout(&row(style, 3, 4.0 * CM, 24.0 * CM), (None, None), no_leaves).unwrap();
    let cm = |v: f32| (v * CM) as i64;
    let place = laid.insertion(&"row", cm(18.5), cm(0.5), None).unwrap();
    // Left of a's centre (22 cm), right of b's (17 cm): before b, between their facing edges.
    assert_eq!((place.index, place.before), (1, Some("b")));
    assert_eq!(place.line.0.0, cm(19.5));
}

#[test]
fn a_wrapping_row_takes_the_line_nearest_the_pointer() {
    let style = Style {
        flex_wrap: FlexWrap::Wrap,
        gap: Size {
            width: length(CM),
            height: length(CM),
        },
        ..Style::default()
    };
    // Five 5 cm boxes in 17 cm wrap three to a line: a b c on the first, d e on the second.
    let mut root = row(style, 5, 5.0 * CM, 17.0 * CM);
    root.style.size.height = auto();
    root.style.gap.height = length(CM);
    let laid = layout(&root, (None, None), no_leaves).unwrap();
    let cm = |v: f32| (v * CM) as i64;
    assert_eq!(laid.frames["d"].y, cm(2.0));
    // Below the first line, left of d's centre: before d.
    let place = laid.insertion(&"row", cm(1.0), cm(2.5), None).unwrap();
    assert_eq!((place.index, place.before), (3, Some("d")));
    assert_eq!(place.line, ((0, cm(2.0)), (0, cm(3.0))));
    // Right of e on the second line: the end.
    let end = laid.insertion(&"row", cm(16.0), cm(2.5), None).unwrap();
    assert_eq!((end.index, end.before), (5, None));
}

#[test]
fn a_column_and_an_auto_placed_grid_have_places_and_a_placed_grid_has_cells() {
    let column = LayoutNode::container(
        "column",
        Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            ..sized(5.0 * CM, 10.0 * CM)
        },
        vec![
            boxed("a", sized(5.0 * CM, CM)),
            boxed("b", sized(5.0 * CM, CM)),
        ],
    );
    let laid = layout(&column, (None, None), no_leaves).unwrap();
    let place = laid
        .insertion(&"column", 0, (1.2 * CM) as i64, None)
        .unwrap();
    assert_eq!((place.index, place.before), (1, Some("b")));
    // The line runs across the column at a's bottom edge, which is b's top.
    assert_eq!(place.line, ((0, CM as i64), ((5.0 * CM) as i64, CM as i64)));

    let grid = |placed: bool| {
        let cell = |row: i16, column: i16| Style {
            grid_row: if placed {
                Line {
                    start: line(row),
                    end: auto(),
                }
            } else {
                Line::default()
            },
            grid_column: if placed {
                Line {
                    start: line(column),
                    end: auto(),
                }
            } else {
                Line::default()
            },
            ..Style::default()
        };
        LayoutNode::container(
            "grid",
            Style {
                display: Display::Grid,
                grid_template_columns: vec![fr(1.0), fr(1.0)],
                grid_template_rows: vec![length(CM), length(CM)],
                ..sized(10.0 * CM, 2.0 * CM)
            },
            vec![
                boxed("a", cell(1, 1)),
                boxed("b", cell(1, 2)),
                boxed("c", cell(2, 1)),
            ],
        )
    };
    let auto_grid = layout(&grid(false), (None, None), no_leaves).unwrap();
    assert_eq!(
        auto_grid.nodes["grid"].arrangement,
        Arrangement::Grid {
            fills: Axis::Row,
            placed: false
        }
    );
    // Reading order: the second row's c, then the end.
    let place = auto_grid
        .insertion(&"grid", (9.0 * CM) as i64, (1.5 * CM) as i64, None)
        .unwrap();
    assert_eq!((place.index, place.before), (3, None));
    let placed = layout(&grid(true), (None, None), no_leaves).unwrap();
    assert_eq!(placed.insertion(&"grid", 0, 0, None), None);
}

#[test]
fn the_grid_cell_under_a_point_takes_the_nearer_track_in_a_gap() {
    let root = LayoutNode::container(
        "grid",
        Style {
            display: Display::Grid,
            grid_template_columns: vec![length(4.0 * CM), length(4.0 * CM)],
            grid_template_rows: vec![length(CM), length(CM)],
            gap: Size {
                width: length(CM),
                height: zero(),
            },
            ..sized(9.0 * CM, 2.0 * CM)
        },
        vec![boxed("a", Style::default())],
    );
    let laid = layout(&root, (None, None), no_leaves).unwrap();
    let tracks = &laid.grids["grid"];
    let cm = |v: f32| (v * CM) as i64;
    assert_eq!(tracks.cell_at(cm(1.0), cm(1.5)), Some((0, 1)));
    // 4.4 cm is in the gap, nearer the first column's end at 4 cm than the second's start at 5.
    assert_eq!(tracks.cell_at(cm(4.4), cm(0.5)), Some((0, 0)));
    assert_eq!(tracks.cell_at(cm(4.6), cm(0.5)), Some((1, 0)));
    assert_eq!(tracks.cell_at(cm(9.5), cm(0.5)), None);
    // Two columns by one row from the top left: the gap is inside the area.
    assert_eq!(
        tracks.area(0, 0, 2, 1),
        Some(Frame {
            x: 0,
            y: 0,
            cx: cm(9.0),
            cy: cm(1.0)
        })
    );
    assert_eq!(tracks.area(1, 0, 2, 1), None);
}

#[test]
fn the_container_under_a_point_is_the_innermost_and_never_the_dragged_one() {
    let root = LayoutNode::container(
        "slide",
        sized(20.0 * CM, 10.0 * CM),
        vec![LayoutNode::container(
            "outer",
            Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                ..sized(10.0 * CM, 10.0 * CM)
            },
            vec![
                LayoutNode::container(
                    "inner",
                    Style {
                        display: Display::Flex,
                        ..sized(10.0 * CM, 4.0 * CM)
                    },
                    vec![LayoutNode::leaf("leaf", sized(CM, CM), words("x", 10.0))],
                ),
                boxed("below", sized(CM, CM)),
            ],
        )],
    );
    let laid = layout(&root, (None, None), no_leaves).unwrap();
    let cm = |v: f32| (v * CM) as i64;
    // A leaf is not a container: inside it the answer is the row holding it.
    assert_eq!(laid.container_at(cm(0.5), cm(0.5), None), &"inner");
    assert_eq!(laid.container_at(cm(5.0), cm(6.0), None), &"outer");
    assert_eq!(laid.container_at(cm(15.0), cm(6.0), None), &"slide");
    // Dragging the inner row, the outer column is under it.
    assert_eq!(
        laid.container_at(cm(0.5), cm(0.5), Some(&"inner")),
        &"outer"
    );
}

#[test]
fn an_inset_is_measured_from_the_anchor_or_the_nearest_positioned_ancestor() {
    let relative = Style {
        position: Position::Relative,
        ..sized(10.0 * CM, 10.0 * CM)
    };
    let root = LayoutNode::container(
        "slide",
        sized(30.0 * CM, 20.0 * CM),
        vec![
            LayoutNode::container(
                "static",
                sized(10.0 * CM, 10.0 * CM),
                vec![boxed("in-static", absolute(0.0, 0.0))],
            ),
            LayoutNode::container(
                "relative",
                relative,
                vec![
                    boxed("in-relative", absolute(0.0, 0.0)),
                    boxed("flowing", sized(CM, CM)),
                ],
            ),
            boxed("target", absolute(CM, CM)),
            boxed("anchored", absolute(0.0, 0.0)).anchored("target"),
        ],
    );
    let laid = layout(&root, (None, None), no_leaves).unwrap();
    assert_eq!(laid.inset_origin(&"in-static"), Some(&"slide"));
    assert_eq!(laid.inset_origin(&"in-relative"), Some(&"relative"));
    // In flow it has no inset; made absolute it would be measured from the relative box.
    assert_eq!(laid.inset_origin(&"flowing"), Some(&"relative"));
    assert!(!laid.nodes["in-relative"].in_flow && laid.nodes["flowing"].in_flow);
    assert_eq!(laid.inset_origin(&"anchored"), Some(&"target"));
    assert_eq!(laid.inset_origin(&"slide"), None);
}

/// The editor design's measured row (layout-ui.md, 「측정한 배치 동작」): five 5.25 cm boxes in
/// a 24 cm row with 1 cm gaps shrink to 4 cm, and each is listed as smaller than authored; a
/// box that does not shrink, and boxes sharing the row equally, are not.
#[test]
fn a_box_laid_out_smaller_than_its_authored_width_is_listed() {
    let laid = layout(
        &row(Style::default(), 5, 5.25 * CM, 24.0 * CM),
        (None, None),
        no_leaves,
    )
    .unwrap();
    let shrunk = laid.shrunk();
    assert_eq!(shrunk.len(), 5, "{shrunk:?}");
    assert_eq!(
        shrunk[0],
        Shrunk {
            key: "a",
            axis: Axis::Row,
            authored: (5.25 * CM) as i64,
            laid: (4.0 * CM) as i64,
        }
    );

    let mut fixed = row(Style::default(), 5, 5.25 * CM, 24.0 * CM);
    if let NodeKind::Container(children) = &mut fixed.kind {
        children[0].style.flex_shrink = 0.0;
    }
    let laid = layout(&fixed, (None, None), no_leaves).unwrap();
    assert!(laid.shrunk().iter().all(|s| s.key != "a"));
    assert_eq!(laid.shrunk().len(), 4);

    let mut equal = row(Style::default(), 5, 5.25 * CM, 24.0 * CM);
    if let NodeKind::Container(children) = &mut equal.kind {
        for c in children {
            c.style.size.width = auto();
            c.style.flex_grow = 1.0;
            c.style.flex_basis = length(0.0);
        }
    }
    let laid = layout(&equal, (None, None), no_leaves).unwrap();
    assert!(laid.shrunk().is_empty());
    assert_eq!(laid.frames["a"].cx, (4.0 * CM) as i64);
}

/// A box is as large as it is written when what makes it smaller than its width is written on
/// itself: the most it may be, or the basis its row starts from. With no room left it is
/// smaller than that.
#[test]
fn what_a_box_states_against_its_own_width_does_not_shrink_it() {
    let with = |change: fn(&mut Style), row_width: f32| {
        let mut row = row(Style::default(), 2, 5.0 * CM, row_width * CM);
        if let NodeKind::Container(children) = &mut row.kind {
            change(&mut children[0].style);
        }
        layout(&row, (None, None), no_leaves).unwrap()
    };
    let most: fn(&mut Style) = |s| s.max_size.width = length(3.0 * CM);
    let basis: fn(&mut Style) = |s| s.flex_basis = length(3.0 * CM);
    for change in [most, basis] {
        let laid = with(change, 24.0);
        assert_eq!(laid.frames["a"].cx, (3.0 * CM) as i64);
        assert_eq!(laid.nodes["a"].authored.0, Some((3.0 * CM) as i64));
        assert!(laid.shrunk().is_empty());
        // 3 and 5 cm with a gap of 1 cm in 6 cm.
        let laid = with(change, 6.0);
        let shrunk = laid.shrunk();
        assert_eq!(shrunk.len(), 2, "{shrunk:?}");
        assert_eq!(shrunk[0].authored, (3.0 * CM) as i64);
    }
    // The width inside its padding, which is written beside it.
    let padded: fn(&mut Style) = |s| {
        s.box_sizing = BoxSizing::ContentBox;
        s.padding.left = length(CM);
    };
    let laid = with(padded, 24.0);
    assert_eq!(laid.nodes["a"].authored.0, Some((6.0 * CM) as i64));
    assert!(laid.shrunk().is_empty());
}

/// Boxes that do not shrink reach past the row they stand in: how far, and what they cover
/// past the end they reach farther past, inside the row's padding and on both axes.
#[test]
fn what_reaches_past_the_room_of_its_layout_is_told() {
    let rigid = |style: Style, n: usize, room: f32| {
        let mut row = row(style, n, 5.0 * CM, room);
        if let NodeKind::Container(children) = &mut row.kind {
            children.iter_mut().for_each(|c| c.style.flex_shrink = 0.0);
        }
        row
    };
    let over = |row: &Node| {
        let laid = layout(row, (None, None), no_leaves).unwrap();
        let told = |o: Overflow| {
            let cm = |v: i64| v as f32 / CM;
            let area = [o.area.x, o.area.y, o.area.cx, o.area.cy].map(cm);
            (o.axis, cm(o.length), area)
        };
        laid.overflow(&"row")
            .into_iter()
            .map(told)
            .collect::<Vec<_>>()
    };
    // Three 5 cm boxes with 1 cm gaps are 17 cm long.
    assert!(over(&rigid(Style::default(), 3, 17.0 * CM)).is_empty());
    assert_eq!(
        over(&rigid(Style::default(), 3, 12.0 * CM)),
        [(Axis::Row, 5.0, [12.0, 0.0, 5.0, 2.0])]
    );
    let from_the_end = Style {
        justify_content: JustifyContent::FLEX_END,
        ..Style::default()
    };
    assert_eq!(
        over(&rigid(from_the_end, 3, 12.0 * CM)),
        [(Axis::Row, 5.0, [-5.0, 0.0, 5.0, 2.0])]
    );
    let from_the_middle = Style {
        justify_content: JustifyContent::CENTER,
        ..Style::default()
    };
    assert_eq!(
        over(&rigid(from_the_middle, 3, 12.0 * CM)),
        [(Axis::Row, 5.0, [12.0, 0.0, 2.5, 2.0])]
    );
    let padded = Style {
        padding: Rect {
            left: length(CM),
            right: length(CM),
            top: length(0.75 * CM),
            bottom: length(0.75 * CM),
        },
        ..Style::default()
    };
    // The room is 10 cm by 0.5 cm, and the boxes are 1 cm tall.
    assert_eq!(
        over(&rigid(padded, 3, 12.0 * CM)),
        [
            (Axis::Row, 7.0, [11.0, 0.75, 7.0, 0.5]),
            (Axis::Column, 0.5, [1.0, 1.25, 10.0, 0.5]),
        ]
    );
    // A box is told by a length a person reads, and one its flow does not place never is.
    let mut nearly = rigid(Style::default(), 3, 17.0 * CM - TOLD as f32 + 1.0);
    assert!(over(&nearly).is_empty());
    nearly.style.size.width = length(17.0 * CM - TOLD as f32);
    assert_eq!(over(&nearly).len(), 1);
    if let NodeKind::Container(children) = &mut nearly.kind {
        children[2].style.position = Position::Absolute;
    }
    assert!(over(&nearly).is_empty());
}

/// Of one layout, only what its own flow made shorter is listed: not what a layout inside it
/// holds, and not what is written longer the other way.
#[test]
fn a_layout_over_all_of_the_page_is_seen_as_its_items() {
    // A row in a column that is the page is as wide as the page, and as tall as its boxes.
    let page = |style: Style, n: usize| {
        LayoutNode::container(
            "page",
            Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                ..sized(20.0 * CM, 10.0 * CM)
            },
            vec![LayoutNode::container(
                "row",
                Style {
                    display: Display::Flex,
                    ..style
                },
                ["a", "b"][..n]
                    .iter()
                    .map(|k| boxed(k, sized(5.0 * CM, CM)))
                    .collect(),
            )],
        )
    };
    let seen = |style: Style, n: usize| {
        let laid = layout(&page(style, n), (None, None), no_leaves).unwrap();
        let seen = laid.seen(&"row").unwrap();
        [seen.x, seen.y, seen.cx, seen.cy].map(|v| v as f32 / CM)
    };
    let in_the_middle = Style {
        justify_content: JustifyContent::CENTER,
        ..Style::default()
    };
    assert_eq!(seen(in_the_middle, 2), [5.0, 0.0, 10.0, 1.0]);
    // One that states its size, or holds nothing, is seen as large as it is.
    assert_eq!(seen(sized(12.0 * CM, 3.0 * CM), 2), [0.0, 0.0, 12.0, 3.0]);
    assert_eq!(seen(Style::default(), 0), [0.0, 0.0, 20.0, 0.0]);
}

#[test]
fn a_layout_lists_the_items_its_own_flow_shrank() {
    // It gives room below the width of what it holds.
    let narrows = Style {
        min_size: Size {
            width: length(0.0),
            height: auto(),
        },
        ..Style::default()
    };
    let mut inner = row(narrows, 2, 5.0 * CM, 8.0 * CM);
    inner.key = "inner";
    if let NodeKind::Container(children) = &mut inner.kind {
        children[0].key = "x";
        children[1].key = "y";
    }
    let mut outer = row(Style::default(), 3, 5.0 * CM, 24.0 * CM);
    if let NodeKind::Container(children) = &mut outer.kind {
        children.push(inner);
    }
    let laid = layout(&outer, (None, None), no_leaves).unwrap();
    let keys = |container: &'static str| -> Vec<&str> {
        let shrunk = laid.shrunk_in(&container);
        shrunk.iter().map(|s| s.key).collect()
    };
    // 5, 5, 5 and 8 cm with 1 cm gaps are 26 cm in 24 cm.
    assert_eq!(keys("row"), ["a", "b", "c", "inner"]);
    assert_eq!(keys("inner"), ["x", "y"]);
    assert!(keys("a").is_empty());
    assert_eq!(laid.shrunk().len(), 6);
}

/// A row of text boxes with too little room: each stops at the width its words take with no
/// room to wrap, which is the min-content size recorded for it, and the row overflows.
#[test]
fn a_text_item_shrinks_no_further_than_its_min_content_width() {
    let mut ctx = ctx();
    let item =
        |k: &'static str| LayoutNode::leaf(k, Style::default(), words("Operating margin up", 18.0));
    let root = LayoutNode::container(
        "row",
        Style {
            display: Display::Flex,
            gap: Size {
                width: length(CM),
                height: zero(),
            },
            ..sized(6.0 * CM, 4.0 * CM)
        },
        vec![item("a"), item("b")],
    );
    let laid = layout(&root, (None, None), measure_text(&mut ctx)).unwrap();
    let (min_w, _) = laid.nodes["a"]
        .min_content
        .expect("an item in a row has one");
    // The words alone, measured with no room.
    let mut probe = super::ctx();
    let alone = probe.measure_text(
        &words("Operating margin up", 18.0),
        TextConstraint {
            width: None,
            height: None,
        },
    );
    assert_eq!(min_w, (alone.width * EMU_PER_PX).ceil() as i64);
    // Two of them and the gap do not fit in 6 cm, and neither is narrower than its words.
    assert!(2 * min_w + (CM as i64) > (6.0 * CM) as i64);
    assert!(
        (laid.frames["a"].cx - min_w).abs() <= 1,
        "{:?} {min_w}",
        laid.frames["a"]
    );
    // The row itself is no flex or grid item, so it records none.
    assert_eq!(laid.nodes["row"].min_content, None);
}
