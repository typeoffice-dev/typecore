//! The cells an item of a grid was placed in, the numbers a style names them by, and where items
//! put at another cell come to stand.

use std::collections::BTreeMap;

use typecore_layout::{Axis, CellBlock, GridCells, GridTracks, Laid};

use super::*;

const TRACK: f32 = 100_000.0;

/// A grid of three stated columns and two stated rows holding `items`, laid out.
fn grid(items: Vec<Node>) -> Laid<&'static str> {
    let root = LayoutNode::container(
        "grid",
        Style {
            display: Display::Grid,
            grid_template_columns: vec![length(TRACK), length(TRACK), length(TRACK)],
            grid_template_rows: vec![length(TRACK), length(TRACK)],
            grid_auto_rows: vec![length(TRACK)],
            grid_auto_columns: vec![length(TRACK)],
            ..Style::default()
        },
        items,
    );
    layout(&root, (None, None), no_leaves).unwrap()
}

/// The cells of the items of [`grid`].
fn cells(items: Vec<Node>) -> BTreeMap<&'static str, GridCells> {
    let laid = grid(items);
    assert_eq!(laid.nodes["grid"].cells, None);
    laid.nodes
        .iter()
        .filter_map(|(key, node)| Some((*key, node.cells?)))
        .collect()
}

fn at(column: Line<GridPlacement>, row: Line<GridPlacement>) -> Style {
    Style {
        grid_column: column,
        grid_row: row,
        ..Style::default()
    }
}

fn auto_line() -> Line<GridPlacement> {
    Line {
        start: GridPlacement::Auto,
        end: GridPlacement::Auto,
    }
}

fn from(start: i16) -> Line<GridPlacement> {
    Line {
        start: line(start),
        end: GridPlacement::Auto,
    }
}

/// Items the grid places in order skip the cells an item names, and an item out of the flow or
/// not displayed takes none.
#[test]
fn each_item_answers_the_cells_it_was_placed_in() {
    let hidden = Style {
        display: Display::None,
        ..Style::default()
    };
    let cells = cells(vec![
        boxed("free", absolute(0.0, 0.0)),
        boxed("first", Style::default()),
        boxed("hidden", hidden),
        boxed(
            "wide",
            at(
                Line {
                    start: line(2),
                    end: span(2),
                },
                from(1),
            ),
        ),
        boxed("next", Style::default()),
    ]);
    let cell = |column, row, columns, lines| GridCells {
        column,
        row,
        columns,
        rows: 1,
        lines,
    };
    assert_eq!(cells["first"], cell(0, 0, 1, (1, 1)));
    assert_eq!(cells["wide"], cell(1, 0, 2, (2, 1)));
    assert_eq!(cells["next"], cell(0, 1, 1, (1, 2)));
    assert_eq!(cells.len(), 3);
}

/// A row past the stated ones goes on counting from 1; one before them is named from the far
/// end, where no counted number reaches it.
#[test]
fn a_track_the_items_made_is_named_as_the_style_would_name_it() {
    let cells = cells(vec![
        boxed("below", at(from(1), from(4))),
        // Two stated rows have three lines, so the fifth from the end starts two rows before
        // the first.
        boxed("above", at(from(3), from(-5))),
        boxed("placed", at(from(1), auto_line())),
    ]);
    assert_eq!(cells["below"].lines, (1, 4));
    assert_eq!(cells["above"].lines, (3, -5));
    assert_eq!((cells["above"].column, cells["above"].row), (2, 0));
    assert_eq!(cells["below"].row, 5);
}

/// The number read back places the item in the same cell.
#[test]
fn an_item_written_with_its_own_lines_stays_in_its_cell() {
    let items = |lines: &BTreeMap<&'static str, GridCells>| {
        ["a", "b", "c", "d"]
            .into_iter()
            .map(|key| {
                let style = lines.get(key).map_or_else(Style::default, |cells| {
                    let n = |n: i64| from(i16::try_from(n).unwrap());
                    at(n(cells.lines.0), n(cells.lines.1))
                });
                boxed(key, style)
            })
            .collect::<Vec<_>>()
    };
    let placed = cells(items(&BTreeMap::new()));
    assert_eq!(placed["d"].lines, (1, 2));
    assert_eq!(cells(items(&placed)), placed);
}

#[test]
fn a_tracks_number_counts_from_the_first_the_container_states() {
    let tracks = GridTracks {
        columns: vec![(0, 1); 6],
        rows: vec![(0, 1); 2],
        stated: (2..5, 0..0),
        ..GridTracks::default()
    };
    // Three stated columns after two the items made, and one after them.
    let numbers: Vec<i64> = (0..6).map(|n| tracks.line(Axis::Row, n)).collect();
    assert_eq!(numbers, [-6, -5, 1, 2, 3, 4]);
    // No stated row: every number counts from the first.
    assert_eq!(tracks.line(Axis::Column, 1), 2);
}

fn block(column: usize, row: usize, columns: usize) -> CellBlock {
    CellBlock {
        columns,
        ..CellBlock::one(column, row)
    }
}

/// A grid of three columns and two rows: `a` in the first cell, `wide` in the two beside it, `c`
/// under `a`, and the two cells beside that open; `out` stands in no cell.
fn stated() -> Laid<&'static str> {
    let two = Line {
        start: line(2),
        end: span(2),
    };
    grid(vec![
        boxed("a", at(from(1), from(1))),
        boxed("wide", at(two, from(1))),
        boxed("c", at(from(1), from(2))),
        boxed("out", absolute(0.0, 0.0)),
        boxed("more", absolute(0.0, 0.0)),
        boxed("last", absolute(0.0, 0.0)),
    ])
}

/// An item put at an open cell keeps the cells it spans, with the cell it is held at under the
/// pointer while there is room, and beside it where others stand; put on another item it trades
/// cells with it.
#[test]
fn an_item_put_at_a_cell_keeps_its_span_or_trades_cells() {
    let laid = stated();
    let put = |key: &'static str, at, grip| laid.to_cell(&"grid", &[&key], 0, at, grip).unwrap();
    for (key, at, grip, to) in [
        ("a", (1, 1), (0, 0), block(1, 1, 1)),
        ("a", (0, 0), (0, 0), block(0, 0, 1)),
        ("wide", (2, 1), (1, 0), block(1, 1, 2)),
        // Past the last column, and over `c`: moved in beside them.
        ("wide", (2, 1), (0, 0), block(1, 1, 2)),
        ("wide", (1, 1), (1, 0), block(1, 1, 2)),
        // Held at its second column over that same column, it stays.
        ("wide", (2, 0), (1, 0), block(1, 0, 2)),
    ] {
        let put = put(key, at, grip);
        assert_eq!(
            (put.cells, put.trades, put.taken),
            (vec![to], None, false),
            "{key} at {at:?}"
        );
    }
    let traded = put("a", (2, 0), (0, 0));
    assert_eq!(traded.cells, [block(1, 0, 2)]);
    assert_eq!(traded.trades, Some(("wide", block(0, 0, 1))));
    assert_eq!(laid.to_cell(&"grid", &[&"a"], 0, (3, 0), (0, 0)), None);
    assert_eq!(laid.to_cell(&"grid", &[&"a"], 0, (0, 2), (0, 0)), None);
    assert_eq!(laid.to_cell(&"a", &[&"c"], 0, (0, 0), (0, 0)), None);
    assert_eq!(laid.to_cell(&"grid", &[], 0, (1, 1), (0, 0)), None);
}

/// What comes from elsewhere takes the open cells from the one it is put at, and nothing is put
/// where another item stands; items of the grid keep their places to each other.
#[test]
fn several_items_and_those_from_elsewhere_take_open_cells_alone() {
    let laid = stated();
    let put = |keys: &[&'static str], at| {
        let keys: Vec<&&'static str> = keys.iter().collect();
        let put = laid.to_cell(&"grid", &keys, 0, at, (0, 0)).unwrap();
        assert_eq!(put.trades, None);
        (put.cells, put.taken)
    };
    assert_eq!(put(&["out"], (1, 1)), (vec![block(1, 1, 1)], false));
    assert!(put(&["out"], (0, 0)).1, "`a` stands there");
    let both = vec![block(1, 1, 1), block(2, 1, 1)];
    assert_eq!(put(&["out", "more"], (1, 1)), (both, false));
    assert!(put(&["out", "more", "last"], (1, 1)).1, "two are open");
    assert!(put(&["a", "wide"], (0, 1)).1, "`c` stands there");
    let new = |count| laid.to_cell(&"grid", &[], count, (1, 1), (0, 0));
    assert_eq!(new(2).unwrap().cells, [block(1, 1, 1), block(2, 1, 1)]);
    assert!(new(3).unwrap().taken);
    // The two take both rows and can go no further down.
    let same = vec![block(1, 0, 2), block(0, 1, 1)];
    assert_eq!(put(&["wide", "c"], (1, 1)), (same, false));
}

/// An arrow key takes an item one cell on, over an item it trades with, and not past the edge.
#[test]
fn an_item_steps_to_the_cell_beside() {
    let laid = stated();
    let step = |key: &'static str, by| {
        let to = laid.cell_beside(&"grid", &key, by)?;
        Some((to.cells[0], to.trades.map(|(with, _)| with)))
    };
    assert_eq!(step("c", (1, 0)), Some((block(1, 1, 1), None)));
    assert_eq!(step("a", (1, 0)), Some((block(1, 0, 2), Some("wide"))));
    assert_eq!(step("a", (0, 1)), Some((block(0, 1, 1), Some("c"))));
    assert_eq!(step("wide", (0, 1)), Some((block(1, 1, 2), None)));
    for (key, by) in [
        ("a", (-1, 0)),
        ("a", (0, -1)),
        ("wide", (1, 0)),
        ("c", (0, 1)),
    ] {
        assert_eq!(step(key, by), None, "{key} {by:?}");
    }
    assert_eq!(step("out", (1, 0)), None);
}

/// An item covers more or fewer cells from its first one on, within the grid; the items in the
/// cells it comes to are named.
#[test]
fn an_item_covers_cells_from_its_first_one_on() {
    let laid = stated();
    let over = |key: &'static str, columns, rows| {
        let to = laid.spanned(&"grid", &key, columns, rows).unwrap();
        (to.cells, to.meets)
    };
    let of = |column, row, columns, rows| CellBlock {
        column,
        row,
        columns,
        rows,
    };
    assert_eq!(over("wide", 2, 2), (of(1, 0, 2, 2), vec![]));
    assert_eq!(over("wide", 1, 1), (of(1, 0, 1, 1), vec![]));
    assert_eq!(over("a", 1, 2), (of(0, 0, 1, 2), vec!["c"]));
    assert_eq!(over("a", 2, 2), (of(0, 0, 2, 2), vec!["wide", "c"]));
    // No less than one cell, and no more than the grid has from its first one.
    assert_eq!(over("c", 9, 9), (of(0, 1, 3, 1), vec![]));
    assert_eq!(over("c", 0, 0), (of(0, 1, 1, 1), vec![]));
    assert_eq!(laid.spanned(&"grid", &"out", 1, 1), None);
    assert_eq!(laid.spanned(&"a", &"c", 1, 1), None);
    let to = |key: &'static str, at| laid.spanned_to(&"grid", &key, at).unwrap().cells;
    let track = TRACK as i64;
    assert_eq!(to("c", (track * 3 / 2, track * 3 / 2)), of(0, 1, 2, 1));
    // Past the edges of the grid as at them, and before its first cell as in it.
    assert_eq!(to("c", (track * 9, track * 9)), of(0, 1, 3, 1));
    assert_eq!(to("c", (-track, -track)), of(0, 1, 1, 1));
}
