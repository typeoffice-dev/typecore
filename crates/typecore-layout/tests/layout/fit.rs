//! What the flow of a container is told to make of a changed length, held against what it makes
//! of that length when the tree is laid out with it.

use typecore_layout::{Axis, Fit, Laid};

use super::*;

const CM: f32 = 360_000.0;

fn cm(v: f32) -> i64 {
    (v * CM) as i64
}

fn gap() -> Size<LengthPercentage> {
    Size {
        width: length(CM),
        height: length(CM),
    }
}

/// A box `width` wide that gives room when the others need it.
fn wide(width: f32) -> Style {
    Style {
        size: Size {
            width: length(width * CM),
            height: auto(),
        },
        ..Style::default()
    }
}

/// A box `width` wide whatever the others need.
fn fixed(width: f32) -> Style {
    Style {
        flex_shrink: 0.0,
        ..wide(width)
    }
}

/// An equal share of the room.
fn share() -> Style {
    Style {
        flex_grow: 1.0,
        flex_basis: length(0.0),
        ..Style::default()
    }
}

/// A row `room` wide and 4 cm high holding text boxes 1 cm apart, `a`, `b` and `c` of the styles
/// `items`, `b` as wide as `set` says.
fn row(room: f32, items: &[Style; 3], set: Option<f32>) -> Laid<&'static str> {
    let leaves = ["a", "b", "c"].into_iter().zip(items).map(|(key, style)| {
        let style = match set.filter(|_| key == "b") {
            Some(to) => Style {
                flex_grow: 0.0,
                flex_basis: auto(),
                ..fixed(to)
            },
            None => style.clone(),
        };
        LayoutNode::leaf(key, style, words("Operating margin up", 18.0))
    });
    let style = Style {
        display: Display::Flex,
        gap: gap(),
        ..sized(room * CM, 4.0 * CM)
    };
    let root = LayoutNode::container("row", style, leaves.collect());
    let mut ctx = ctx();
    layout(&root, (None, None), measure_text(&mut ctx)).unwrap()
}

/// What laying the row out again made of `keys`: how much longer they got, the room left after
/// the last item, and how far the items reach past the row.
fn made(before: &Laid<&'static str>, after: &Laid<&'static str>, keys: &[&'static str]) -> Fit {
    let long = |laid: &Laid<&'static str>| keys.iter().map(|k| laid.frames[k].cx).sum::<i64>();
    let end = after.frames["row"].x + after.frames["row"].cx;
    let last = after.frames["c"].x + after.frames["c"].cx;
    let past = after.overflow(&"row");
    Fit {
        others: long(after) - long(before),
        left: (end - last).max(0),
        past: past
            .iter()
            .find(|o| o.axis == Axis::Row)
            .map_or(0, |o| o.length),
    }
}

/// `told` and `made` are the same, save what rounding a few lengths leaves.
#[track_caller]
fn same(told: Fit, made: Fit, case: &str) {
    let near = |a: i64, b: i64| (a - b).abs() <= 3;
    assert!(
        near(told.others, made.others) && near(told.left, made.left) && near(told.past, made.past),
        "{case}: told {told:?}, made {made:?}"
    );
}

/// An item takes its new length from the items that shrink, down to their longest word, or
/// leaves its room to those that take shares or had given theirs; what is left over stands at
/// the end, and what lacks reaches past the row.
#[test]
fn what_the_other_items_do_is_told_as_the_flow_does_it() {
    let apart = Style {
        margin: Rect {
            left: length(CM),
            right: length(0.5 * CM),
            top: zero(),
            bottom: zero(),
        },
        ..wide(5.0)
    };
    let held = Style {
        min_size: Size {
            width: length(4.5 * CM),
            height: auto(),
        },
        ..wide(5.0)
    };
    for (case, room, items, to) in [
        ("a full row", 17.0, [wide(5.0), wide(5.0), wide(5.0)], 6.0),
        (
            "no more to give",
            17.0,
            [wide(5.0), wide(5.0), wide(5.0)],
            14.0,
        ),
        ("shares, less", 17.0, [share(), share(), share()], 3.0),
        ("shares, more", 17.0, [share(), share(), share()], 7.0),
        (
            "fixed, less",
            17.0,
            [fixed(5.0), fixed(5.0), fixed(5.0)],
            3.0,
        ),
        (
            "fixed, more",
            17.0,
            [fixed(5.0), fixed(5.0), fixed(5.0)],
            6.5,
        ),
        (
            "shrunk before",
            17.0,
            [wide(7.0), wide(7.0), wide(7.0)],
            3.0,
        ),
        (
            "room to spare",
            24.0,
            [wide(5.0), wide(5.0), wide(5.0)],
            6.0,
        ),
        ("one with margins", 18.5, [apart, wide(5.0), wide(5.0)], 6.0),
        (
            "one with a least width",
            17.0,
            [held, wide(5.0), wide(5.0)],
            9.0,
        ),
    ] {
        let before = row(room, &items, None);
        let told = before.item_fit(&"b", Axis::Row, cm(to)).unwrap();
        let after = row(room, &items, Some(to));
        same(told, made(&before, &after, &["a", "c"]), case);
    }
}

/// A row given another length: its items follow as their styles let them.
#[test]
fn what_the_items_do_with_another_length_of_their_layout_is_told_as_the_flow_does_it() {
    for (case, items, to) in [
        ("fixed, wider", [fixed(5.0), fixed(5.0), fixed(5.0)], 28.0),
        (
            "fixed, narrower",
            [fixed(5.0), fixed(5.0), fixed(5.0)],
            12.0,
        ),
        ("shrinking", [wide(5.0), wide(5.0), wide(5.0)], 15.0),
        ("shares", [share(), share(), share()], 28.0),
    ] {
        let before = row(17.0, &items, None);
        let told = before.container_fit(&"row", cm(to)).unwrap();
        let after = row(to, &items, None);
        same(told, made(&before, &after, &["a", "b", "c"]), case);
    }
}

/// More items among them take their lengths and a gap each from the items that shrink, or the
/// room left over, and reach past the row where neither is enough.
#[test]
fn what_the_items_do_with_more_among_them_is_told_as_the_flow_does_it() {
    let more = |room: f32, items: &[Style; 3], joined: &[f32]| {
        let keys = ["a", "b", "c", "d", "e"];
        let styles = items
            .iter()
            .cloned()
            .chain(joined.iter().map(|w| fixed(*w)));
        let leaves = keys
            .into_iter()
            .zip(styles)
            .map(|(key, style)| LayoutNode::leaf(key, style, words("Operating margin up", 18.0)));
        let style = Style {
            display: Display::Flex,
            gap: gap(),
            ..sized(room * CM, 4.0 * CM)
        };
        let root = LayoutNode::container("row", style, leaves.collect());
        let mut ctx = ctx();
        layout(&root, (None, None), measure_text(&mut ctx)).unwrap()
    };
    for (case, room, items, joined) in [
        ("shrunk", 20.0, [wide(5.0), wide(5.0), wide(5.0)], vec![5.0]),
        ("shared", 24.0, [share(), share(), share()], vec![4.0, 3.0]),
        (
            "room left",
            26.0,
            [fixed(5.0), fixed(5.0), fixed(5.0)],
            vec![4.0],
        ),
        (
            "no room",
            17.0,
            [fixed(5.0), fixed(5.0), fixed(5.0)],
            vec![4.0],
        ),
    ] {
        let before = row(room, &items, None);
        let sizes: Vec<(i64, i64)> = joined.iter().map(|w| (cm(*w), cm(2.0))).collect();
        let told = before.joined_fit(&"row", &sizes).unwrap();
        let after = more(room, &items, &joined);
        let last = ["a", "b", "c", "d", "e"][2 + joined.len()];
        let end = |key: &str| after.frames[key].x + after.frames[key].cx;
        let long = |laid: &Laid<&'static str>| -> i64 {
            ["a", "b", "c"].iter().map(|k| laid.frames[k].cx).sum()
        };
        let past = after.overflow(&"row");
        let made = Fit {
            others: long(&after) - long(&before),
            left: (end("row") - end(last)).max(0),
            past: past
                .iter()
                .find(|o| o.axis == Axis::Row)
                .map_or(0, |o| o.length),
        };
        same(told, made, case);
    }
}

/// Across the flow nothing makes room: an item reaches past the row or it does not.
#[test]
fn an_item_longer_across_the_flow_reaches_past_the_row() {
    let laid = row(17.0, &[wide(5.0), wide(5.0), wide(5.0)], None);
    for (to, past) in [(3.0, 0.0), (5.5, 1.5)] {
        assert_eq!(
            laid.item_fit(&"b", Axis::Column, cm(to)),
            Some(Fit {
                past: cm(past),
                ..Fit::default()
            })
        );
    }
}

/// No flow shares the room out in a grid, among wrapping items, in a container as long as what
/// it holds and for an element placed by its inset.
#[test]
fn only_a_flow_with_room_of_its_own_is_asked() {
    let holding = |style: Style, item: Style| {
        let root = LayoutNode::container("box", style, vec![boxed("a", item)]);
        layout(&root, (None, None), no_leaves).unwrap()
    };
    let flex = Style {
        display: Display::Flex,
        ..sized(17.0 * CM, 4.0 * CM)
    };
    let laid = holding(flex.clone(), sized(5.0 * CM, CM));
    assert!(laid.item_fit(&"a", Axis::Row, cm(6.0)).is_some());
    assert_eq!(laid.item_fit(&"box", Axis::Row, cm(6.0)), None);
    for (style, item) in [
        (
            Style {
                display: Display::Grid,
                ..flex.clone()
            },
            sized(5.0 * CM, CM),
        ),
        (
            Style {
                flex_wrap: FlexWrap::Wrap,
                ..flex.clone()
            },
            sized(5.0 * CM, CM),
        ),
        (
            Style {
                display: Display::Flex,
                ..Style::default()
            },
            sized(5.0 * CM, CM),
        ),
        (
            flex,
            Style {
                position: Position::Absolute,
                ..sized(5.0 * CM, CM)
            },
        ),
    ] {
        let laid = holding(style, item);
        assert_eq!(laid.item_fit(&"a", Axis::Row, cm(6.0)), None);
        // One placed by its inset leaves the flow its room.
        let flows = laid.nodes[&"a"].in_flow;
        let joined = laid.joined_fit(&"box", &[(cm(5.0), cm(1.0))]);
        assert_eq!(joined.is_none(), flows);
    }
}

/// The least a container inside a flow is laid out at is what its own items need together, along
/// their flow one after the other and across it the longest of them.
#[test]
fn the_least_of_an_inner_layout_is_what_its_items_need() {
    let inner = |direction: FlexDirection| {
        let style = Style {
            display: Display::Flex,
            flex_direction: direction,
            gap: gap(),
            padding: Rect {
                left: length(0.5 * CM),
                right: length(0.5 * CM),
                top: zero(),
                bottom: zero(),
            },
            ..Style::default()
        };
        let items = vec![boxed("x", fixed(3.0)), boxed("y", fixed(2.0))];
        let inner = LayoutNode::container("inner", style, items);
        let root = LayoutNode::container("row", sized(17.0 * CM, 4.0 * CM), vec![inner]);
        layout(&root, (None, None), no_leaves).unwrap()
    };
    assert_eq!(
        inner(FlexDirection::Row).least(&"inner", Axis::Row),
        cm(7.0)
    );
    assert_eq!(
        inner(FlexDirection::Column).least(&"inner", Axis::Row),
        cm(4.0)
    );
}
