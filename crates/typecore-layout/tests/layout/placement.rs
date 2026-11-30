//! Keys and refused measurements, determinism, fixed and absolute placement, floats and right-to-left rows.

use super::*;

#[test]
fn a_duplicate_key_and_a_refused_measurement_stop_the_layout() {
    let twice = LayoutNode::container(
        "row",
        Style::default(),
        vec![boxed("a", Style::default()), boxed("a", Style::default())],
    );
    assert_eq!(
        layout(&twice, (None, None), no_leaves).unwrap_err(),
        LayoutError::DuplicateKey("a")
    );

    let leaf = LayoutNode::container(
        "row",
        Style::default(),
        vec![LayoutNode::leaf("text", Style::default(), words("x", 10.0))],
    );
    let refused = layout(&leaf, (None, None), |_: &TextRequest, _| {
        Err("no fonts".to_owned())
    });
    assert_eq!(
        refused.unwrap_err(),
        LayoutError::Measure {
            key: "text",
            error: "no fonts".to_owned()
        }
    );
}

/// The same tree lays out to the same frames.
#[test]
fn the_same_tree_lays_out_the_same() {
    let mut ctx = ctx();
    let tree = || {
        LayoutNode::container(
            "row",
            Style {
                gap: Size {
                    width: length(12_345.0),
                    height: zero(),
                },
                ..sized(3_000_001.0, 1_000_000.0)
            },
            vec![
                LayoutNode::leaf(
                    "t1",
                    Style {
                        flex_grow: 1.0,
                        ..Style::default()
                    },
                    words("First words here", 14.0),
                ),
                LayoutNode::leaf(
                    "t2",
                    Style {
                        flex_grow: 2.0,
                        ..Style::default()
                    },
                    words("Second, longer words", 14.0),
                ),
            ],
        )
    };
    let first = layout(&tree(), (None, None), measure_text(&mut ctx)).unwrap();
    let second = layout(&tree(), (None, None), measure_text(&mut ctx)).unwrap();
    assert_eq!(first, second);
}

/// A leaf is never smaller than it measured: a fractional measurement is raised to the
/// next whole EMU, where rounding to the nearest would take 0.4 EMU off.
#[test]
fn a_leaf_is_never_smaller_than_it_measured() {
    let root = LayoutNode::container(
        "column",
        Style {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::START,
            ..Style::default()
        },
        vec![LayoutNode::leaf(
            "picture",
            Style::default(),
            words("x", 10.0),
        )],
    );
    let frames = layout(&root, (None, None), |_: &TextRequest, _| {
        Ok::<_, String>(LeafSize {
            width: 200.4,
            height: 100.4,
        })
    })
    .unwrap()
    .frames;
    assert_eq!((frames["picture"].cx, frames["picture"].cy), (201, 101));
}

/// A fixed node is placed from the root, whatever its parent.
#[test]
fn a_fixed_node_is_placed_from_the_root() {
    let fixed = Style {
        position: Position::Fixed,
        ..absolute(10_000.0, 20_000.0)
    };
    let root = LayoutNode::container(
        "slide",
        Style {
            padding: Rect {
                left: length(300_000.0),
                right: zero(),
                top: length(200_000.0),
                bottom: zero(),
            },
            ..sized(2_000_000.0, 1_000_000.0)
        },
        vec![LayoutNode::container(
            "box",
            Style {
                position: Position::Relative,
                ..sized(500_000.0, 500_000.0)
            },
            vec![boxed("pinned", fixed)],
        )],
    );
    let f = layout(&root, (None, None), no_leaves).unwrap().frames;
    assert_eq!((f["box"].x, f["box"].y), (300_000, 200_000));
    assert_eq!((f["pinned"].x, f["pinned"].y), (10_000, 20_000));
}

/// An absolute node is placed from its nearest positioned ancestor, past a static parent.
#[test]
fn an_absolute_node_is_placed_from_its_nearest_positioned_ancestor() {
    let root = LayoutNode::container(
        "slide",
        sized(2_000_000.0, 1_000_000.0),
        vec![LayoutNode::container(
            "frame",
            Style {
                position: Position::Relative,
                margin: Rect {
                    left: length(400_000.0),
                    right: zero(),
                    top: zero(),
                    bottom: zero(),
                },
                padding: Rect {
                    left: length(50_000.0),
                    right: zero(),
                    top: zero(),
                    bottom: zero(),
                },
                ..sized(800_000.0, 800_000.0)
            },
            vec![LayoutNode::container(
                "static",
                Style {
                    padding: Rect {
                        left: length(100_000.0),
                        right: zero(),
                        top: zero(),
                        bottom: zero(),
                    },
                    ..sized(500_000.0, 500_000.0)
                },
                vec![boxed("note", absolute(10_000.0, 0.0))],
            )],
        )],
    );
    let f = layout(&root, (None, None), no_leaves).unwrap().frames;
    assert_eq!(f["static"].x, 450_000);
    assert_eq!(f["note"].x, 410_000);
}

/// A grid's tracks come back from the root's origin.
#[test]
fn a_grids_tracks_come_back_in_emu_from_the_root() {
    let root = LayoutNode::container(
        "slide",
        Style {
            padding: Rect {
                left: length(100_000.0),
                right: zero(),
                top: length(50_000.0),
                bottom: zero(),
            },
            ..Style::default()
        },
        vec![LayoutNode::container(
            "grid",
            Style {
                display: Display::Grid,
                grid_template_columns: vec![fr(1.0), fr(2.0)],
                grid_template_rows: vec![length(100_000.0)],
                gap: Size {
                    width: length(30_000.0),
                    height: zero(),
                },
                ..sized(930_000.0, 100_000.0)
            },
            vec![
                boxed("left", Style::default()),
                boxed("right", Style::default()),
            ],
        )],
    );
    let laid = layout(&root, (None, None), no_leaves).unwrap();
    let grid = &laid.grids["grid"];
    assert_eq!(grid.columns, vec![(100_000, 400_000), (430_000, 1_030_000)]);
    assert_eq!(grid.rows, vec![(50_000, 150_000)]);
    assert!(!laid.grids.contains_key("slide"));
}

/// A left float sits at the start of its block and the next box flows beside it; a box
/// that clears it goes below.
#[test]
fn a_float_is_flowed_around_and_clear_goes_below_it() {
    let root = LayoutNode::container(
        "block",
        Style {
            display: Display::Block,
            ..sized(1_000_000.0, 1_000_000.0)
        },
        vec![
            boxed(
                "float",
                Style {
                    float: Float::Left,
                    ..sized(300_000.0, 200_000.0)
                },
            ),
            boxed(
                "cleared",
                Style {
                    clear: Clear::Left,
                    ..sized(100_000.0, 100_000.0)
                },
            ),
        ],
    );
    let f = layout(&root, (None, None), no_leaves).unwrap().frames;
    assert_eq!((f["float"].x, f["float"].y), (0, 0));
    assert_eq!(f["cleared"].y, 200_000);
}

/// A balanced wrap spreads its items over the lines evenly where a plain wrap fills the
/// first line first.
#[test]
fn a_balanced_wrap_evens_out_its_lines() {
    let row = |wrap: FlexWrap| {
        let items = ["a", "b", "c", "d", "e"]
            .into_iter()
            .map(|k| boxed(k, sized(200_000.0, 100_000.0)))
            .collect();
        LayoutNode::container(
            "row",
            Style {
                flex_wrap: wrap,
                ..sized(800_000.0, 400_000.0)
            },
            items,
        )
    };
    let plain = layout(&row(FlexWrap::Wrap), (None, None), no_leaves)
        .unwrap()
        .frames;
    let balanced = layout(&row(FlexWrap::Balance), (None, None), no_leaves)
        .unwrap()
        .frames;
    let first_line = |f: &std::collections::BTreeMap<&str, Frame>| {
        f.values()
            .filter(|fr| fr.cy == 100_000 && fr.y == f["a"].y)
            .count()
    };
    assert_eq!(first_line(&plain), 4);
    assert_eq!(first_line(&balanced), 3);
}

/// A right-to-left row starts at the right edge.
#[test]
fn a_right_to_left_row_starts_at_the_right() {
    let root = LayoutNode::container(
        "row",
        Style {
            direction: Direction::Rtl,
            ..sized(1_000_000.0, 100_000.0)
        },
        vec![
            boxed("first", sized(200_000.0, 100_000.0)),
            boxed("second", sized(300_000.0, 100_000.0)),
        ],
    );
    let f = layout(&root, (None, None), no_leaves).unwrap().frames;
    assert_eq!(f["first"].x, 800_000);
    assert_eq!(f["second"].x, 500_000);
}
