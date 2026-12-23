//! The cells an item of a grid was placed in, and the numbers a style names them by.

use std::collections::BTreeMap;

use typecore_layout::{Axis, GridCells, GridTracks};

use super::*;

const TRACK: f32 = 100_000.0;

/// A grid of three stated columns and two stated rows holding `items`, laid out.
fn cells(items: Vec<Node>) -> BTreeMap<&'static str, GridCells> {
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
    let laid = layout(&root, (None, None), no_leaves).unwrap();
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
    };
    // Three stated columns after two the items made, and one after them.
    let numbers: Vec<i64> = (0..6).map(|n| tracks.line(Axis::Row, n)).collect();
    assert_eq!(numbers, [-6, -5, 1, 2, 3, 4]);
    // No stated row: every number counts from the first.
    assert_eq!(tracks.line(Axis::Column, 1), 2);
}
