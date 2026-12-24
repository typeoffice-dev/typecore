//! The cells of a table as it is drawn, and the places of its grid chosen together.

use std::ops::Range;

use typecore_draw::{Point, Rect};

use super::ElementGeometry;

/// One cell of a table as it is drawn: the cell that starts a merge covers the rows and
/// columns it spans, and a cell a merge hides has no frame of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellFrame {
    /// The row and the grid column it starts in, as `SlideText::body` names a cell's words.
    pub row: usize,
    pub column: usize,
    /// How many rows and grid columns it covers.
    pub rows: usize,
    pub columns: usize,
    /// Its box in the table frame's own box, px.
    pub rect: Rect,
}

impl CellFrame {
    /// The places it covers.
    #[must_use]
    pub fn range(&self) -> CellRange {
        CellRange {
            rows: self.row..self.row + self.rows,
            columns: self.column..self.column + self.columns,
        }
    }
}

/// Places of a table's grid that stand together: these rows of these grid columns, each
/// counted from 0.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CellRange {
    pub rows: Range<usize>,
    pub columns: Range<usize>,
}

impl CellRange {
    /// The one place at the row and the grid column `at`.
    #[must_use]
    pub fn of((row, column): (usize, usize)) -> Self {
        CellRange {
            rows: row..row + 1,
            columns: column..column + 1,
        }
    }

    /// Whether the place at the row and the grid column `at` is one of them.
    #[must_use]
    pub fn holds(&self, (row, column): (usize, usize)) -> bool {
        self.rows.contains(&row) && self.columns.contains(&column)
    }

    /// The places, row after row.
    pub fn places(&self) -> impl Iterator<Item = (usize, usize)> + use<> {
        let columns = self.columns.clone();
        self.rows
            .clone()
            .flat_map(move |r| columns.clone().map(move |c| (r, c)))
    }

    /// The least places that hold these and `other`.
    #[must_use]
    pub fn with(&self, other: &CellRange) -> CellRange {
        let around = |a: &Range<usize>, b: &Range<usize>| a.start.min(b.start)..a.end.max(b.end);
        CellRange {
            rows: around(&self.rows, &other.rows),
            columns: around(&self.columns, &other.columns),
        }
    }

    /// Whether a place is one of these and of `other`.
    #[must_use]
    pub fn meets(&self, other: &CellRange) -> bool {
        let common = |a: &Range<usize>, b: &Range<usize>| a.start.max(b.start) < a.end.min(b.end);
        common(&self.rows, &other.rows) && common(&self.columns, &other.columns)
    }

    /// These places and those around them that the cells `cells` cover, until they cut none of
    /// them: what is chosen between two cells of a table with merged ones.
    #[must_use]
    pub fn grown(&self, cells: &[CellFrame]) -> CellRange {
        let mut range = self.clone();
        loop {
            let around = cells
                .iter()
                .map(CellFrame::range)
                .filter(|cell| cell.meets(&range))
                .fold(range.clone(), |all, cell| all.with(&cell));
            if around == range {
                return range;
            }
            range = around;
        }
    }
}

impl ElementGeometry {
    /// The cell the page point `p` is in; `None` outside every cell or for an element with
    /// none.
    #[must_use]
    pub fn cell_at(&self, p: Point) -> Option<&CellFrame> {
        let local = self.to_box(p)?;
        self.cells.iter().find(|c| {
            local.x >= c.rect.x
                && local.x <= c.rect.right()
                && local.y >= c.rect.y
                && local.y <= c.rect.bottom()
        })
    }

    /// The cell the page point `p` is in, else the one nearest to it; `None` for an element with
    /// no cells.
    #[must_use]
    pub fn cell_near(&self, p: Point) -> Option<&CellFrame> {
        let local = self.to_box(p)?;
        let away = |r: Rect| {
            let x = (r.x - local.x).max(local.x - r.right()).max(0.0);
            let y = (r.y - local.y).max(local.y - r.bottom()).max(0.0);
            x * x + y * y
        };
        self.cells
            .iter()
            .min_by(|a, b| away(a.rect).total_cmp(&away(b.rect)))
    }

    /// The cell that covers the place `at` of the grid, its row and its grid column.
    #[must_use]
    pub fn cell_over(&self, at: (usize, usize)) -> Option<&CellFrame> {
        self.cells.iter().find(|cell| cell.range().holds(at))
    }

    /// The places from the cell over `from` to the one over `to`, and those around them they need
    /// to cut no cell; `None` where no cell is over either.
    #[must_use]
    pub fn cells_between(&self, from: (usize, usize), to: (usize, usize)) -> Option<CellRange> {
        let (from, to) = (self.cell_over(from)?, self.cell_over(to)?);
        Some(from.range().with(&to.range()).grown(&self.cells))
    }

    /// The corners of `cell` on the page, from its top left clockwise as the table stands.
    #[must_use]
    pub fn cell_corners(&self, cell: &CellFrame) -> [Point; 4] {
        let at = self.box_to_page();
        let r = cell.rect;
        [
            (r.x, r.y),
            (r.right(), r.y),
            (r.right(), r.bottom()),
            (r.x, r.bottom()),
        ]
        .map(|(x, y)| at.apply(Point::new(x, y)))
    }

    /// How far down its box each line between the table's rows stands, px, from its top edge to
    /// its bottom one; none for a line no cell starts or ends at.
    #[must_use]
    pub fn row_lines(&self) -> Vec<Option<f64>> {
        lines(&self.cells, |c| {
            [(c.row, c.rect.y), (c.row + c.rows, c.rect.bottom())]
        })
    }

    /// How far along its box each line between the table's columns stands, px, from its left edge
    /// to its right one; none for a line no cell starts or ends at.
    #[must_use]
    pub fn column_lines(&self) -> Vec<Option<f64>> {
        lines(&self.cells, |c| {
            [(c.column, c.rect.x), (c.column + c.columns, c.rect.right())]
        })
    }

    /// The cells drawn at the places `range`, row by row; those a merge starts elsewhere are
    /// left out.
    pub fn cells_in<'c>(&'c self, range: &CellRange) -> impl Iterator<Item = &'c CellFrame> {
        self.cells
            .iter()
            .filter(|cell| range.holds((cell.row, cell.column)))
    }
}

/// How wide and how high the table of `cells` is drawn; none for no cells.
pub(super) fn extent(cells: &[CellFrame]) -> Option<(f64, f64)> {
    let ends = cells.iter().map(|c| (c.rect.right(), c.rect.bottom()));
    ends.reduce(|(w, h), (right, bottom)| (w.max(right), h.max(bottom)))
}

/// Where the lines `ends` tells of each of `cells` stand, each by its number.
fn lines(cells: &[CellFrame], ends: impl Fn(&CellFrame) -> [(usize, f64); 2]) -> Vec<Option<f64>> {
    let mut out = Vec::new();
    for (line, at) in cells.iter().flat_map(ends) {
        if out.len() <= line {
            out.resize(line + 1, None);
        }
        out[line] = Some(at);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four rows and four columns: a cell over two columns at the top left, one over two rows
    /// under it, one of two by two in the middle.
    fn merged() -> Vec<CellFrame> {
        let cell = |row, column, rows, columns| CellFrame {
            row,
            column,
            rows,
            columns,
            rect: Rect::new(0.0, 0.0, 1.0, 1.0),
        };
        vec![
            cell(0, 0, 1, 2),
            cell(0, 2, 1, 1),
            cell(0, 3, 1, 1),
            cell(1, 0, 2, 1),
            cell(1, 1, 1, 1),
            cell(1, 2, 2, 2),
            cell(2, 1, 1, 1),
            cell(3, 0, 1, 1),
            cell(3, 1, 1, 1),
            cell(3, 2, 1, 1),
            cell(3, 3, 1, 1),
        ]
    }

    fn range(rows: Range<usize>, columns: Range<usize>) -> CellRange {
        CellRange { rows, columns }
    }

    #[test]
    fn places_chosen_grow_until_they_cut_no_cell() {
        let cells = merged();
        assert_eq!(range(3..4, 0..1).grown(&cells), range(3..4, 0..1));
        // The cell over the two middle rows brings the third row.
        assert_eq!(range(1..2, 0..2).grown(&cells), range(1..3, 0..2));
        // The top's cell over two columns, then the one of two rows under it.
        assert_eq!(range(0..2, 1..2).grown(&cells), range(0..3, 0..2));
        assert_eq!(range(2..3, 3..4).grown(&cells), range(1..3, 2..4));
    }

    #[test]
    fn the_lines_of_the_grid_stand_where_cells_start_and_end() {
        let cell = |row, column, rows, columns, rect| CellFrame {
            row,
            column,
            rows,
            columns,
            rect,
        };
        // Three rows: the two cells of the first span the second, so no line stands under it.
        let cells = [
            cell(0, 0, 2, 1, Rect::new(0.0, 0.0, 40.0, 30.0)),
            cell(0, 1, 2, 1, Rect::new(40.0, 0.0, 60.0, 30.0)),
            cell(2, 0, 1, 2, Rect::new(0.0, 30.0, 100.0, 10.0)),
        ];
        let rows = lines(&cells, |c| {
            [(c.row, c.rect.y), (c.row + c.rows, c.rect.bottom())]
        });
        assert_eq!(rows, [Some(0.0), None, Some(30.0), Some(40.0)]);
        let columns = lines(&cells, |c| {
            [(c.column, c.rect.x), (c.column + c.columns, c.rect.right())]
        });
        assert_eq!(columns, [Some(0.0), Some(40.0), Some(100.0)]);
    }

    #[test]
    fn places_meet_where_they_share_one() {
        let middle = range(1..3, 1..3);
        assert!(middle.meets(&range(2..4, 0..2)));
        assert!(!middle.meets(&range(3..4, 1..3)), "the row under them");
        assert!(!middle.meets(&range(1..3, 3..4)), "the column beside them");
        assert_eq!(middle.with(&CellRange::of((0, 3))), range(0..3, 1..4));
        assert_eq!(
            range(0..2, 1..3).places().collect::<Vec<_>>(),
            [(0, 1), (0, 2), (1, 1), (1, 2)]
        );
    }
}
