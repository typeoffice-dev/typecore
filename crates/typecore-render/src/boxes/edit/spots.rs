//! What of a table a point of the page stands on beside the words of its cells: the strips
//! around the table, which take its rows and its columns, the start of a cell, which takes all of
//! its words, and the lines between the rows and the columns, which are dragged.

use typecore_draw::Point;

use super::cells::extent;
use super::{CellFrame, ElementGeometry};

/// What a press beside the words of a table's cells takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableSpot {
    /// The table itself, from just outside an edge.
    Frame,
    /// The row of the place `at` (row, grid column), from beside the table: from
    /// its right side with `past`, else from its left one.
    Rows { at: (usize, usize), past: bool },
    /// The column of the place `at`, from under the table with `past`, else from
    /// above it.
    Columns { at: (usize, usize), past: bool },
    /// All words of the cell at the place `at`, from its start.
    Words { at: (usize, usize) },
    /// A line between its rows or its columns, or one of its edges.
    Line(TableLine),
}

/// A line of a table's grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableLine {
    /// The one in front of the grid column `line`, or behind the last with their number, beside
    /// the cell that stands in the row `row`.
    Column { row: usize, line: usize },
    /// The one over the row `line`, or under the last with their number.
    Row { line: usize },
}

/// How far the spots of a table reach, page px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpotReach {
    /// Out from the edges of the table: the table itself, before the rows and the columns; 0 for a
    /// table that is not selected, whose rows and columns begin at its edges.
    pub frame: f64,
    /// Out from the edges of the table: its rows and its columns.
    pub outside: f64,
    /// From a line between two columns to its left, and from one between two rows down: that
    /// line. The table's left edge is taken as far in from where the words of the first cells
    /// are, and its bottom one as far up.
    pub line: f64,
}

impl ElementGeometry {
    /// The spot of the table the page point `p` stands on, by `reach`; none over the words of a
    /// cell, away from the table, and for an element with no cells.
    #[must_use]
    pub fn spot_at(&self, p: Point, reach: SpotReach) -> Option<TableSpot> {
        let local = self.to_box(p)?;
        let (width, height) = extent(&self.cells)?;
        let near = self.cell_near(p)?;
        let at = self.place_near(p)?;
        let along = (0.0..=width).contains(&local.x);
        let down = (0.0..=height).contains(&local.y);
        // Before the first edge, or past the last one.
        let beside = |v: f64, end: f64| match v {
            v if v < 0.0 => (v >= -reach.outside).then_some(false),
            v => (v > end && v <= end + reach.outside).then_some(true),
        };
        // Outside the edge by more than what takes the table itself.
        let off = |v: f64, end: f64| (-v).max(v - end) > reach.frame;
        match (along, down) {
            (false, true) => beside(local.x, width).map(|past| match off(local.x, width) {
                true => TableSpot::Rows { at, past },
                false => TableSpot::Frame,
            }),
            (true, false) => beside(local.y, height).map(|past| match off(local.y, height) {
                true => TableSpot::Columns { at, past },
                false => TableSpot::Frame,
            }),
            (true, true) => self.spot_inside(local, near, reach),
            (false, false) => None,
        }
    }

    /// The spot at `local`, a point of the table's own box in its cell `cell`.
    fn spot_inside(&self, local: Point, cell: &CellFrame, reach: SpotReach) -> Option<TableSpot> {
        let row = cell.row;
        let left = local.x - cell.rect.x;
        let (first, last) = match self.mirrored() {
            false => (cell.column, cell.column + cell.columns),
            true => (cell.column + cell.columns, cell.column),
        };
        let line = |line| Some(TableSpot::Line(line));
        if cell.rect.right() - local.x <= reach.line {
            return line(TableLine::Column { row, line: last });
        }
        if left <= cell.margin {
            let at = (row, cell.column);
            return Some(TableSpot::Words { at });
        }
        if cell.rect.x <= 0.0 && left <= cell.margin + reach.line {
            return line(TableLine::Column { row, line: first });
        }
        if local.y - cell.rect.y <= reach.line {
            return line(TableLine::Row { line: row });
        }
        let (_, height) = extent(&self.cells)?;
        let below = row + cell.rows;
        (height - local.y <= reach.line).then_some(TableSpot::Line(TableLine::Row { line: below }))
    }

    /// The line `line` of the table drawn through the page point `p`, from one edge of the table
    /// to the other: where a drag to `p` puts it. None for an element with no cells.
    #[must_use]
    pub fn line_through(&self, line: TableLine, p: Point) -> Option<[Point; 2]> {
        let local = self.to_box(p)?;
        let (width, height) = extent(&self.cells)?;
        let ends = match line {
            TableLine::Column { .. } => [(local.x, 0.0), (local.x, height)],
            TableLine::Row { .. } => [(0.0, local.y), (width, local.y)],
        };
        let page = self.box_to_page();
        Some(ends.map(|(x, y)| page.apply(Point::new(x, y))))
    }

    /// How far from the edge the first row or the first column of the table is at the page point
    /// `p` stands along the lines `line` is one of, px. None for an element with no cells.
    #[must_use]
    pub fn line_place(&self, line: TableLine, p: Point) -> Option<f64> {
        let local = self.to_box(p)?;
        let (width, _) = extent(&self.cells)?;
        Some(match line {
            TableLine::Column { .. } if self.mirrored() => width - local.x,
            TableLine::Column { .. } => local.x,
            TableLine::Row { .. } => local.y,
        })
    }
}

#[cfg(test)]
pub(super) mod tests {
    use typecore_draw::{Affine, Rect};
    use typecore_font::text_model::VerticalAnchor;
    use typecore_model::element::{ElementKind, FrameContent, Locks};

    use super::super::{CellFrame, Record, record};
    use super::*;
    use crate::transform::Frame;

    /// A table of two rows and two columns at (100, 50): 60 and 40 px wide, 20 and 30 px high,
    /// the first cell of the second row over both columns.
    pub(in crate::boxes::edit) fn table() -> ElementGeometry {
        let cell = |row, column, columns, rect| CellFrame {
            row,
            column,
            rows: 1,
            columns,
            rect,
            need: 0.0,
            margin: 5.0,
            anchor: VerticalAnchor::T,
            lined: [true; 4],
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
            holds: Some(FrameContent::Table),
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
    fn a_strip_along_the_edges_of_a_selected_table_takes_the_table() {
        let table = table();
        let spot = |x, y| {
            let reach = SpotReach {
                frame: 3.0,
                outside: 8.0,
                line: 3.0,
            };
            table.spot_at(Point::new(x, y), reach)
        };
        for (x, y) in [(98.0, 60.0), (202.0, 60.0), (170.0, 48.0), (170.0, 102.0)] {
            assert_eq!(spot(x, y), Some(TableSpot::Frame), "{x}, {y}");
        }
        let (rows, columns) = ((0, 0), (0, 1));
        let past = false;
        assert_eq!(spot(96.0, 60.0), Some(TableSpot::Rows { at: rows, past }));
        assert_eq!(
            spot(170.0, 46.0),
            Some(TableSpot::Columns { at: columns, past })
        );
    }

    #[test]
    fn the_strips_around_a_table_and_the_starts_of_its_cells_are_its_spots() {
        let table = table();
        let spot = |x, y| {
            let reach = SpotReach {
                frame: 0.0,
                outside: 8.0,
                line: 3.0,
            };
            table.spot_at(Point::new(x, y), reach)
        };
        let rows = |at, past| Some(TableSpot::Rows { at, past });
        let columns = |at, past| Some(TableSpot::Columns { at, past });
        assert_eq!(spot(95.0, 60.0), rows((0, 0), false));
        assert_eq!(spot(205.0, 60.0), rows((0, 1), true));
        assert_eq!(spot(170.0, 44.0), columns((0, 1), false));
        // Beside a cell over both columns, the column the point is nearest to.
        assert_eq!(spot(95.0, 80.0), rows((1, 0), false));
        assert_eq!(spot(205.0, 80.0), rows((1, 1), true));
        assert_eq!(spot(130.0, 106.0), columns((1, 0), true));
        assert_eq!(spot(170.0, 106.0), columns((1, 1), true));
        // Farther off, at a corner outside both edges, and over the words: none.
        assert_eq!(spot(91.0, 60.0), None);
        assert_eq!(spot(209.0, 60.0), None);
        assert_eq!(spot(95.0, 45.0), None);
        assert_eq!(spot(130.0, 60.0), None);
        // The starts of the cells, the second one's from the line between the columns.
        assert_eq!(spot(104.0, 60.0), Some(TableSpot::Words { at: (0, 0) }));
        assert_eq!(spot(163.0, 60.0), Some(TableSpot::Words { at: (0, 1) }));
        assert_eq!(spot(163.0, 80.0), None, "the middle of the cell over both");
        // The lines: the one between the columns from its left and beside the first row only, the
        // table's edges, and the one between the rows from below.
        let column = |row, line| Some(TableSpot::Line(TableLine::Column { row, line }));
        let row = |line| Some(TableSpot::Line(TableLine::Row { line }));
        assert_eq!(spot(158.0, 60.0), column(0, 1));
        assert_eq!(spot(158.0, 80.0), None);
        assert_eq!(spot(198.0, 80.0), column(1, 2));
        assert_eq!(spot(107.0, 80.0), column(1, 0));
        assert_eq!(spot(130.0, 72.0), row(1));
        assert_eq!(spot(130.0, 52.0), row(0));
        assert_eq!(spot(130.0, 98.0), row(2));
        assert_eq!(spot(130.0, 68.0), None, "over the line between the rows");
    }

    #[test]
    fn a_line_goes_through_the_whole_table_where_the_pointer_is() {
        let table = table();
        let (column, row) = (
            TableLine::Column { row: 0, line: 1 },
            TableLine::Row { line: 1 },
        );
        let at = Point::new(170.0, 62.0);
        let through = |line| table.line_through(line, at);
        let ends = |a: (f64, f64), b: (f64, f64)| Some([a, b].map(|(x, y)| Point::new(x, y)));
        assert_eq!(through(column), ends((170.0, 50.0), (170.0, 100.0)));
        assert_eq!(through(row), ends((100.0, 62.0), (200.0, 62.0)));
        assert_eq!(table.line_place(column, at), Some(70.0));
        assert_eq!(table.line_place(row, at), Some(12.0));
    }

    #[test]
    fn a_table_read_from_right_to_left_has_its_first_column_at_its_right_edge() {
        let mut table = table();
        for cell in &mut table.cells {
            cell.rect.x = 100.0 - cell.rect.right();
        }
        assert!(table.mirrored());
        assert_eq!(table.column_lines(), [Some(100.0), Some(40.0), Some(0.0)]);
        let reach = SpotReach {
            frame: 0.0,
            outside: 8.0,
            line: 3.0,
        };
        let line = |x, line| {
            let spot = Some(TableSpot::Line(TableLine::Column { row: 0, line }));
            assert_eq!(table.spot_at(Point::new(x, 60.0), reach), spot);
        };
        line(198.0, 0);
        line(138.0, 1);
        line(107.0, 2);
        let place = |x, line| {
            let line = TableLine::Column { row: 0, line };
            table.line_place(line, Point::new(x, 60.0))
        };
        assert_eq!(place(130.0, 1), Some(70.0));
    }
}
