//! The columns and the rows of a grid as a person reads and drags them, in page px.

use typecore_draw::NodeKey;
use typecore_layout::{Arrangement, Axis, CellBlock, GridTracks, TrackSize};
use typecore_registry::layout::PlanKey;

use super::{EMU_PER_PX, PageLayout, whole};
use crate::edit::NewTracks;

/// A column or a row of a grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    /// Where it starts and ends on the page.
    pub from: f64,
    pub to: f64,
    /// How long it is written to be.
    pub size: TrackSize,
}

impl PageLayout {
    /// The tracks of the grid `key`; none for any other layout.
    #[must_use]
    pub fn grid(&self, key: &NodeKey) -> Option<&GridTracks> {
        self.laid.grids.get(self.plan(key)?)
    }

    /// The columns (`axis` across) or the rows (down) of the grid `key`, none for any other
    /// layout.
    #[must_use]
    pub fn tracks(&self, key: &NodeKey, axis: Axis) -> Vec<Track> {
        let Some(grid) = self.grid(key) else {
            return Vec::new();
        };
        let px = |emu: i64| emu as f64 / EMU_PER_PX;
        grid.along(axis)
            .iter()
            .zip(grid.sizes_along(axis))
            .map(|(&(from, to), &size)| Track {
                from: px(from),
                to: px(to),
                size,
            })
            .collect()
    }

    /// The items of the grid `key` that stand in its `at`th column (`axis` across) or row (down)
    /// and in no other, which is asked about before it is taken away, and whether they are all
    /// the grid has. An item the page draws nothing for and no person can select is left out.
    #[must_use]
    pub fn alone_in(&self, key: &NodeKey, axis: Axis, at: usize) -> (Vec<NodeKey>, bool) {
        let grid = self.plan(key).and_then(|plan| self.laid.nodes.get(plan));
        let items = grid.map_or(&[][..], |grid| &grid.children);
        let within = |item: &&PlanKey| {
            let cells = self.laid.nodes.get(*item).and_then(|node| node.cells);
            cells.is_some_and(|cells| CellBlock::from(cells).along(axis) == (at, 1))
        };
        let alone: Vec<&PlanKey> = items.iter().filter(within).collect();
        let all = alone.len() == items.len();
        let keys = alone.into_iter().filter_map(|item| self.element(item));
        (keys.cloned().collect(), all)
    }

    /// The cells of its grid the item `key` stands in, with the key of the grid; none for what
    /// stands in no grid.
    #[must_use]
    pub fn cells_of(&self, key: &NodeKey) -> Option<(&NodeKey, CellBlock)> {
        let grid = self.container_of(key)?;
        let cells = self.laid.cells_in(grid, self.plan(key)?)?;
        Some((self.element(grid)?, cells))
    }

    /// Whether the items of the grid `key` state the cells they stand in.
    #[must_use]
    pub fn is_by_cell(&self, key: &NodeKey) -> bool {
        let grid = self.plan(key).and_then(|plan| self.laid.nodes.get(plan));
        grid.is_some_and(|n| matches!(n.arrangement, Arrangement::Grid { placed: true, .. }))
    }

    /// The grid `key` with its `border`th column or row `first` page px long and the next one
    /// taking the rest of the two; none where that border is not one to move.
    #[must_use]
    pub fn border_to(
        &self,
        key: &NodeKey,
        axis: Axis,
        border: usize,
        first: f64,
    ) -> Option<NewTracks> {
        let grid = self.grid(key)?;
        let (least, most) = grid.reach(axis, border)?;
        let first = whole(first).clamp(least, most);
        let list = grid.resized(axis, border, first)?;
        let at = border - axis.of((grid.stated.0.start, grid.stated.1.start));
        let sizes = [*list.get(at)?, *list.get(at + 1)?];
        let both = |of: usize| {
            let (from, to) = grid.along(axis)[of];
            to - from
        };
        Some(NewTracks {
            layout: key.clone(),
            axis,
            border,
            first: first as f64 / EMU_PER_PX,
            second: (both(border) + both(border + 1) - first) as f64 / EMU_PER_PX,
            changes: sizes != grid.sizes_along(axis)[border..border + 2],
            sizes,
            ratio: None,
        })
    }
}
