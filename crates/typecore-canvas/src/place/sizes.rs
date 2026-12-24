//! The lengths a person drags of a layout and of its items: what holds a new one back, and what
//! becomes of the rest at it, in page px.

use typecore_draw::NodeKey;
use typecore_layout::{Arrangement, Axis, CellBlock, Fit, Spanned, TOLD};
use typecore_registry::box_edit::BoxForm;
use typecore_registry::layout::PlanKey;

use super::{EMU_PER_PX, PageLayout, emu, rect, whole};
use crate::edit::NewSpan;

/// What becomes of the items of a flow when a length in it changes, in page px. What is too little
/// to see ([`TOLD`]) is told as 0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rest {
    /// How much longer the items whose length is not given get together; below 0 for shorter.
    pub others: f64,
    /// The room no item takes.
    pub left: f64,
    /// How far the items reach past the room.
    pub past: f64,
}

impl Rest {
    fn of(fit: Fit) -> Self {
        let told = |v: i64| if v.abs() < TOLD { 0.0 } else { px(v) };
        Rest {
            others: told(fit.others),
            left: told(fit.left),
            past: told(fit.past),
        }
    }
}

/// `emu` in page px.
fn px(emu: i64) -> f64 {
    emu as f64 / EMU_PER_PX
}

impl PageLayout {
    /// Whether the frame of the layout `key` is a person's to move and to size: the editor writes
    /// its form, and neither the page nor the place of a placeholder gives it its frame.
    #[must_use]
    pub fn frame_is_free(&self, key: &NodeKey) -> bool {
        self.layout(key)
            .is_some_and(|l| !l.given && l.form != BoxForm::Source)
    }

    /// The least length along `axis` the item or the layout `key` states, and the most; none for
    /// a limit it does not state as a length.
    #[must_use]
    pub fn limits(&self, key: &NodeKey, axis: Axis) -> (Option<f64>, Option<f64>) {
        let node = self.plan(key).and_then(|plan| self.laid.nodes.get(plan));
        let limits = node.map(|n| axis.of(n.limits)).unwrap_or_default();
        (limits.least.map(px), limits.most.map(px))
    }

    /// Whether `key` is an item of a grid the editor writes, which covers cells of it.
    #[must_use]
    pub fn spans(&self, key: &NodeKey) -> bool {
        self.in_grid(key).is_some()
    }

    /// The layout node of the item `key` of a grid, with the grid.
    fn in_grid(&self, key: &NodeKey) -> Option<(&PlanKey, &PlanKey)> {
        let (plan, grid) = (self.plan(key)?, self.container_of(key)?);
        self.laid.cells_in(grid, plan).map(|_| (plan, grid))
    }

    /// The item `key` of a grid with its corner drawn to the page point `at`.
    pub(crate) fn spanned_to(&self, key: &NodeKey, at: (f64, f64)) -> Option<NewSpan> {
        let (plan, grid) = self.in_grid(key)?;
        self.new_span(key, self.laid.spanned_to(grid, plan, emu(at))?)
    }

    /// The item `key` of a grid over one column (`axis` across) or one row more, or fewer.
    #[must_use]
    pub fn span_stepped(&self, key: &NodeKey, axis: Axis, more: bool) -> Option<NewSpan> {
        let (plan, grid) = self.in_grid(key)?;
        let block = self.laid.cells_in(grid, plan)?;
        let to = |axis_of: Axis, tracks: usize| match (axis_of == axis, more) {
            (false, _) => tracks,
            (true, true) => tracks + 1,
            (true, false) => tracks.saturating_sub(1),
        };
        let (columns, rows) = (to(Axis::Row, block.columns), to(Axis::Column, block.rows));
        self.new_span(key, self.laid.spanned(grid, plan, columns, rows)?)
    }

    fn new_span(&self, key: &NodeKey, to: Spanned<PlanKey>) -> Option<NewSpan> {
        let (plan, grid) = self.in_grid(key)?;
        let tracks = self.laid.grids.get(grid)?;
        let area = |b: &CellBlock| {
            let frame = tracks.area(b.column, b.row, b.columns, b.rows)?;
            Some(rect(&frame))
        };
        let met = |item: &PlanKey| {
            let block = self.laid.cells_in(grid, item)?;
            area(&block.shared(&to.cells)?)
        };
        let node = self.laid.nodes.get(grid)?;
        Some(NewSpan {
            key: key.clone(),
            columns: to.cells.columns,
            rows: to.cells.rows,
            area: area(&to.cells)?,
            meets: to.meets.iter().filter_map(met).collect(),
            first_met: to.meets.iter().find_map(|k| self.element(k)).cloned(),
            by_cell: matches!(node.arrangement, Arrangement::Grid { placed: true, .. }),
            changes: self.laid.cells_in(grid, plan) != Some(to.cells),
        })
    }

    /// The width the contents of the item `key` need, its padding included: for one with words,
    /// that of its longest word. `None` for a layout and for an element no flow places.
    #[must_use]
    pub fn least_width(&self, key: &NodeKey) -> Option<f64> {
        let node = self.laid.nodes.get(self.plan(key)?)?;
        node.min_content.map(|(width, _)| px(width))
    }

    /// What becomes of the items beside the item `key` when it gets `length` page px along
    /// `axis`; `None` where its layout is as long as what it holds or places it by other rules
    /// than a flow of one line.
    #[must_use]
    pub fn rest_beside(&self, key: &NodeKey, axis: Axis, length: f64) -> Option<Rest> {
        self.laid
            .item_fit(self.plan(key)?, axis, whole(length))
            .map(Rest::of)
    }

    /// What becomes of the items of the layout `key` when it gets `length` page px along `axis`;
    /// `None` for a layout whose items do not stand in one line along it.
    #[must_use]
    pub fn rest_within(&self, key: &NodeKey, axis: Axis, length: f64) -> Option<Rest> {
        let plan = self.plan(key)?;
        match self.laid.nodes.get(plan)?.arrangement {
            Arrangement::Flex { axis: flow, .. } if flow == axis => {
                self.laid.container_fit(plan, whole(length)).map(Rest::of)
            }
            _ => None,
        }
    }

    /// What becomes of the items of the layout `container` when elements of the sizes `joined`, in
    /// page px, are put among them and keep those; `None` where it is as long as what it holds or
    /// its items do not stand in one line.
    #[must_use]
    pub fn rest_joined(&self, container: &PlanKey, joined: &[(f64, f64)]) -> Option<Rest> {
        let joined: Vec<(i64, i64)> = joined
            .iter()
            .map(|(width, height)| (whole(*width), whole(*height)))
            .collect();
        self.laid.joined_fit(container, &joined).map(Rest::of)
    }

    /// How many items the layout `container` places.
    #[must_use]
    pub fn items(&self, container: &PlanKey) -> usize {
        self.flow_of(container).len()
    }

    /// The gap between items of the layout `key` that stand apart along `axis`, in page px;
    /// `None` for a layout that keeps no gaps.
    #[must_use]
    pub fn gap_along(&self, key: &NodeKey, axis: Axis) -> Option<f64> {
        let node = self.laid.nodes.get(self.plan(key)?)?;
        match node.arrangement {
            Arrangement::Flex { .. } | Arrangement::Grid { .. } => {
                Some(px(node.spacing?.along(axis)))
            }
            Arrangement::Block | Arrangement::None => None,
        }
    }

    /// The length the gap of the layout `key` between items that stand apart along `axis` has to
    /// be longer than, in page px, for each item to begin after the one before it; `None` where
    /// no two stand apart that way.
    #[must_use]
    pub fn gap_limit(&self, key: &NodeKey, axis: Axis) -> Option<f64> {
        self.laid.gap_limit(self.plan(key)?, axis).map(px)
    }

    /// Whether the layout `key` keeps one gap both ways, as `gap` states it: a row or a column
    /// whose two gaps are the same length. The columns and the rows of a grid are spaced apart
    /// from each other.
    #[must_use]
    pub fn has_one_gap(&self, key: &NodeKey) -> bool {
        let gaps = [Axis::Row, Axis::Column].map(|axis| self.gap_along(key, axis));
        self.layout(key).is_some_and(|l| l.form != BoxForm::Grid)
            && matches!(gaps, [Some(across), Some(down)] if whole(across) == whole(down))
    }

    /// The padding of the layout `key` in page px: top, right, bottom, left.
    #[must_use]
    pub fn padding(&self, key: &NodeKey) -> Option<[f64; 4]> {
        Some(self.spacing(key)?.padding.map(px))
    }
}
