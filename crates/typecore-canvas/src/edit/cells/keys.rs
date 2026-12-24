//! What the keys do in a table: while cells of it are chosen, and in the words of one of them
//! (PowerPoint 16.114, measured).
//!
//! The caret goes from cell to cell: Tab and ⇧Tab take it to the next and the previous one, whose
//! words are then selected, and an arrow key past the end of a cell's words into another one.
//! ← and → go through the cells row by row, ↑ and ↓ down one column and on at the top of the
//! next. ⇧ with an arrow key chooses cells instead of going to one.

use egui::{Event, Key, Modifiers};
use typecore_draw::{NodeKey, Point};
use typecore_render::boxes::edit::{CellFrame, CellRange, ElementGeometry};
use typecore_text::editing::{Placed, TextPos};

use super::{Cells, all_of, every};
use crate::edit::{EditState, Intent, Words, writable};
use crate::hit::Answers;

/// Where in a cell's words the caret goes when it enters them.
pub(super) enum Entry {
    /// To their start, or to their end.
    Start,
    End,
    /// To their end, all of them selected.
    All,
    /// To their first line or their last, as far along it as this page point stands.
    First(Point),
    Last(Point),
}

/// A step from a cell to another one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Up,
    Down,
}

impl Side {
    fn of(key: Key) -> Option<Self> {
        match key {
            Key::ArrowLeft => Some(Side::Left),
            Key::ArrowRight => Some(Side::Right),
            Key::ArrowUp => Some(Side::Up),
            Key::ArrowDown => Some(Side::Down),
            _ => None,
        }
    }

    /// The cell of `e` drawn beside the one over `at` on this side; none at the table's edge.
    fn beside(self, e: &ElementGeometry, at: (usize, usize)) -> Option<&CellFrame> {
        // Two cells side by side share an edge, which rounding may leave a little apart.
        const SHARED: f64 = 0.5;
        let cell = e.cell_over(at)?.rect;
        let (row, column) = at;
        let level = |c: &CellFrame| match self {
            Side::Left | Side::Right => c.range().rows.contains(&row),
            Side::Up | Side::Down => c.range().columns.contains(&column),
        };
        let away = |c: &CellFrame| match self {
            Side::Left => cell.x - c.rect.right(),
            Side::Right => c.rect.x - cell.right(),
            Side::Up => cell.y - c.rect.bottom(),
            Side::Down => c.rect.y - cell.bottom(),
        };
        e.cells
            .iter()
            .filter(|c| level(c) && away(c) >= -SHARED)
            .min_by(|a, b| away(a).total_cmp(&away(b)))
    }

    /// The cell the caret goes to from the one over `at`: past the end of a row to the next
    /// one's first cell, past the foot of a column to the next one's top; none at the table's
    /// ends.
    fn after(self, e: &ElementGeometry, at: (usize, usize)) -> Option<&CellFrame> {
        let from = e.cell_over(at)?;
        match self {
            Side::Left => in_order(e, at, false),
            Side::Right => in_order(e, at, true),
            Side::Down => self.beside(e, at).or_else(|| {
                let next = from.column + from.columns;
                e.cell_over((0, next))
            }),
            Side::Up => self.beside(e, at).or_else(|| {
                let foot = every(e)?.rows.end.checked_sub(1)?;
                e.cell_over((foot, from.column.checked_sub(1)?))
            }),
        }
    }

    /// The cell the cells chosen reach from the one over `at`: the one beside it, and in the
    /// last column the one under it, in the first the one above it, so a row more is chosen of
    /// the same columns.
    fn further(self, e: &ElementGeometry, at: (usize, usize)) -> Option<&CellFrame> {
        self.beside(e, at).or_else(|| match self {
            Side::Right => Side::Down.beside(e, at),
            Side::Left => Side::Up.beside(e, at),
            Side::Up | Side::Down => None,
        })
    }

    /// The cell the caret goes to from the cells `range` chosen: on the left the first of them;
    /// on the other sides the one beside their first row or column, or, where the table ends
    /// there, the first of them above and the last of them on the right and below.
    fn leaving<'a>(self, e: &'a ElementGeometry, range: &CellRange) -> Option<&'a CellFrame> {
        let first = (range.rows.start, range.columns.start);
        let last = (
            range.rows.end.checked_sub(1)?,
            range.columns.end.checked_sub(1)?,
        );
        let (from, end) = match self {
            Side::Left => return e.cell_over(first),
            Side::Up => (first, first),
            Side::Right => ((first.0, last.1), last),
            Side::Down => ((last.0, first.1), last),
        };
        self.beside(e, from).or_else(|| e.cell_over(end))
    }
}

impl EditState {
    /// Puts the caret into the cell `cell` of the table `table` at `entry`, where its words may
    /// be edited.
    pub(super) fn enter_cell(
        &mut self,
        slide: &dyn Answers,
        table: &NodeKey,
        cell: (usize, usize),
        entry: Entry,
    ) -> Vec<Intent> {
        let Some(body) = slide
            .body(table, Some(cell))
            .filter(|_| writable(slide, table))
        else {
            return Vec::new();
        };
        let (start, end) = (body.body().start(), body.body().end());
        let pos = match entry {
            Entry::Start => start,
            Entry::End | Entry::All => end,
            Entry::First(along) => along_line(&body, start, along),
            Entry::Last(along) => along_line(&body, end, along),
        };
        let mut words = Words::at(table.clone(), Some(cell), pos);
        if matches!(entry, Entry::All) {
            words.anchor = start;
        }
        let mut out = self.composed();
        out.push(Intent::Text(Some(words.editing())));
        self.cells = None;
        self.editing = Some(words);
        out
    }

    /// What a key does in a table whose cells are chosen; none for one they leave to the element
    /// selected.
    ///
    /// Escape selects the table alone. ⇧ with an arrow key takes them on to the cell after the
    /// one they reach, ⌘A to the whole table. →, ↑ and ↓ alone go to the cell beside them, ← and
    /// Tab into the first of them, the words there selected. Enter empties the first of them and
    /// puts the caret in it.
    pub(in crate::edit) fn cells_key(
        &mut self,
        event: &Event,
        slide: &dyn Answers,
    ) -> Option<Vec<Intent>> {
        let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            return None;
        };
        let chosen = self.cells_chosen()?.clone();
        let e = slide.element(&chosen.table)?;
        let first = (chosen.range.rows.start, chosen.range.columns.start);
        if let Some(side) = Side::of(*key).filter(|_| plain_or_shift(*modifiers)) {
            if !modifiers.shift {
                let to = side.leaving(e, &chosen.range)?;
                let to = (to.row, to.column);
                return Some(self.enter_cell(slide, &chosen.table, to, Entry::All));
            }
            let further = side.further(e, chosen.to).and_then(|next| {
                Cells::between(&chosen.table, e, chosen.from, (next.row, next.column))
            });
            return Some(further.map_or_else(Vec::new, |cells| self.choose(cells)));
        }
        match key {
            Key::Escape => {
                self.cells = None;
                self.drag = None;
                Some(vec![Intent::Cells(None)])
            }
            Key::A if modifiers.command => {
                let all = all_of(&chosen.table, e);
                Some(all.map_or_else(Vec::new, |cells| self.choose(cells)))
            }
            Key::Tab if plain_or_shift(*modifiers) => {
                Some(self.enter_cell(slide, &chosen.table, first, Entry::All))
            }
            Key::Enter => {
                let mut out = self.enter_cell(slide, &chosen.table, first, Entry::All);
                out.extend(self.in_words(&pressed(Key::Delete), slide));
                Some(out)
            }
            _ => None,
        }
    }

    /// What a key does in the words of a table's cell that takes it out of them; none for one
    /// that is the words' own.
    ///
    /// Tab and ⇧Tab go to the next and the previous cell, and Tab in the last one asks for a row
    /// after it. An arrow key at the end of the words on its side goes into the cell after them,
    /// with ⇧ chooses the two cells. ⌘A chooses every cell.
    pub(in crate::edit) fn cell_key(
        &mut self,
        event: &Event,
        slide: &dyn Answers,
    ) -> Option<Vec<Intent>> {
        let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            return None;
        };
        let words = self.editing.as_ref()?;
        let (table, cell) = (words.key.clone(), words.cell?);
        let e = slide.element(&table)?;
        if *key == Key::Tab && plain_or_shift(*modifiers) {
            return Some(self.next_cell(slide, &table, cell, !modifiers.shift));
        }
        if *key == Key::A && modifiers.command {
            return all_of(&table, e).map(|cells| self.choose(cells));
        }
        let side = Side::of(*key).filter(|_| plain_or_shift(*modifiers))?;
        let body = slide.body(&table, Some(cell))?;
        let stays = !words.moves(*key, *modifiers, &body);
        if !stays || !(modifiers.shift || words.selection().is_empty()) {
            return None;
        }
        if modifiers.shift {
            let next = side.further(e, cell)?;
            let cells = Cells::between(&table, e, cell, (next.row, next.column))?;
            return Some(self.choose(cells));
        }
        // At the table's ends the caret stays, where other words take it to their start.
        let Some(next) = side.after(e, cell) else {
            return Some(Vec::new());
        };
        let caret = body
            .caret(words.cursor.pos)
            .and_then(|c| across(e, cell, next, middle(c.from, c.to)));
        let entry = match (side, caret) {
            (Side::Left, _) | (Side::Up, None) => Entry::End,
            (Side::Right, _) | (Side::Down, None) => Entry::Start,
            (Side::Up, Some(caret)) => Entry::Last(caret),
            (Side::Down, Some(caret)) => Entry::First(caret),
        };
        Some(self.enter_cell(slide, &table, (next.row, next.column), entry))
    }

    /// Puts the caret into the cell after the one at `cell`, or before it, its words selected;
    /// after the table's last cell a row is asked for, and before its first one nothing is done.
    fn next_cell(
        &mut self,
        slide: &dyn Answers,
        table: &NodeKey,
        cell: (usize, usize),
        after: bool,
    ) -> Vec<Intent> {
        let Some(e) = slide.element(table) else {
            return Vec::new();
        };
        match in_order(e, cell, after) {
            Some(next) => {
                let to = (next.row, next.column);
                self.enter_cell(slide, table, to, Entry::All)
            }
            None if after && e.cell_over(cell).is_some() && writable(slide, table) => {
                let mut out = self.composed();
                out.push(Intent::AddRow {
                    table: table.clone(),
                    below: cell,
                });
                out
            }
            None => Vec::new(),
        }
    }
}

/// The cell of the table `e` after the one over `at`, or before it, row by row; none at its ends.
fn in_order(e: &ElementGeometry, at: (usize, usize), after: bool) -> Option<&CellFrame> {
    let i = e.cells.iter().position(|c| c.range().holds(at))?;
    let to = if after { i + 1 } else { i.checked_sub(1)? };
    e.cells.get(to)
}

/// The page point as far along the cell `to` of the table `e` as `by` stands along the one over
/// `from`.
fn across(e: &ElementGeometry, from: (usize, usize), to: &CellFrame, by: Point) -> Option<Point> {
    let was = e.cell_over(from)?.rect;
    let local = e.to_box(by)?;
    let moved = Point::new(local.x + to.rect.x - was.x, local.y);
    Some(e.box_to_page().apply(moved))
}

/// The place on the line of `at` in `body` as far along it as the page point `by` stands.
fn along_line(body: &Placed<'_>, at: TextPos, by: Point) -> TextPos {
    let Some(caret) = body.caret(at) else {
        return at;
    };
    let on = middle(caret.from, caret.to);
    // A caret lying across the page stands in words set down it.
    let down = (caret.to.x - caret.from.x).abs() > (caret.to.y - caret.from.y).abs();
    body.hit(match down {
        true => Point::new(on.x, by.y),
        false => Point::new(by.x, on.y),
    })
}

fn middle(a: Point, b: Point) -> Point {
    Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

/// A press of `key` with no modifier.
fn pressed(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// Whether no modifier is held but ⇧.
fn plain_or_shift(modifiers: Modifiers) -> bool {
    !modifiers.alt && !modifiers.ctrl && !modifiers.command && !modifiers.mac_cmd
}
