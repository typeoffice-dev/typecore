//! A dialog's outline: rows at a top level, some of them groups whose rows open under them, as
//! PowerPoint 16.114's 「하이퍼링크 삽입」 lists 「이 문서」 (viewer.md 「대화상자 치수」 개요).
//!
//! The outline takes plain values and answers what the user did; the caller keeps which groups
//! are open and which row is chosen. Only the rows in view are laid out and drawn, so a group of
//! 2000 rows costs a frame what one screen of them costs.

use egui::accesskit::Role;
use egui::{
    EventFilter, Id, Key, Modifiers, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    Vec2, WidgetInfo, pos2, vec2,
};
use typecore_l10n::ScreenText;

use super::list_option::paint_name;
use crate::Look;
use crate::icons::{Icon, IconSize};
use crate::palette::colors;
use crate::tokens::LINE_WIDTH;
use crate::tokens::dialog::{
    OUTLINE_DISCLOSURE_AT, OUTLINE_DISCLOSURE_HEIGHT, OUTLINE_DISCLOSURE_WIDTH, OUTLINE_INDENT,
    OUTLINE_TEXT_AT, TABLE_ROW,
};

/// One row at an outline's top level: a row of its own, or a group whose rows are the
/// document's own words (a slide's title, a show's name), shown as written. A group with no rows
/// has no disclosure.
#[derive(Clone, Copy, Debug)]
pub struct OutlineEntry<'a> {
    /// Its name, the app's words.
    pub name: &'a ScreenText,
    /// The group's rows, the document's own words; `None` for a row of its own.
    pub rows: Option<&'a [&'a str]>,
}

/// A row of an outline: a top row, or the row at this place in the group at a top place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OutlinePlace {
    Top(usize),
    In(usize, usize),
}

/// What the user did with an outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutlineAnswer {
    /// Chose this row: a press on it, or the arrow keys.
    Chose(OutlinePlace),
    /// Opened (`true`) or closed the group at this top place: a press on its disclosure, or the
    /// right and left arrow keys.
    Opened(usize, bool),
}

/// An outline `width` by `height`, named `name`, listing `entries`; `open` says which top
/// places' groups are open and `chosen` which row is chosen. A row hidden in a closed group
/// stays chosen and no row shows chosen, as PowerPoint keeps it.
#[derive(Debug)]
pub struct Outline<'a> {
    look: &'a Look,
    id: Id,
    name: &'a ScreenText,
    entries: &'a [OutlineEntry<'a>],
    open: &'a [bool],
    chosen: Option<OutlinePlace>,
    size: Vec2,
}

impl<'a> Outline<'a> {
    #[must_use]
    pub fn new(
        look: &'a Look,
        id: Id,
        name: &'a ScreenText,
        entries: &'a [OutlineEntry<'a>],
        size: Vec2,
    ) -> Self {
        Outline {
            look,
            id,
            name,
            entries,
            open: &[],
            chosen: None,
            size,
        }
    }

    /// The groups open, by top place; a place past the slice is closed.
    #[must_use]
    pub fn open(mut self, open: &'a [bool]) -> Self {
        self.open = open;
        self
    }

    /// The row chosen.
    #[must_use]
    pub fn chosen(mut self, chosen: Option<OutlinePlace>) -> Self {
        self.chosen = chosen;
        self
    }

    fn is_open(&self, top: usize) -> bool {
        self.open.get(top).copied().unwrap_or(false)
    }

    /// The rows the group at `top` shows: its rows when open, none when closed.
    fn shown(&self, top: usize) -> usize {
        match (self.entries[top].rows, self.is_open(top)) {
            (Some(rows), true) => rows.len(),
            _ => 0,
        }
    }

    /// The rows in view, open groups' rows among them.
    fn count(&self) -> usize {
        (0..self.entries.len()).map(|top| 1 + self.shown(top)).sum()
    }

    /// The row at line `line` of the outline as shown.
    fn place_at(&self, line: usize) -> Option<OutlinePlace> {
        let mut at = 0;
        for top in 0..self.entries.len() {
            if line == at {
                return Some(OutlinePlace::Top(top));
            }
            let shown = self.shown(top);
            if line <= at + shown {
                return Some(OutlinePlace::In(top, line - at - 1));
            }
            at += 1 + shown;
        }
        None
    }

    /// The line `place` stands at as shown; none while its group is closed.
    fn line_of(&self, place: OutlinePlace) -> Option<usize> {
        let top = match place {
            OutlinePlace::Top(top) | OutlinePlace::In(top, _) => top,
        };
        let before: usize = (0..top.min(self.entries.len()))
            .map(|t| 1 + self.shown(t))
            .sum();
        match place {
            OutlinePlace::Top(_) => Some(before),
            OutlinePlace::In(_, i) => (i < self.shown(top)).then_some(before + 1 + i),
        }
    }

    /// What the arrow keys pressed in the focused outline ask: up and down choose the row before
    /// and after the chosen one; right opens a closed group; left closes an open group, and on a
    /// group's row chooses the group (PowerPoint 16.114, measured; space does nothing).
    fn keys(&self, ui: &Ui) -> Option<OutlineAnswer> {
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let count = self.count();
        let line = self.chosen.and_then(|c| self.line_of(c));
        if pressed(Key::ArrowDown) {
            let next = line.map_or(0, |l| (l + 1).min(count.saturating_sub(1)));
            return self.place_at(next).map(OutlineAnswer::Chose);
        }
        if pressed(Key::ArrowUp) {
            let next = line.map_or(0, |l| l.saturating_sub(1));
            return self.place_at(next).map(OutlineAnswer::Chose);
        }
        let chosen = self.chosen?;
        if pressed(Key::ArrowRight) {
            return match chosen {
                OutlinePlace::Top(top) if self.has_rows(top) && !self.is_open(top) => {
                    Some(OutlineAnswer::Opened(top, true))
                }
                _ => None,
            };
        }
        if pressed(Key::ArrowLeft) {
            return match chosen {
                OutlinePlace::In(top, _) => Some(OutlineAnswer::Chose(OutlinePlace::Top(top))),
                OutlinePlace::Top(top) if self.is_open(top) => {
                    Some(OutlineAnswer::Opened(top, false))
                }
                OutlinePlace::Top(_) => None,
            };
        }
        None
    }

    fn has_rows(&self, top: usize) -> bool {
        self.entries[top].rows.is_some_and(|rows| !rows.is_empty())
    }

    /// Draws the outline; answers what the user did this frame.
    pub fn show(self, ui: &mut Ui) -> Option<OutlineAnswer> {
        let (frame, background) = ui.allocate_exact_size(self.size, Sense::click());
        let list = background.id;
        // The focused outline keeps the arrow keys: they move its choice, not the focus.
        let arrows = EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..EventFilter::default()
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(list, arrows));
        let focused = ui.memory(|m| m.has_focus(list));
        let mut answer = match focused {
            true => self.keys(ui),
            false => None,
        };
        // A row the keys chose is scrolled into view.
        let scroll_to = match answer {
            Some(OutlineAnswer::Chose(place)) => self.line_of(place),
            _ => None,
        };
        let offset_id = self.id.with("offset");
        let offset: f32 = ui.data(|d| d.get_temp(offset_id)).unwrap_or(0.0);
        let mut scroll = ScrollArea::vertical()
            .id_salt(self.id.with("rows"))
            .max_height(self.size.y - 2.0 * LINE_WIDTH)
            .auto_shrink(false);
        if let Some(line) = scroll_to {
            let top = line as f32 * TABLE_ROW;
            let room = self.size.y - 2.0 * LINE_WIDTH;
            let wanted = match (top < offset, top + TABLE_ROW > offset + room) {
                (true, _) => Some(top),
                (false, true) => Some(top + TABLE_ROW - room),
                (false, false) => None,
            };
            if let Some(wanted) = wanted {
                scroll = scroll.vertical_scroll_offset(wanted);
            }
        }
        // The outline's box: the panel's ground inside a line, its rows inside the line.
        let p = colors(ui);
        ui.painter().rect(
            frame,
            0.0,
            p.panel,
            Stroke::new(LINE_WIDTH, p.line),
            StrokeKind::Inside,
        );
        let inside = frame.shrink(LINE_WIDTH);
        let output = ui
            .scope_builder(UiBuilder::new().max_rect(inside), |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                scroll.show_rows(ui, TABLE_ROW, self.count(), |ui, lines| {
                    let mut said = None;
                    for line in lines {
                        if let Some(place) = self.place_at(line)
                            && let Some(a) = self.row(ui, place, list)
                        {
                            said = Some(a);
                        }
                    }
                    said
                })
            })
            .inner;
        ui.data_mut(|d| d.insert_temp(offset_id, output.state.clamped_offset().y));
        if output.inner.is_some() {
            answer = output.inner;
        }
        let name = self.name.as_str().to_owned();
        background.widget_info(move || WidgetInfo::labeled(Role::Tree, true, name.clone()));
        answer
    }

    /// Draws the row at `place`; answers a press on it or on its disclosure. A press gives the
    /// outline `list` the keyboard.
    fn row(&self, ui: &mut Ui, place: OutlinePlace, list: Id) -> Option<OutlineAnswer> {
        let width = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(vec2(width, TABLE_ROW), Sense::click());
        let (level, text, top) = match place {
            OutlinePlace::Top(top) => (0_u8, self.entries[top].name.as_str(), top),
            OutlinePlace::In(top, i) => (
                1,
                self.entries[top]
                    .rows
                    .and_then(|rows| rows.get(i).copied())
                    .unwrap_or(""),
                top,
            ),
        };
        let p = colors(ui);
        let on = self.chosen == Some(place);
        let paint = match (on, response.hovered()) {
            (true, _) => (Some(p.accent), p.on_accent),
            (false, true) => (Some(p.hover), p.ink),
            (false, false) => (None, p.ink),
        };
        let left = rect.left() + OUTLINE_TEXT_AT + OUTLINE_INDENT * f32::from(level);
        paint_name(ui, &response, rect, left, text, paint);
        let mut answer = None;
        let group = level == 0 && self.has_rows(top);
        if group {
            let open = self.is_open(top);
            let at = pos2(
                rect.left() + OUTLINE_DISCLOSURE_AT,
                rect.center().y - OUTLINE_DISCLOSURE_HEIGHT / 2.0,
            );
            let disclosure = Rect::from_min_size(
                at,
                vec2(OUTLINE_DISCLOSURE_WIDTH, OUTLINE_DISCLOSURE_HEIGHT),
            );
            let toggle = ui.interact(disclosure, response.id.with("disclosure"), Sense::click());
            let side = f32::from(IconSize::S12.points());
            let chevron = match open {
                true => Icon::ChevronDown,
                false => Icon::ChevronRight,
            };
            self.look.paint_icon(
                ui,
                chevron,
                IconSize::S12,
                disclosure.center() - Vec2::splat(side / 2.0),
                paint.1,
                true,
            );
            let named = text.to_owned();
            toggle.widget_info(move || {
                WidgetInfo::labeled(Role::DisclosureTriangle, true, named.clone())
            });
            ui.ctx()
                .accesskit_node_builder(toggle.id, |node| node.set_expanded(open));
            if toggle.clicked() {
                answer = Some(OutlineAnswer::Opened(top, !open));
            }
        }
        let read = text.to_owned();
        response.widget_info(move || WidgetInfo::selected(Role::TreeItem, true, on, &read));
        let open = self.is_open(top);
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_level(usize::from(level) + 1);
            if group {
                node.set_expanded(open);
            }
        });
        // A press on the row chooses it, a second press too: a double press neither opens a
        // group nor confirms the dialog (PowerPoint 16.114, measured).
        if answer.is_none() && response.clicked() {
            ui.memory_mut(|m| m.request_focus(list));
            answer = Some(OutlineAnswer::Chose(place));
        }
        answer
    }
}

/// Moves `open` and `chosen` as `answer` asks: what a caller that keeps the outline's state in
/// these two applies.
pub fn apply_outline(
    answer: OutlineAnswer,
    open: &mut Vec<bool>,
    chosen: &mut Option<OutlinePlace>,
) {
    match answer {
        OutlineAnswer::Chose(place) => *chosen = Some(place),
        OutlineAnswer::Opened(top, yes) => {
            if open.len() <= top {
                open.resize(top + 1, false);
            }
            open[top] = yes;
        }
    }
}
