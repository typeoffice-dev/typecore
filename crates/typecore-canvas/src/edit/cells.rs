//! Cells of a table chosen together, in place of the words of one of them.
//!
//! A drag that leaves the cell it was pressed in, a press beside the table, ⇧ with a press or
//! an arrow key, and a command of the owner's choose them: the places of the table's grid from
//! the cell they were chosen from to the one they reach. A merged cell that covers one of them is
//! chosen whole, and no cell beside it is for that (PowerPoint 16.114, measured). They are chosen
//! only while their table is the one element selected and none of its words are edited. `keys`
//! says what the keys do to them, and in the words of a cell.
//!
//! One edit: the cells chosen are found again on the page its build draws, a walk of that one
//! table's cells.

use typecore_draw::NodeKey;
use typecore_render::boxes::edit::{CellRange, ElementGeometry, TableSpot};
use typecore_text::editing::TextPos;

use super::{Drag, EditState, Intent, Trigger, Words, point};
use crate::hit::{Answers, Target};

mod keys;
mod lines;

use keys::Entry;
pub(super) use lines::fitted;

/// Cells of a table chosen together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cells {
    /// The table: the one element selected.
    pub table: NodeKey,
    /// The cell they were chosen from, by its row and its grid column.
    pub from: (usize, usize),
    /// The cell they reach, by its row and its grid column.
    pub to: (usize, usize),
    /// The places between the two: the cells chosen are those that cover one of them.
    pub range: CellRange,
}

impl Cells {
    /// The cells at the places `range` of the table `table`, from its first to its last.
    #[must_use]
    pub fn of(table: NodeKey, range: CellRange) -> Self {
        Cells {
            table,
            from: (range.rows.start, range.columns.start),
            to: (
                range.rows.end.saturating_sub(1),
                range.columns.end.saturating_sub(1),
            ),
            range,
        }
    }

    /// The cells of the table `e`, keyed `table`, from the one over `from` to the one over `to`;
    /// none where it draws none there.
    fn between(
        table: &NodeKey,
        e: &ElementGeometry,
        from: (usize, usize),
        to: (usize, usize),
    ) -> Option<Self> {
        Some(Cells {
            table: table.clone(),
            from,
            to,
            range: e.cells_between(from, to)?,
        })
    }

    /// The whole rows of the table `e`, keyed `table`, or its whole columns, from those of the
    /// cell over `from` to those of the one over `to`, and those the merged cells in them cover.
    fn whole(
        table: &NodeKey,
        e: &ElementGeometry,
        from: (usize, usize),
        to: (usize, usize),
        lines: Lines,
    ) -> Option<Self> {
        let all = e.every_cell()?;
        let last = (
            all.rows.end.checked_sub(1)?,
            all.columns.end.checked_sub(1)?,
        );
        let ends = |first: usize, last: usize, back: bool| match back {
            true => (last, first),
            false => (first, last),
        };
        let (from, to) = match lines {
            Lines::Rows => {
                let rows = e
                    .cells_between((from.0, 0), (to.0, last.1))?
                    .grown(&e.cells)
                    .rows;
                let (from, to) = ends(rows.start, rows.end.checked_sub(1)?, to.0 < from.0);
                ((from, 0), (to, last.1))
            }
            Lines::Columns => {
                let columns = e
                    .cells_between((0, from.1), (last.0, to.1))?
                    .grown(&e.cells)
                    .columns;
                let (from, to) = ends(columns.start, columns.end.checked_sub(1)?, to.1 < from.1);
                ((0, from), (last.0, to))
            }
        };
        Cells::between(table, e, from, to)
    }
}

/// The lines of a table's grid that are chosen whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lines {
    Rows,
    Columns,
}

/// What of a table is chosen whole (「표 레이아웃」 › 「선택」).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whole {
    /// The rows the caret or the cells chosen stand in.
    Rows,
    /// Their columns.
    Columns,
    /// The table itself, with none of its cells chosen and none of its words edited.
    Table,
}

impl EditState {
    /// The cells chosen: of the one element selected, while none of its words are edited.
    #[must_use]
    pub fn cells_chosen(&self) -> Option<&Cells> {
        let alone = |table: &NodeKey| matches!(self.selected.as_slice(), [key] if key == table);
        self.cells
            .as_ref()
            .filter(|chosen| self.editing.is_none() && alone(&chosen.table))
    }

    /// Finds the cells chosen on the page now drawn; none are chosen once their table has no
    /// cell where they were chosen from or reach.
    pub(crate) fn hold_cells(&mut self, slide: &dyn Answers) {
        if self.cells.is_none() {
            return;
        }
        let found = self.cells_chosen().and_then(|chosen| {
            let e = slide.element(&chosen.table)?;
            Cells::between(&chosen.table, e, chosen.from, chosen.to)
        });
        self.cells = found;
    }

    /// Leaves the words edited, with what is composed in them written.
    pub(super) fn leave_words(&mut self) -> Vec<Intent> {
        let mut out = self.composed();
        if self.editing.take().is_some() {
            out.push(Intent::Text(None));
        }
        out
    }

    /// Chooses `cells`, leaving the words edited.
    fn choose(&mut self, cells: Cells) -> Vec<Intent> {
        let mut out = self.leave_words();
        out.push(Intent::Cells(Some(cells.range.clone())));
        self.cells = Some(cells);
        out
    }

    /// Chooses what `whole` names of the table the caret or the cells chosen are in.
    pub(crate) fn choose_whole(&mut self, slide: &dyn Answers, whole: Whole) -> Vec<Intent> {
        if whole == Whole::Table {
            let mut out = self.leave_words();
            if self.cells.take().is_some() {
                out.push(Intent::Cells(None));
            }
            return out;
        }
        let held = match (&self.editing, self.cells_chosen()) {
            (Some(words), _) => words.cell.map(|at| (&words.key, CellRange::of(at))),
            (None, Some(chosen)) => Some((&chosen.table, chosen.range.clone())),
            (None, None) => None,
        };
        let lines = match whole {
            Whole::Rows => Lines::Rows,
            Whole::Columns | Whole::Table => Lines::Columns,
        };
        let cells = held.and_then(|(table, held)| {
            let held = held.grown(&slide.element(table)?.cells);
            let from = (held.rows.start, held.columns.start);
            let to = (
                held.rows.end.checked_sub(1)?,
                held.columns.end.checked_sub(1)?,
            );
            Cells::whole(table, slide.element(table)?, from, to, lines)
        });
        cells.map_or_else(Vec::new, |cells| self.choose(cells))
    }

    /// A press on the spot `spot` of the table `table`: selects the table alone and chooses its
    /// rows or its columns there, or selects all words of the cell, and a drag goes on from
    /// them.
    pub(super) fn press_spot(
        &mut self,
        slide: &dyn Answers,
        table: &NodeKey,
        spot: TableSpot,
    ) -> Vec<Intent> {
        let mut out = self.leave_words();
        out.extend(self.select(vec![table.clone()]));
        self.drag = Some(Drag::Spot(spot));
        let (at, lines) = match spot {
            TableSpot::Rows { at, .. } => (at, Lines::Rows),
            TableSpot::Columns { at, .. } => (at, Lines::Columns),
            TableSpot::Words { at } => {
                out.extend(self.enter_cell(slide, table, at, Entry::All));
                return out;
            }
            TableSpot::Frame | TableSpot::Line(_) => return out,
        };
        let chosen = slide
            .element(table)
            .and_then(|e| Cells::whole(table, e, at, at, lines));
        if let Some(cells) = chosen {
            out.extend(self.choose(cells));
        }
        out
    }

    /// The cells from the one whose words are edited to the one near the page point `at`, once
    /// that is another, and where the words were selected from.
    fn reached(&self, slide: &dyn Answers, at: (f64, f64)) -> Option<(Cells, TextPos)> {
        let words = self.editing.as_ref()?;
        let from = words.cell?;
        let e = slide.element(&words.key)?;
        let to = near(e, at).filter(|to| *to != from)?;
        Some((Cells::between(&words.key, e, from, to)?, words.anchor))
    }

    /// The cell the caret is in, or the cells chosen were chosen from, with its table.
    fn cell_held(&self) -> Option<(&NodeKey, (usize, usize))> {
        match (&self.editing, self.cells_chosen()) {
            (Some(words), _) => Some((&words.key, words.cell?)),
            (None, Some(chosen)) => Some((&chosen.table, chosen.from)),
            (None, None) => None,
        }
    }

    /// A ⇧ press that landed on `target` while the caret is in another cell of its table, or
    /// cells of it are chosen: chooses the cells from there to the one pressed, and a drag goes
    /// on from it. None where the press is no such one.
    pub(super) fn press_extends(
        &mut self,
        slide: &dyn Answers,
        target: &Target,
    ) -> Option<Vec<Intent>> {
        let to = target.cell?;
        let (table, from) = self.cell_held()?;
        if *table != target.key || (self.editing.is_some() && from == to) {
            return None;
        }
        let cells = Cells::between(table, slide.element(table)?, from, to)?;
        self.drag = Some(Drag::Cells { caret: None });
        Some(self.choose(cells))
    }

    /// While a press in a table is dragged with the pointer over the page point `at`: selects
    /// the words of the cell pressed up to it, chooses the cells up to the one under it once it
    /// is over another, and selects words again once it is back. A press beside the table goes
    /// on over its rows or its columns. Any other words are selected as
    /// [`EditState::drag_words`] does.
    pub fn drag_text(&mut self, slide: &dyn Answers, at: (f64, f64)) -> Vec<Intent> {
        let out = self.dragged_text(slide, at);
        self.queued(out)
    }

    fn dragged_text(&mut self, slide: &dyn Answers, at: (f64, f64)) -> Vec<Intent> {
        match self.drag {
            Some(Drag::Words | Drag::Computed { .. }) => {
                let Some((cells, anchor)) = self.reached(slide, at) else {
                    self.drag_words(slide, at);
                    return Vec::new();
                };
                // A press on computed text left the caret where it was: the words are selected
                // from the text pressed.
                let caret = match self.drag {
                    Some(Drag::Computed { run }) => run.start,
                    _ => anchor,
                };
                self.drag = Some(Drag::Cells { caret: Some(caret) });
                self.choose(cells)
            }
            Some(Drag::Spot(TableSpot::Words { .. })) => {
                let Some((cells, _)) = self.reached(slide, at) else {
                    return Vec::new();
                };
                self.drag = Some(Drag::Cells { caret: None });
                self.choose(cells)
            }
            Some(Drag::Spot(spot)) => {
                let lines = match spot {
                    TableSpot::Rows { .. } => Lines::Rows,
                    TableSpot::Frame
                    | TableSpot::Columns { .. }
                    | TableSpot::Words { .. }
                    | TableSpot::Line(_) => Lines::Columns,
                };
                let further = self.cells.as_ref().and_then(|chosen| {
                    let e = slide.element(&chosen.table)?;
                    let to = near(e, at)?;
                    Cells::whole(&chosen.table, e, chosen.from, to, lines)
                        .filter(|cells| cells != chosen)
                });
                further.map_or_else(Vec::new, |cells| self.choose(cells))
            }
            Some(Drag::Cells { caret }) => {
                let Some(chosen) = &self.cells else {
                    return Vec::new();
                };
                let Some(e) = slide.element(&chosen.table) else {
                    return Vec::new();
                };
                let Some(to) = near(e, at).filter(|to| *to != chosen.to) else {
                    return Vec::new();
                };
                match caret {
                    Some(caret) if to == chosen.from => {
                        let words = Words::at(chosen.table.clone(), Some(to), caret);
                        let out = vec![Intent::Text(Some(words.editing()))];
                        self.cells = None;
                        self.editing = Some(words);
                        self.drag = Some(Drag::Words);
                        self.drag_words(slide, at);
                        out
                    }
                    _ => {
                        let cells = Cells::between(&chosen.table, e, chosen.from, to);
                        cells.map_or_else(Vec::new, |cells| self.choose(cells))
                    }
                }
            }
            _ => Vec::new(),
        }
    }

    /// Writes what an input method has under way in the words edited, which the caret is about
    /// to leave.
    fn composed(&mut self) -> Vec<Intent> {
        let Some(words) = self.editing.as_mut() else {
            return Vec::new();
        };
        let mut out: Vec<Intent> = words.settle_around().into_iter().collect();
        out.extend(words.end(Trigger::LeaveWords));
        out
    }
}

/// The place of the cell of the table `e` the page point `at` is in, else of the nearest.
fn near(e: &ElementGeometry, at: (f64, f64)) -> Option<(usize, usize)> {
    e.cell_near(point(at)).map(|c| (c.row, c.column))
}

/// Every cell of the table `e`, keyed `table`.
fn all_of(table: &NodeKey, e: &ElementGeometry) -> Option<Cells> {
    Some(Cells::of(table.clone(), e.every_cell()?))
}
