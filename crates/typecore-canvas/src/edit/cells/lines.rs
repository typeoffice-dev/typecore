//! A line of a table's grid taken by the pointer: between two of its columns or its rows, or an
//! edge of the table.
//!
//! A drag carries the line through the whole table to the pointer, and its release hands back
//! where it went ([`Intent::MoveLine`]). A line of the columns pressed twice asks for the width
//! the words of the column in front of it take ([`Intent::FitColumn`]). What the cells on both
//! sides then do is the owner's.

use typecore_draw::{NodeKey, Point};
use typecore_render::boxes::edit::TableLine;
use typecore_text::writing::Axis;

use super::super::{Drag, EditState, Intent, Trigger};
use super::keys::Entry;
use crate::hit::Answers;

impl EditState {
    /// A press at the page point `from` on the line `line` of the table `table`, which a drag
    /// then moves. The caret or the cells chosen in the table stay; else the table is selected.
    pub(in crate::edit) fn press_line(
        &mut self,
        table: &NodeKey,
        line: TableLine,
        from: (f64, f64),
    ) -> Vec<Intent> {
        let mut out = Vec::new();
        match &mut self.editing {
            Some(words) if words.key == *table => out.extend(words.end(Trigger::Click)),
            _ => {
                out.extend(self.leave_words());
                out.extend(self.select(vec![table.clone()]));
            }
        }
        self.drag = Some(Drag::GridLine {
            table: table.clone(),
            line,
            from,
        });
        out
    }

    /// A line of the table `table` let go where it was taken, at the page point `at`: one between
    /// two rows, or under the last, puts the caret after the words of the cell over it
    /// (PowerPoint 16.114, measured); one between columns leaves what the press selected.
    pub(in crate::edit) fn clicked_line(
        &mut self,
        slide: &dyn Answers,
        table: &NodeKey,
        line: TableLine,
        at: (f64, f64),
    ) -> Option<Intent> {
        let TableLine::Row { line } = line else {
            return None;
        };
        let e = slide.element(table)?;
        let x = e.to_box(Point::new(at.0, at.1))?.x;
        let over = e
            .cells
            .iter()
            .find(|c| c.row + c.rows == line && (c.rect.x..=c.rect.right()).contains(&x))?;
        self.enter_cell(slide, table, (over.row, over.column), Entry::End)
            .pop()
    }
}

/// Asks the column in front of the line `line` of the table `table` for the width the words of
/// the cells that end at the line take with none of their lines broken, those of an empty cell
/// the room of its mark; of a cell over several columns, what the others leave to it. None where
/// no words of the cells are set along the rows.
pub(in crate::edit) fn fitted(slide: &dyn Answers, table: &NodeKey, line: usize) -> Option<Intent> {
    let e = slide.element(table)?;
    let column = line.checked_sub(1)?;
    let lines = e.column_lines();
    let width = (*lines.get(line)?)? - (*lines.get(column)?)?;
    let ending = e.cells.iter().filter(|c| c.column + c.columns == line);
    let asked = ending.filter_map(|c| {
        let words = slide.body(table, Some((c.row, c.column)))?.body();
        let along = words.writing().axis() == Axis::Horizontal;
        along.then(|| words.unbroken() - (c.rect.width - width))
    });
    Some(Intent::FitColumn {
        table: table.clone(),
        column,
        width: asked.reduce(f64::max)?,
    })
}
