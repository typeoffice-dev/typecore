//! What of a table a point of the page stands on beside the words of its cells: the strips
//! around the table, which take its rows and its columns, and the start of a cell, which takes
//! all of its words.

use typecore_draw::Point;

use super::ElementGeometry;
use super::cells::extent;

/// What a press beside the words of a table's cells takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableSpot {
    /// The rows of the cell at the place `at` (row, grid column), from beside the table: from
    /// its right side with `past`, else from its left one.
    Rows { at: (usize, usize), past: bool },
    /// The columns of the cell at the place `at`, from under the table with `past`, else from
    /// above it.
    Columns { at: (usize, usize), past: bool },
    /// All words of the cell at the place `at`, from its start.
    Words { at: (usize, usize) },
}

/// How far the spots of a table reach, page px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpotReach {
    /// Out from the edges of the table: its rows and its columns.
    pub outside: f64,
    /// In from the left edge of a cell: all of its words.
    pub start: f64,
}

impl ElementGeometry {
    /// The spot of the table the page point `p` stands on, by `reach`; none over the words of a
    /// cell, away from the table, and for an element with no cells.
    #[must_use]
    pub fn spot_at(&self, p: Point, reach: SpotReach) -> Option<TableSpot> {
        let local = self.to_box(p)?;
        let (width, height) = extent(&self.cells)?;
        let near = self.cell_near(p)?;
        let at = (near.row, near.column);
        let along = (0.0..=width).contains(&local.x);
        let down = (0.0..=height).contains(&local.y);
        // Before the first edge, or past the last one.
        let beside = |v: f64, end: f64| match v {
            v if v < 0.0 => (v >= -reach.outside).then_some(false),
            v => (v > end && v <= end + reach.outside).then_some(true),
        };
        match (along, down) {
            (false, true) => beside(local.x, width).map(|past| TableSpot::Rows { at, past }),
            (true, false) => beside(local.y, height).map(|past| TableSpot::Columns { at, past }),
            (true, true) if local.x - near.rect.x <= reach.start => Some(TableSpot::Words { at }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use typecore_draw::{Affine, Rect};
    use typecore_model::element::{ElementKind, Locks};

    use super::super::{CellFrame, Record, record};
    use super::*;
    use crate::transform::Frame;

    /// A table of two rows and two columns at (100, 50): 60 and 40 px wide, 20 and 30 px high,
    /// the first cell of the second row over both columns.
    fn table() -> ElementGeometry {
        let cell = |row, column, columns, rect| CellFrame {
            row,
            column,
            rows: 1,
            columns,
            rect,
        };
        let cells = vec![
            cell(0, 0, 1, Rect::new(0.0, 0.0, 60.0, 20.0)),
            cell(0, 1, 1, Rect::new(60.0, 0.0, 40.0, 20.0)),
            cell(1, 0, 2, Rect::new(0.0, 20.0, 100.0, 30.0)),
        ];
        let drawn = Record {
            key: "s/1",
            part_key: "s",
            own_part: true,
            kind: ElementKind::Frame,
            id: None,
            glue: [None, None],
            frame: Frame {
                x: 100.0,
                y: 50.0,
                w: 100.0,
                h: 50.0,
                ..Frame::default()
            },
            frame_inherited: false,
            to_page: Affine::IDENTITY,
            geometry: None,
            fills: true,
            line_width: 0.0,
            text: false,
            locks: Locks::default(),
        };
        record(drawn, false, cells).expect("an element of the slide")
    }

    #[test]
    fn the_strips_around_a_table_and_the_starts_of_its_cells_are_its_spots() {
        let table = table();
        let spot = |x, y| {
            let reach = SpotReach {
                outside: 8.0,
                start: 5.0,
            };
            table.spot_at(Point::new(x, y), reach)
        };
        let rows = |at, past| Some(TableSpot::Rows { at, past });
        let columns = |at, past| Some(TableSpot::Columns { at, past });
        assert_eq!(spot(95.0, 60.0), rows((0, 0), false));
        assert_eq!(spot(205.0, 60.0), rows((0, 1), true));
        assert_eq!(spot(205.0, 80.0), rows((1, 0), true));
        assert_eq!(spot(170.0, 44.0), columns((0, 1), false));
        assert_eq!(spot(170.0, 106.0), columns((1, 0), true));
        // Farther off, at a corner outside both edges, and over the words: none.
        assert_eq!(spot(91.0, 60.0), None);
        assert_eq!(spot(209.0, 60.0), None);
        assert_eq!(spot(95.0, 45.0), None);
        assert_eq!(spot(130.0, 60.0), None);
        // The starts of the cells, the second one's from the line between the columns.
        assert_eq!(spot(104.0, 60.0), Some(TableSpot::Words { at: (0, 0) }));
        assert_eq!(spot(163.0, 60.0), Some(TableSpot::Words { at: (0, 1) }));
        assert_eq!(spot(163.0, 80.0), None, "the middle of the cell over both");
    }
}
