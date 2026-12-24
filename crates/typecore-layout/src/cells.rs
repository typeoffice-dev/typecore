//! Items put at another cell of a grid whose items state their cells: the cells each comes to
//! cover, the item one trades cells with, and whether others hold cells it needs. What an editor
//! shows while one is dragged and what it writes at the release ask the same question here.

use std::iter::repeat_n;

use crate::edit::{GridCells, track_at};
use crate::{GridTracks, Laid};

/// Cells of a grid that stand together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellBlock {
    /// The first column and the first row, counted from zero among all the columns and all the
    /// rows of the grid's [`GridTracks`].
    pub column: usize,
    pub row: usize,
    /// How many columns and rows, one at the least.
    pub columns: usize,
    pub rows: usize,
}

impl From<GridCells> for CellBlock {
    fn from(cells: GridCells) -> Self {
        CellBlock {
            column: cells.column,
            row: cells.row,
            columns: cells.columns,
            rows: cells.rows,
        }
    }
}

impl CellBlock {
    /// One cell.
    #[must_use]
    pub fn one(column: usize, row: usize) -> Self {
        CellBlock {
            column,
            row,
            columns: 1,
            rows: 1,
        }
    }

    /// Whether the cell `(column, row)` is one of them.
    #[must_use]
    pub fn holds(&self, (column, row): (usize, usize)) -> bool {
        (self.column..self.column + self.columns).contains(&column)
            && (self.row..self.row + self.rows).contains(&row)
    }

    /// The cells that are in both; none where they share none.
    #[must_use]
    pub fn shared(&self, other: &CellBlock) -> Option<CellBlock> {
        let (column, row) = (self.column.max(other.column), self.row.max(other.row));
        let right = (self.column + self.columns).min(other.column + other.columns);
        let bottom = (self.row + self.rows).min(other.row + other.rows);
        self.meets(other).then(|| CellBlock {
            column,
            row,
            columns: right - column,
            rows: bottom - row,
        })
    }

    fn meets(&self, other: &CellBlock) -> bool {
        self.column < other.column + other.columns
            && other.column < self.column + self.columns
            && self.row < other.row + other.rows
            && other.row < self.row + self.rows
    }

    /// The same cells from `(column, row)`, or from the nearest place there is room for them in
    /// a grid of `(columns, rows)`.
    fn placed(self, (column, row): (usize, usize), (columns, rows): (usize, usize)) -> Self {
        CellBlock {
            column: column.min(columns.saturating_sub(self.columns)),
            row: row.min(rows.saturating_sub(self.rows)),
            ..self
        }
    }
}

/// Where what is put at a cell of a grid comes to stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToCells<K> {
    /// The cells each comes to cover, in the order they were named in, then those of what is new.
    pub cells: Vec<CellBlock>,
    /// The item one trades cells with, which gets the cells that one had.
    pub trades: Option<(K, CellBlock)>,
    /// Whether another item holds some of these cells, so that nothing can be put there.
    pub taken: bool,
}

/// The cells an item of a grid would cover with another number of columns and rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spanned<K> {
    pub cells: CellBlock,
    /// The other items that stand in the cells it does not cover yet, in the order the grid holds
    /// them.
    pub meets: Vec<K>,
}

impl<K: Ord + Clone> Laid<K> {
    /// The item `key` of `grid` from its first cell on over `columns` columns and `rows` rows: one
    /// at the least, and no more than the grid has from there. `None` for what the grid does not
    /// place.
    #[must_use]
    pub fn spanned(&self, grid: &K, key: &K, columns: usize, rows: usize) -> Option<Spanned<K>> {
        let block = self.cells_in(grid, key)?;
        let (across, down) = self.grids.get(grid).map(size_of)?;
        let held = |to: usize, room: usize| to.min(room).max(1);
        let cells = CellBlock {
            columns: held(columns, across.saturating_sub(block.column)),
            rows: held(rows, down.saturating_sub(block.row)),
            ..block
        };
        let children = &self.nodes.get(grid)?.children;
        let meets = children
            .iter()
            .filter(|k| *k != key)
            .filter(|k| {
                let held = self.cells_in(grid, k);
                held.is_some_and(|b| b.meets(&cells) && !b.meets(&block))
            })
            .cloned()
            .collect();
        Some(Spanned { cells, meets })
    }

    /// The item `key` of `grid` drawn out from its first cell to the point `(x, y)` (EMU), to the
    /// edges of the tracks it lies in ([`Laid::spanned`]).
    #[must_use]
    pub fn spanned_to(&self, grid: &K, key: &K, (x, y): (i64, i64)) -> Option<Spanned<K>> {
        let tracks = self.grids.get(grid)?;
        let block = self.cells_in(grid, key)?;
        let to = |tracks: &[(i64, i64)], v: i64| {
            let (first, last) = (tracks.first()?.0, tracks.last()?.1);
            track_at(tracks, v.clamp(first, last.max(first)))
        };
        let (column, row) = (to(&tracks.columns, x)?, to(&tracks.rows, y)?);
        let over = |from: usize, to: usize| (to + 1).saturating_sub(from);
        self.spanned(grid, key, over(block.column, column), over(block.row, row))
    }

    /// Where `items`, and `new` more things the tree does not hold, come to stand once the first
    /// of them is put at the cell `at` (column and row, from zero) of `grid`; `grip` is how many columns and rows into that one the cell it
    /// is held at lies. An item of the grid keeps the cells it spans, and what comes from
    /// elsewhere takes one. One item of the grid put on another trades cells with it; several
    /// items keep the places they have to each other, and several of which one comes from
    /// elsewhere take the open cells from `at` on, a row after the other. `None` for nothing
    /// to put and for a node that is no grid with that cell.
    #[must_use]
    pub fn to_cell(
        &self,
        grid: &K,
        items: &[&K],
        new: usize,
        at: (usize, usize),
        grip: (usize, usize),
    ) -> Option<ToCells<K>> {
        let size = self.grids.get(grid).map(size_of)?;
        if at.0 >= size.0 || at.1 >= size.1 {
            return None;
        }
        let own: Vec<Option<CellBlock>> = items
            .iter()
            .map(|key| self.cells_in(grid, key))
            .chain(repeat_n(None, new))
            .collect();
        let others: Vec<(&K, CellBlock)> = self
            .nodes
            .get(grid)?
            .children
            .iter()
            .filter(|k| !items.contains(k))
            .filter_map(|k| Some((k, self.cells_in(grid, k)?)))
            .collect();
        let open = |block: &CellBlock| !others.iter().any(|(_, held)| held.meets(block));
        let from = (at.0.saturating_sub(grip.0), at.1.saturating_sub(grip.1));
        let stated: Option<Vec<CellBlock>> = own.iter().copied().collect();
        let (cells, taken) = match (own.as_slice(), stated) {
            ([], _) => return None,
            ([Some(block)], _) => {
                if let Some((other, held)) = others.iter().find(|(_, held)| held.holds(at)) {
                    return Some(ToCells {
                        cells: vec![*held],
                        trades: Some(((*other).clone(), *block)),
                        taken: false,
                    });
                }
                let to = block.placed(from, size);
                let found = around(*block, at, size, to).find(open);
                (vec![found.unwrap_or(to)], found.is_none())
            }
            (_, Some(blocks)) => {
                let cells = moved_together(&blocks, from, size);
                let taken = !cells.iter().all(open);
                (cells, taken)
            }
            _ => {
                let mut cells: Vec<CellBlock> = Vec::new();
                for block in &own {
                    let block = block.unwrap_or(CellBlock::one(0, 0));
                    let next = |to: &CellBlock| open(to) && !cells.iter().any(|c| c.meets(to));
                    match in_rows(block, at, size).find(next) {
                        Some(to) => cells.push(to),
                        None => break,
                    }
                }
                let taken = cells.len() < own.len() || !cells.iter().any(|c| c.holds(at));
                match taken {
                    true => (vec![CellBlock::one(at.0, at.1)], true),
                    false => (cells, false),
                }
            }
        };
        Some(ToCells {
            cells,
            trades: None,
            taken,
        })
    }

    /// Where the item `key` of `grid` comes to stand one column (`columns` 1 or -1) or one row
    /// (`rows`) on, as an arrow key moves it; `None` past the grid's edge, where cells it needs
    /// are held by more than the item it would trade with, and for what is no item of it.
    #[must_use]
    pub fn cell_beside(
        &self,
        grid: &K,
        key: &K,
        (columns, rows): (isize, isize),
    ) -> Option<ToCells<K>> {
        let block = self.cells_in(grid, key)?;
        // The cell past the edge it moves over, held at that edge of it.
        let next = |start: usize, length: usize, by: isize| match by {
            0 => Some((start, 0)),
            1.. => Some((start + length, length - 1)),
            _ => Some((start.checked_sub(1)?, 0)),
        };
        let (column, across) = next(block.column, block.columns, columns)?;
        let (row, down) = next(block.row, block.rows, rows)?;
        self.to_cell(grid, &[key], 0, (column, row), (across, down))
            .filter(|to| !to.taken)
    }

    /// The cells the item `key` of `grid` covers; `None` for what it places in no cell.
    #[must_use]
    pub fn cells_in(&self, grid: &K, key: &K) -> Option<CellBlock> {
        let node = self.nodes.get(key)?;
        (node.parent.as_ref() == Some(grid))
            .then_some(node.cells)
            .flatten()
            .map(CellBlock::from)
    }
}

/// How many columns and rows `tracks` has.
fn size_of(tracks: &GridTracks) -> (usize, usize) {
    (tracks.columns.len(), tracks.rows.len())
}

/// The places in a grid of `size` where cells as many as `block` hold the cell `at`, the ones
/// nearest to `to` first.
fn around(
    block: CellBlock,
    at: (usize, usize),
    size: (usize, usize),
    to: CellBlock,
) -> impl Iterator<Item = CellBlock> {
    let starts = |at: usize, length: usize, size: usize| {
        at.saturating_sub(length - 1)..=at.min(size.saturating_sub(length))
    };
    let rows = starts(at.1, block.rows, size.1);
    let columns = starts(at.0, block.columns, size.0);
    let mut places: Vec<CellBlock> = rows
        .flat_map(|row| {
            columns.clone().map(move |column| CellBlock {
                column,
                row,
                ..block
            })
        })
        .collect();
    places.sort_by_key(|p| p.column.abs_diff(to.column) + p.row.abs_diff(to.row));
    places.into_iter()
}

/// The places in a grid of `size` for cells as many as `block`, from the cell `at` on, a row
/// after the other.
fn in_rows(
    block: CellBlock,
    at: (usize, usize),
    size: (usize, usize),
) -> impl Iterator<Item = CellBlock> {
    let from = at.1 * size.0 + at.0;
    (from..size.0 * size.1)
        .map(move |cell| CellBlock {
            column: cell % size.0,
            row: cell / size.0,
            ..block
        })
        .filter(move |b| b.column + b.columns <= size.0 && b.row + b.rows <= size.1)
}

/// `blocks` moved together so that the first of them starts at `from`, or as near to it as all
/// of them stay in a grid of `size`.
fn moved_together(
    blocks: &[CellBlock],
    from: (usize, usize),
    size: (usize, usize),
) -> Vec<CellBlock> {
    let Some(first) = blocks.first() else {
        return Vec::new();
    };
    let shifted =
        |start: fn(&CellBlock) -> usize, end: fn(&CellBlock) -> usize, to: usize, size: usize| {
            let near = blocks.iter().map(start).min().unwrap_or(0);
            let far = blocks.iter().map(end).max().unwrap_or(0);
            // Counted from the block's own first start, so that nothing goes below zero.
            let least = start(first) - near;
            let most = (size + start(first)).saturating_sub(far);
            (start(first), Ord::clamp(to, least, most.max(least)))
        };
    let across = shifted(|b| b.column, |b| b.column + b.columns, from.0, size.0);
    let down = shifted(|b| b.row, |b| b.row + b.rows, from.1, size.1);
    let on = |start: usize, (was, to): (usize, usize)| (start + to).saturating_sub(was);
    blocks
        .iter()
        .map(|b| CellBlock {
            column: on(b.column, across),
            row: on(b.row, down),
            ..*b
        })
        .collect()
}
