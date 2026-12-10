//! The words as the platform's input method reads and rewrites them: the text around the
//! caret it is handed, and the characters around the caret it asks to delete before the text,
//! commit or composition that stands in their place (the accent picked for a letter key held
//! down, a browser's replacement of the letter before the caret).

use egui::{Event, ImeEvent};
use typecore_compose::{CHARS_AROUND, CHARS_SELECTED, CaretText, Steps};
use typecore_text::editing::{Cursor, Placed, TextSpan};

use super::{Words, after};
use crate::edit::Intent;

impl Words {
    /// The text around the selection of the words in `body`, for the platform's input method:
    /// a window of it, so what is read does not grow with the words.
    #[must_use]
    pub fn caret_text(&self, body: &Placed<'_>) -> CaretText {
        let selected = self.selection();
        let before = TextSpan {
            start: body.surrounding(selected.start, CHARS_AROUND, 0).start,
            end: selected.start,
        };
        let within = TextSpan {
            start: selected.start,
            end: body
                .surrounding(selected.start, 0, CHARS_SELECTED)
                .end
                .min(selected.end),
        };
        let after = TextSpan {
            start: selected.end,
            end: body.surrounding(selected.end, 0, CHARS_AROUND).end,
        };
        CaretText::new(&body.text(before), &body.text(within), &body.text(after))
    }

    /// What `event` makes of `around`, the characters the input method asked to delete just
    /// before it.
    ///
    /// Typed text, or a commit with nothing composing, is written over them and over the
    /// selection as one edit and one step of the history, as a composition's commit is; text
    /// the characters already are is no edit (Escape hands back the letter an accent was being
    /// picked for). A composition that starts selects them, so it stands in their place and
    /// its commit replaces them. Anything else leaves the deletion an edit of its own.
    pub(super) fn over(
        &mut self,
        around: TextSpan,
        event: &Event,
        body: Option<&Placed<'_>>,
    ) -> Over {
        let (text, steps) = match event {
            Event::Text(text) if !text.is_empty() => {
                self.composer.typed();
                let text = self.composer.typed_text(text).to_owned();
                (text, Some(Steps::default()))
            }
            Event::Ime(ImeEvent::Commit(text))
                if !text.is_empty() && self.composition.is_none() =>
            {
                match self.composer.commit(&mut self.composition, text) {
                    // Text the input method passed through unchanged is a key's text.
                    Some(steps) => (text.clone(), (!steps.typed).then_some(steps)),
                    // The input method's own commit of a text the words already wrote.
                    None => return Over::written(self.replace(around, "", None)),
                }
            }
            Event::Ime(ImeEvent::Preedit { text, .. })
                if !text.is_empty() && self.composition.is_none() =>
            {
                let selected = self.selection();
                let range = TextSpan {
                    start: around.start.min(selected.start),
                    end: around.end.max(selected.end),
                };
                self.anchor = range.start;
                self.cursor = Cursor::from(range.end);
                self.composed_over = Some(body.map(|body| body.text(range)).unwrap_or_default());
                return Over::Composing;
            }
            _ => return Over::Apart,
        };
        if text.is_empty() {
            return Over::written(self.replace(around, "", None));
        }
        let selected = self.selection();
        let range = TextSpan {
            start: around.start.min(selected.start),
            end: around.end.max(selected.end),
        };
        if body.is_some_and(|body| body.text(range) == text) {
            self.place(after(range.start, &text), false);
            return Over::Written(None);
        }
        Over::written(self.replace(range, &text, steps))
    }

    /// The deletion the input method asked for and nothing followed in its frame, as the edit
    /// of its own it then is. The canvas asks once the frame's events are read.
    pub(crate) fn settle_around(&mut self) -> Option<Intent> {
        let around = self.around.take()?;
        Some(self.replace(around, "", None))
    }
}

/// What the event after an input method's ask to delete characters around the caret makes of
/// them ([`Words::over`]).
pub(super) enum Over {
    /// The event is spent: its text stands in their place (the edit, when there is one).
    Written(Option<Box<Intent>>),
    /// A composition starts in their place; the event is read as the composition's.
    Composing,
    /// The event has nothing to do with them: they are deleted, then the event is read.
    Apart,
}

impl Over {
    /// The event is spent on the edit `intent`.
    pub(super) fn written(intent: Intent) -> Self {
        Over::Written(Some(Box::new(intent)))
    }
}
