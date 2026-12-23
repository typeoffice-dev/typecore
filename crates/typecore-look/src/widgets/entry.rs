//! The text entry: the words of a text field without its box. It is the one place of both
//! apps that makes an egui text edit, so an input method's composition follows the canvas's
//! rules wherever a person types (`field_compose`): the owner's value changes only when a
//! composition is committed. [`TextField`](super::TextField) draws its box around one; a source
//! view places one over the rows it shows and lays its text out itself
//! ([`TextEntry::laid_out_by`]).

use std::sync::Arc;

use egui::text::{CCursor, CCursorRange};
use egui::{
    Align2, Context, CursorIcon, Event, FontId, Frame, Galley, Id, Key, Margin, Pos2, Rect,
    Response, TextBuffer, TextEdit, Ui, UiBuilder, vec2,
};

use super::field_compose::FieldComposition;
use crate::palette::colors;

/// How a source view lays out the text of its entry: the text and the width to wrap at.
pub type EntryLayouter<'a> = &'a mut dyn FnMut(&Ui, &dyn TextBuffer, f32) -> Arc<Galley>;

/// The words of a text field: `value` edited in place `id`, drawn in `font`.
pub struct TextEntry<'a> {
    id: Id,
    value: &'a str,
    font: FontId,
    rows: usize,
    masked: bool,
    enabled: bool,
    fill_height: bool,
    sends: bool,
    layouter: Option<EntryLayouter<'a>>,
}

/// What a text entry answers for one frame.
pub struct Entered {
    /// The entry's response, with the text cursor over it.
    pub response: Response,
    /// The value as the frame left it: `value` given, or what the person made of it. A
    /// composing text is no part of it.
    pub value: String,
    /// Whether a composition stood when the frame started: an empty field's hint gives way
    /// to it as it does to a value.
    pub composing: bool,
    /// Whether a composition stands as the frame ends: the cursor then counts the composing
    /// text too.
    pub composes: bool,
    /// The text as it is laid out, and where it stands on the screen.
    pub galley: Arc<Galley>,
    pub galley_pos: Pos2,
    /// Whether Return was pressed in an entry that sends what it holds ([`TextEntry::sends`]).
    pub returned: bool,
    /// The selection, in characters of the text shown: where it was started and where the
    /// caret is.
    pub cursor: Option<(usize, usize)>,
}

impl<'a> TextEntry<'a> {
    /// An entry of one line.
    #[must_use]
    pub fn new(id: Id, value: &'a str, font: FontId) -> Self {
        TextEntry {
            id,
            value,
            font,
            rows: 1,
            masked: false,
            enabled: true,
            fill_height: false,
            sends: false,
            layouter: None,
        }
    }

    /// An entry of `rows` lines (at least one) that wraps its words and takes Return as a new
    /// line; of one line for `rows` of 1.
    #[must_use]
    pub fn multiline(mut self, rows: usize) -> Self {
        self.rows = rows.max(1);
        self
    }

    /// Masks what is typed, as a password field does.
    #[must_use]
    pub fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    /// Whether the words can be edited.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Fills the height of the place it is drawn in, its one line in the middle.
    #[must_use]
    pub fn fill_height(mut self, fill: bool) -> Self {
        self.fill_height = fill;
        self
    }

    /// The entry of a message: Return is answered ([`Entered::returned`]) and writes nothing,
    /// and ⇧Return is the new line of one that has several. A composition that stands is
    /// committed by the Return that sends it, as every Return commits one.
    #[must_use]
    pub fn sends(mut self) -> Self {
        self.sends = true;
        self
    }

    /// The form a source view takes: lines that are not wrapped, laid out by `layouter`, where
    /// Return is a new line and Tab writes a tab and keeps the keyboard.
    #[must_use]
    pub fn laid_out_by(mut self, layouter: EntryLayouter<'a>) -> Self {
        self.layouter = Some(layouter);
        self
    }

    /// The selection of the entry `id` as it stood after the last frame, in characters: where
    /// it was started and where the caret is.
    #[must_use]
    pub fn cursor(ctx: &Context, id: Id) -> Option<(usize, usize)> {
        let range = TextEdit::load_state(ctx, id)?.cursor.char_range()?;
        Some((range.secondary.index.into(), range.primary.index.into()))
    }

    /// Sets the selection of the entry `id` for its next frame: from `anchor` to the caret at
    /// `head`, in characters; none takes the caret away. `keep_column` leaves the column a
    /// caret moved up and down returns to as it stands: the same caret, counted from another
    /// start.
    pub fn set_cursor(ctx: &Context, id: Id, cursor: Option<(usize, usize)>, keep_column: bool) {
        let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
        let column = state
            .cursor
            .char_range()
            .filter(|_| keep_column)
            .and_then(|r| r.h_pos);
        state
            .cursor
            .set_char_range(cursor.map(|(anchor, head)| CCursorRange {
                primary: CCursor::new(head),
                secondary: CCursor::new(anchor),
                h_pos: column,
            }));
        TextEdit::store_state(ctx, id, state);
    }

    /// Drops the steps the entry `id` keeps of its own for undo: an owner that takes steps
    /// back itself (a document's history) leaves the entry none to take back.
    pub fn forget_steps(ctx: &Context, id: Id) {
        if let Some(mut state) = TextEdit::load_state(ctx, id) {
            state.clear_undoer();
            TextEdit::store_state(ctx, id, state);
        }
    }

    /// Draws the entry in `rect`.
    pub fn show(self, ui: &mut Ui, rect: Rect) -> Entered {
        let TextEntry {
            id,
            value,
            font,
            rows,
            masked,
            enabled,
            fill_height,
            sends,
            layouter,
        } = self;
        let source = layouter.is_some();
        let multiline = rows > 1 || source;
        let mut composing = FieldComposition::load(ui, id);
        composing.before(ui, id, rect, value);
        let returned = sends && take_return(ui, id);
        let composed = composing.composing();
        let edit = match multiline {
            true => TextEdit::multiline(composing.shown()).desired_rows(rows),
            false => TextEdit::singleline(composing.shown()),
        };
        let edit = edit
            .id(id)
            .password(masked)
            .frame(Frame::NONE)
            .font(font)
            .text_color(colors(ui).ink)
            .margin(Margin::ZERO)
            .align(match multiline {
                true => Align2::LEFT_TOP,
                false => Align2::LEFT_CENTER,
            });
        let edit = match layouter {
            // A source view's lines are as wide as their text.
            Some(layouter) => edit
                .desired_width(f32::INFINITY)
                .lock_focus(true)
                .layouter(layouter),
            None => edit.desired_width(rect.width()),
        };
        // A one-line entry in a box its place sets fills the box, so its text stands in the
        // box's middle.
        let edit = match (multiline, fill_height) {
            (false, true) => edit.min_size(vec2(0.0, rect.height())),
            _ => edit,
        };
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
        let output = child.add_enabled_ui(enabled, |ui| edit.show(ui)).inner;
        let response = output.response.response.on_hover_cursor(CursorIcon::Text);
        let focused = response.has_focus();
        let value = composing.after(ui, id, focused, output.cursor_range);
        // The input method reads the text around the cursor of the entry that has the
        // keyboard; what a masked entry holds is shown to nothing.
        if focused && !masked {
            composing.caret_text(output.cursor_range).publish(ui.ctx());
        }
        let composes = composing.composing();
        composing.store(ui, id);
        Entered {
            response,
            value,
            composing: composed,
            composes,
            galley: output.galley,
            galley_pos: output.galley_pos,
            returned,
            cursor: output
                .cursor_range
                .map(|r| (r.secondary.index.into(), r.primary.index.into())),
        }
    }
}

/// Takes Return out of the frame while the entry `id` has the keyboard, and answers whether it
/// was pressed. ⇧Return stays.
fn take_return(ui: &Ui, id: Id) -> bool {
    if !ui.memory(|m| m.has_focus(id)) {
        return false;
    }
    ui.input_mut(|i| {
        let events = i.events.len();
        i.events.retain(|event| {
            let Event::Key {
                key: Key::Enter,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            !modifiers.is_none()
        });
        i.events.len() < events
    })
}
