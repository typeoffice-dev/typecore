//! The cells of a table as it is drawn, and the places of its grid chosen together.

use std::collections::HashMap;
use std::ops::Range;

use typecore_draw::{Point, Rect};
use typecore_font::text_model::VerticalAnchor;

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
    /// How high its words and their margins ask its rows to be, px: 0 for words turned down
    /// the rows, which take the height they are given.
    pub need: f64,
    /// The margin before its words, in from its left edge, px: where a press takes all of them.
    pub margin: f64,
    /// Where its words stand between its top and its bottom.
    pub anchor: VerticalAnchor,
    /// Whether a line is drawn on the side it starts at, the side it ends at, its top and its
    /// bottom.
    pub lined: [bool; 4],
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

    /// The place of the grid the page point `p` is over, else the one nearest to it: of a cell over
    /// several rows or columns the one of them that stands there.
    #[must_use]
    pub fn place_near(&self, p: Point) -> Option<(usize, usize)> {
        let local = self.to_box(p)?;
        let cell = self.cell_near(p)?;
        // The last of the lines in the cell that stands before the point.
        let reached =
            |first: usize, count: usize, lines: Vec<Option<f64>>, past: &dyn Fn(f64) -> bool| {
                let inner = (first + 1..first + count).rev();
                let mut inner =
                    inner.filter(|line| lines.get(*line).copied().flatten().is_some_and(past));
                inner.next().unwrap_or(first)
            };
        let row = reached(cell.row, cell.rows, self.row_lines(), &|y| local.y >= y);
        let mirrored = self.mirrored();
        let past = |x: f64| if mirrored { local.x <= x } else { local.x >= x };
        let column = reached(cell.column, cell.columns, self.column_lines(), &past);
        Some((row, column))
    }

    /// The cell that covers the place `at` of the grid, its row and its grid column.
    #[must_use]
    pub fn cell_over(&self, at: (usize, usize)) -> Option<&CellFrame> {
        self.cells.iter().find(|cell| cell.range().holds(at))
    }

    /// The places between `from` and `to`; `None` where no cell is over either. The cells chosen
    /// from the one to the other are those that cover one of these places, whatever they cover
    /// besides (PowerPoint 16.114, measured): [`Self::cells_in`].
    #[must_use]
    pub fn cells_between(&self, from: (usize, usize), to: (usize, usize)) -> Option<CellRange> {
        self.cell_over(from).and(self.cell_over(to))?;
        Some(CellRange::of(from).with(&CellRange::of(to)))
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

    /// How far along its box each line between the table's columns stands, px, from the edge its
    /// first column is at to the other one; none for a line no cell starts or ends at.
    #[must_use]
    pub fn column_lines(&self) -> Vec<Option<f64>> {
        let mirrored = self.mirrored();
        lines(&self.cells, |c| {
            let (start, end) = match mirrored {
                false => (c.rect.x, c.rect.right()),
                true => (c.rect.right(), c.rect.x),
            };
            [(c.column, start), (c.column + c.columns, end)]
        })
    }

    /// Whether the table's first column stands at its right edge, as in a table read from right
    /// to left.
    #[must_use]
    pub fn mirrored(&self) -> bool {
        let first = self.cells.iter().find(|c| c.column == 0);
        first.is_some_and(|f| {
            let beyond = |c: &CellFrame| c.column > 0 && c.rect.x < f.rect.x;
            self.cells.iter().any(beyond)
        })
    }

    /// The stretches of the cells' sides on which no line is drawn, neither by the cell on the one
    /// side nor by the one on the other, from page point to page point.
    #[must_use]
    pub fn unlined(&self) -> Vec<[Point; 2]> {
        if self.cells.iter().all(|c| c.lined == [true; 4]) {
            return Vec::new();
        }
        let (at, mirrored) = (self.box_to_page(), self.mirrored());
        let stretch =
            |a: (f64, f64), b: (f64, f64)| [a, b].map(|(x, y)| at.apply(Point::new(x, y)));
        let over: HashMap<(usize, usize), &CellFrame> = self
            .cells
            .iter()
            .flat_map(|c| c.range().places().map(move |place| (place, c)))
            .collect();
        // The cells at these places, each once, as they follow one another.
        let beside = |places: Vec<(usize, usize)>| {
            let mut cells: Vec<&CellFrame> = Vec::new();
            for cell in places.iter().filter_map(|place| over.get(place)) {
                if cells.last().is_none_or(|last| last.range() != cell.range()) {
                    cells.push(cell);
                }
            }
            cells
        };
        let mut out = Vec::new();
        for c in &self.cells {
            let CellRange { rows, columns } = c.range();
            let [starts, ends, top, bottom] = c.lined;
            let r = c.rect;
            let (start, end) = match mirrored {
                false => (r.x, r.right()),
                true => (r.right(), r.x),
            };
            // A side between two cells is the business of the one before it; one no cell is
            // beyond is the cell's own.
            if !starts && columns.start == 0 {
                out.push(stretch((start, r.y), (start, r.bottom())));
            }
            if !top && rows.start == 0 {
                out.push(stretch((r.x, r.y), (r.right(), r.y)));
            }
            if !ends {
                let next = beside(rows.clone().map(|row| (row, columns.end)).collect());
                if next.is_empty() {
                    out.push(stretch((end, r.y), (end, r.bottom())));
                }
                for n in next.iter().filter(|n| !n.lined[0]) {
                    let from = n.rect.y.max(r.y);
                    let to = n.rect.bottom().min(r.bottom());
                    out.push(stretch((end, from), (end, to)));
                }
            }
            if !bottom {
                let next = beside(columns.clone().map(|column| (rows.end, column)).collect());
                if next.is_empty() {
                    out.push(stretch((r.x, r.bottom()), (r.right(), r.bottom())));
                }
                for n in next.iter().filter(|n| !n.lined[2]) {
                    let from = n.rect.x.max(r.x);
                    let to = n.rect.right().min(r.right());
                    out.push(stretch((from, r.bottom()), (to, r.bottom())));
                }
            }
        }
        out
    }

    /// The cells that cover one of the places `range`, row by row, each once.
    pub fn cells_in<'c>(&'c self, range: &CellRange) -> impl Iterator<Item = &'c CellFrame> {
        self.cells.iter().filter(|cell| cell.range().meets(range))
    }

    /// The places the cells that cover one of the places `range` cover together, where those are a
    /// whole rectangle: what they become when they are made one cell.
    #[must_use]
    pub fn joined(&self, range: &CellRange) -> Option<CellRange> {
        let cells = self.cells_in(range).map(CellFrame::range);
        let around = cells.reduce(|all, cell| all.with(&cell))?;
        let whole = self.cells_in(&around).all(|cell| cell.range().meets(range));
        whole.then_some(around)
    }

    /// Where the first of the cells that cover one of the places `range` stands.
    #[must_use]
    pub fn first_in(&self, range: &CellRange) -> Option<(usize, usize)> {
        let first = self.cells_in(range).next()?;
        Some((first.row, first.column))
    }

    /// The places of the whole grid of the table; none where it draws no cell.
    #[must_use]
    pub fn every_cell(&self) -> Option<CellRange> {
        let cells = self.cells.iter().map(CellFrame::range);
        cells.reduce(|all, cell| all.with(&cell))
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
    use super::super::spots::tests::table;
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
            need: 0.0,
            margin: 0.0,
            anchor: VerticalAnchor::T,
            lined: [true; 4],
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
    fn cells_chosen_join_where_they_make_a_rectangle() {
        let mut table = table();
        table.cells = merged();
        let joined = |rows, columns| table.joined(&range(rows, columns));
        assert_eq!(joined(3..4, 0..2), Some(range(3..4, 0..2)));
        // The cell over the two middle rows stands out under the one beside it.
        assert_eq!(joined(1..2, 0..2), None);
        assert_eq!(joined(1..3, 0..2), Some(range(1..3, 0..2)));
        // One place of the cell of two by two is all of it, and so with the row under it.
        assert_eq!(joined(2..4, 2..4), Some(range(1..4, 2..4)));
        assert_eq!(joined(2..4, 3..4), None);
    }

    #[test]
    fn the_place_in_a_cell_over_several_is_the_one_under_the_point() {
        let mut table = table();
        let cell = |row, column, rows, columns, rect| CellFrame {
            row,
            column,
            rows,
            columns,
            rect,
            need: 0.0,
            margin: 0.0,
            anchor: VerticalAnchor::T,
            lined: [true; 4],
        };
        // One cell over two columns, two under it.
        table.cells = vec![
            cell(0, 0, 1, 2, Rect::new(0.0, 0.0, 100.0, 20.0)),
            cell(1, 0, 1, 1, Rect::new(0.0, 20.0, 40.0, 20.0)),
            cell(1, 1, 1, 1, Rect::new(40.0, 20.0, 60.0, 20.0)),
        ];
        let to_page = table.box_to_page();
        let at = |x, y| table.place_near(to_page.apply(Point::new(x, y)));
        assert_eq!(at(10.0, 5.0), Some((0, 0)));
        assert_eq!(at(70.0, 5.0), Some((0, 1)));
        assert_eq!(at(70.0, 30.0), Some((1, 1)));
        assert_eq!(at(70.0, -8.0), Some((0, 1)));
    }

    #[test]
    fn the_cells_between_two_are_those_that_cover_a_place_between_them() {
        let mut table = table();
        table.cells = merged();
        let chosen = |from, to| -> Vec<(usize, usize)> {
            let range = table.cells_between(from, to).expect("cells there");
            let cells = table.cells_in(&range);
            cells.map(|c| (c.row, c.column)).collect()
        };
        // The cell of two by two is chosen whole, and what stands beside its other half is not.
        assert_eq!(chosen((1, 1), (1, 2)), [(1, 1), (1, 2)]);
        assert_eq!(
            chosen((1, 2), (3, 1)),
            [(1, 1), (1, 2), (2, 1), (3, 1), (3, 2)]
        );
        assert_eq!(chosen((1, 1), (0, 0)), [(0, 0), (1, 0), (1, 1)]);
        // The first of them may stand beside the places they were chosen over.
        let up = table.cells_between((1, 1), (0, 2)).expect("cells there");
        assert_eq!(table.first_in(&up), Some((0, 0)));
        assert_eq!(table.cells_between((1, 1), (4, 0)), None);
    }

    #[test]
    fn the_lines_of_the_grid_stand_where_cells_start_and_end() {
        let cell = |row, column, rows, columns, rect| CellFrame {
            row,
            column,
            rows,
            columns,
            rect,
            need: 0.0,
            margin: 0.0,
            anchor: VerticalAnchor::T,
            lined: [true; 4],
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
    fn a_side_neither_of_its_cells_draws_a_line_on_is_unlined() {
        let mut table = table();
        assert!(table.unlined().is_empty());
        let stretches = |table: &ElementGeometry| -> Vec<[(f64, f64); 2]> {
            let all = table.unlined().into_iter();
            all.map(|s| s.map(|p| (p.x, p.y))).collect()
        };
        // The bottom of the first cell: the cell over both columns under it still draws its top.
        table.cells[0].lined[3] = false;
        assert!(stretches(&table).is_empty());
        table.cells[2].lined[2] = false;
        assert_eq!(stretches(&table), [[(100.0, 70.0), (160.0, 70.0)]]);
        // Between the two cells of the first row, and at the table's edges.
        table.cells[0].lined = [false, false, false, true];
        table.cells[1].lined = [false, true, true, true];
        table.cells[2].lined = [true, false, true, false];
        assert_eq!(
            stretches(&table),
            [
                [(100.0, 50.0), (100.0, 70.0)],
                [(100.0, 50.0), (160.0, 50.0)],
                [(160.0, 50.0), (160.0, 70.0)],
                [(200.0, 70.0), (200.0, 100.0)],
                [(100.0, 100.0), (200.0, 100.0)],
            ]
        );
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
