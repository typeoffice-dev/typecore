//! The cells an item of a grid covers while a person draws its corner over others, and one more or
//! one fewer by ⇧ and an arrow key (layout-ui.md 「격자 칸 합치기」).

use typecore_draw::{NodeKey, Rect};
use typecore_layout::Axis;

use super::{EditState, Intent};
use crate::hit::Answers;

/// The cells a drag of its corner would have an item of a grid cover.
#[derive(Clone, Debug, PartialEq)]
pub struct NewSpan {
    pub key: NodeKey,
    pub columns: usize,
    pub rows: usize,
    /// These cells, page px.
    pub area: Rect,
    /// The cells other items stand in among them, page px.
    pub meets: Vec<Rect>,
    /// The first of those items the page draws or a person can select.
    pub first_met: Option<NodeKey>,
    /// Whether the items of the grid state their cells, so that it cannot be let go over another;
    /// in any other grid those after it go on to the next cells.
    pub by_cell: bool,
    /// Whether they are other cells than it covers.
    pub changes: bool,
}

impl NewSpan {
    /// Whether other items hold cells it would cover, so that a release leaves it as it is.
    #[must_use]
    pub fn is_held(&self) -> bool {
        self.by_cell && !self.meets.is_empty()
    }

    /// What a release asks for: nothing where it keeps its cells and where others hold them.
    pub(super) fn asked(self) -> Option<Intent> {
        (self.changes && !self.is_held()).then_some(Intent::Span {
            key: self.key,
            columns: self.columns,
            rows: self.rows,
        })
    }
}

impl EditState {
    /// The cells the item `key` of a grid would cover with its corner drawn to `at`.
    pub(super) fn new_span(
        &self,
        slide: &dyn Answers,
        key: &NodeKey,
        at: (f64, f64),
    ) -> Option<NewSpan> {
        slide.layout()?.spanned_to(key, at)
    }

    /// One column (`axis` across) or one row more, or fewer, for the item `key` of a grid; none
    /// for any other element, past the edge of the grid and below one cell.
    pub(super) fn span_step(
        slide: &dyn Answers,
        key: &NodeKey,
        axis: Axis,
        more: bool,
    ) -> Option<Intent> {
        let span = slide.layout()?.span_stepped(key, axis, more)?;
        // Where other items stand the command says so.
        span.changes.then_some(Intent::Span {
            key: span.key,
            columns: span.columns,
            rows: span.rows,
        })
    }
}
