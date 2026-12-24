//! The tracks of a grid as its container writes them, the border between two of them moved, and
//! a track more or a track less.

use typecore_layout::{Axis, CellBlock, Laid, TrackSize};

use super::*;

type Tracks = Vec<GridTemplateComponent<String>>;

const LONG: f32 = 12_000_000.0;

/// A grid of `columns` 12,000,000 EMU wide holding `items`, laid out.
fn grid(columns: Tracks, items: Vec<Node>) -> Laid<&'static str> {
    let style = Style {
        display: Display::Grid,
        grid_template_columns: columns,
        ..sized(LONG, 3_000_000.0)
    };
    let root = LayoutNode::container("grid", style, items);
    layout(&root, (None, None), no_leaves).unwrap()
}

/// One small item: a grid that holds none has no tracks laid out.
fn one() -> Vec<Node> {
    vec![boxed("a", sized(1.0, 1.0))]
}

fn share(parts: i64) -> TrackSize {
    TrackSize::Share {
        parts,
        narrows: false,
    }
}

/// `list` as a style states it.
fn written(list: &[TrackSize]) -> Tracks {
    list.iter()
        .map(|size| match size {
            TrackSize::Share { parts, .. } => fr(*parts as f32 / 10_000.0),
            TrackSize::Length(emu) => length(*emu as f32),
            TrackSize::Percent(share) => percent(*share as f32 / 1_000_000.0),
            other => panic!("{other:?} has no size of its own"),
        })
        .collect()
}

fn lengths(laid: &Laid<&'static str>) -> Vec<i64> {
    let columns = &laid.grids["grid"].columns;
    columns.iter().map(|(a, b)| b - a).collect()
}

fn cell(column: usize, row: usize) -> CellBlock {
    CellBlock::one(column, row)
}

fn placed(key: &'static str, column: i16, columns: u16, row: i16) -> Node {
    let style = Style {
        grid_column: Line {
            start: line(column),
            end: span(columns),
        },
        grid_row: Line {
            start: line(row),
            end: GridPlacement::Auto,
        },
        ..Style::default()
    };
    boxed(key, style)
}

#[test]
fn a_track_answers_how_long_it_is_written_to_be() {
    let laid = grid(
        vec![
            length(1_000_000.0),
            fr(1.5),
            minmax(length(0.0), fr(1.0)),
            percent(0.25),
            auto(),
        ],
        vec![boxed("a", Style::default())],
    );
    let tracks = &laid.grids["grid"];
    let narrows = TrackSize::Share {
        parts: 10_000,
        narrows: true,
    };
    assert_eq!(
        tracks.sizes_along(Axis::Row),
        [
            TrackSize::Length(1_000_000),
            share(15_000),
            narrows,
            TrackSize::Percent(250_000),
            TrackSize::Content,
        ]
    );
    assert!(tracks.listed(Axis::Row));
    // The row its item made.
    assert_eq!(tracks.sizes_along(Axis::Column), [TrackSize::Content]);
    assert!(tracks.listed(Axis::Column));
    assert!(tracks.is_stated(Axis::Row, 4) && !tracks.is_stated(Axis::Column, 0));
}

#[test]
fn a_list_with_bounds_or_as_many_as_fit_is_the_sources_to_change() {
    let bounded = minmax(length(1_000_000.0), fr(1.0));
    let fitting = repeat("auto-fill", vec![length(4_000_000.0)]);
    for columns in [vec![bounded, fr(1.0)], vec![fitting]] {
        let laid = grid(columns, one());
        let tracks = &laid.grids["grid"];
        assert!(!tracks.listed(Axis::Row));
        assert_eq!(tracks.resized(Axis::Row, 0, 2_000_000), None);
        assert_eq!(tracks.evened(Axis::Row), None);
        assert_eq!(laid.track_added(&"grid", Axis::Row, 1, 0), None);
        assert_eq!(laid.track_removed(&"grid", Axis::Row, 0), None);
    }
}

/// Whatever the two are written as, the border comes to stand where it was put, and every other
/// track keeps its length.
#[test]
fn moving_a_border_changes_the_two_tracks_beside_it_alone() {
    let cases: [(Tracks, usize, i64, Vec<TrackSize>); 5] = [
        (
            vec![fr(1.0), fr(1.0), fr(1.0)],
            0,
            5_600_000,
            vec![share(14_000), share(6_000), share(10_000)],
        ),
        (
            vec![length(2_000_000.0), length(3_000_000.0), fr(1.0)],
            0,
            1_000_000,
            vec![
                TrackSize::Length(1_000_000),
                TrackSize::Length(4_000_000),
                share(10_000),
            ],
        ),
        // The one share there is takes what is left.
        (
            vec![length(2_000_000.0), fr(1.0)],
            0,
            3_000_000,
            vec![TrackSize::Length(3_000_000), share(10_000)],
        ),
        // One of two shares loses the part the length took.
        (
            vec![length(2_000_000.0), fr(1.0), fr(1.0)],
            0,
            3_000_000,
            vec![TrackSize::Length(3_000_000), share(8_000), share(10_000)],
        ),
        (
            vec![percent(0.25), length(3_000_000.0), fr(1.0)],
            0,
            1_500_000,
            vec![
                TrackSize::Percent(125_000),
                TrackSize::Length(4_500_000),
                share(10_000),
            ],
        ),
    ];
    for (columns, border, first, expected) in cases {
        let before = grid(columns, one());
        let list = before.grids["grid"]
            .resized(Axis::Row, border, first)
            .unwrap();
        assert_eq!(list, expected);
        let after = lengths(&grid(written(&list), one()));
        let mut stands = lengths(&before);
        stands[border + 1] += stands[border] - first;
        stands[border] = first;
        assert_eq!(after, stands);
    }
}

#[test]
fn a_track_as_long_as_what_it_holds_gets_a_length() {
    let laid = grid(
        vec![auto(), fr(1.0)],
        vec![boxed("a", sized(800_000.0, 1.0))],
    );
    let list = laid.grids["grid"].resized(Axis::Row, 0, 2_000_000);
    assert_eq!(
        list,
        Some(vec![TrackSize::Length(2_000_000), share(10_000)])
    );
}

#[test]
fn a_border_stops_before_either_track_is_gone() {
    let laid = grid(vec![length(2_000_000.0), length(3_000_000.0)], one());
    let tracks = &laid.grids["grid"];
    assert_eq!(tracks.reach(Axis::Row, 0), Some((36_000, 4_964_000)));
    assert_eq!(tracks.reach(Axis::Row, 1), None);
    assert_eq!(
        tracks.resized(Axis::Row, 0, -1),
        Some(vec![
            TrackSize::Length(36_000),
            TrackSize::Length(4_964_000)
        ])
    );
}

/// Rows the items made are stated once one of them gets a length.
#[test]
fn a_row_the_items_made_is_stated_with_the_ones_before_it() {
    let tall = |key| boxed(key, sized(1.0, 500_000.0));
    let laid = grid(vec![fr(1.0)], vec![tall("a"), tall("b"), tall("c")]);
    let tracks = &laid.grids["grid"];
    // Three rows share the height of the grid.
    assert_eq!(
        tracks.resized(Axis::Column, 0, 600_000),
        Some(vec![
            TrackSize::Length(600_000),
            TrackSize::Length(1_400_000)
        ])
    );
    assert_eq!(tracks.evened(Axis::Column), Some(vec![TrackSize::ONE; 3]));
}

/// `wide` covers the two columns the new one comes between.
#[test]
fn a_new_track_moves_the_items_past_it_and_widens_the_one_across_it() {
    let laid = grid(
        vec![length(1_000_000.0), fr(2.0), fr(1.0)],
        vec![
            placed("a", 1, 1, 1),
            placed("b", 2, 1, 1),
            placed("wide", 1, 2, 2),
        ],
    );
    let added = laid.track_added(&"grid", Axis::Row, 1, 1).unwrap();
    assert_eq!(
        added.list,
        Some(vec![
            TrackSize::Length(1_000_000),
            share(20_000),
            share(20_000),
            share(10_000),
        ])
    );
    let wide = CellBlock {
        columns: 3,
        ..cell(0, 1)
    };
    assert_eq!(
        added.stands,
        [("a", cell(0, 0)), ("b", cell(2, 0)), ("wide", wide)]
    );
    assert!(added.left.is_empty());
    assert_eq!(added.tracks.line(Axis::Row, 2), 3);

    // One past the last moves nothing.
    let last = laid.track_added(&"grid", Axis::Row, 3, 2).unwrap();
    assert_eq!(last.list.unwrap().len(), 4);
    assert_eq!(last.stands[1], ("b", cell(1, 0)));
}

#[test]
fn an_item_of_the_track_taken_away_goes_to_the_next_open_cell() {
    let laid = grid(
        vec![fr(1.0), fr(1.0), fr(1.0)],
        vec![
            placed("a", 1, 1, 1),
            placed("b", 2, 1, 1),
            placed("c", 3, 1, 1),
            placed("wide", 2, 2, 2),
        ],
    );
    let mut removed = laid.track_removed(&"grid", Axis::Row, 1).unwrap();
    assert_eq!(removed.list, Some(vec![share(10_000); 2]));
    assert_eq!(removed.left, ["b"]);
    assert_eq!(
        removed.stands,
        [("a", cell(0, 0)), ("c", cell(1, 0)), ("wide", cell(1, 1))]
    );
    removed.rehome();
    assert!(removed.left.is_empty());
    assert_eq!(removed.stands.last(), Some(&("b", cell(0, 1))));

    // With no cell open it stands in a row of its own.
    let full = grid(
        vec![fr(1.0), fr(1.0)],
        vec![placed("a", 1, 1, 1), placed("b", 2, 1, 1)],
    );
    let mut removed = full.track_removed(&"grid", Axis::Row, 0).unwrap();
    removed.rehome();
    assert_eq!(removed.stands, [("b", cell(0, 0)), ("a", cell(0, 1))]);
}

/// A row no list states goes with its items alone, and the last track there is stays.
#[test]
fn a_track_the_items_made_leaves_the_list_as_it_is() {
    let laid = grid(
        vec![fr(1.0)],
        vec![placed("a", 1, 1, 1), placed("b", 1, 1, 2)],
    );
    let removed = laid.track_removed(&"grid", Axis::Column, 0).unwrap();
    assert_eq!(removed.list, None);
    assert_eq!(removed.stands, [("b", cell(0, 0))]);
    assert_eq!(laid.track_removed(&"grid", Axis::Row, 0), None);
}
