//! The text around the caret, as the widget that has the keyboard shows it to the platform's
//! input method each frame: the canvas's words and the look's text field publish it the same
//! way, and the app's shell hands it to the platform (macOS asks a text client for its
//! selection before it offers the accents of a letter key held down, and names what an accent
//! replaces as a range of that text). It is a window of the text, not the text: what is
//! published does not grow with the words being edited.

use std::ops::Range;

use egui::{Context, Id};

/// The characters kept on each side of the selection.
pub const CHARS_AROUND: usize = 128;
/// The characters of the selection that are kept, from its start.
pub const CHARS_SELECTED: usize = 512;

/// The text around the caret and what is selected in it, without the text an input method is
/// composing: the selection is what a composition stands over.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaretText {
    text: String,
    selected: Range<usize>,
}

impl CaretText {
    /// The window of `before`, `selected` and `after`, the texts before the selection, in it
    /// and after it: the last [`CHARS_AROUND`] characters of `before`, the first
    /// [`CHARS_SELECTED`] of `selected` and the first [`CHARS_AROUND`] of `after`.
    #[must_use]
    pub fn new(before: &str, selected: &str, after: &str) -> Self {
        let before = &before[tail_from(before, CHARS_AROUND)..];
        let selected = &selected[..head_to(selected, CHARS_SELECTED)];
        let after = &after[..head_to(after, CHARS_AROUND)];
        let mut text = String::with_capacity(before.len() + selected.len() + after.len());
        text.push_str(before);
        text.push_str(selected);
        text.push_str(after);
        Self {
            text,
            selected: before.len()..before.len() + selected.len(),
        }
    }

    /// The window of `text` around the characters `selected` of it.
    #[must_use]
    pub fn of_chars(text: &str, selected: Range<usize>) -> Self {
        let start = byte_of(text, selected.start);
        let end = start + byte_of(&text[start..], selected.end.saturating_sub(selected.start));
        Self::new(&text[..start], &text[start..end], &text[end..])
    }

    /// The text of the window.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The selection, in bytes of [`CaretText::text`]; empty at the caret for none.
    #[must_use]
    pub fn selected(&self) -> Range<usize> {
        self.selected.clone()
    }

    /// Shows it to the input method of the window being drawn, for this frame. The widget that
    /// has the keyboard publishes it every frame it edits text; a frame nothing is published
    /// in shows the input method no text.
    pub fn publish(self, ctx: &Context) {
        let window = Id::unique(("typecore-compose caret text", ctx.viewport_id()));
        ctx.data_mut(|d| d.insert_temp(window, self));
    }

    /// What the frame just drawn in this window published, once: the app takes it after each
    /// frame of the window.
    #[must_use]
    pub fn take(ctx: &Context) -> Option<Self> {
        let window = Id::unique(("typecore-compose caret text", ctx.viewport_id()));
        ctx.data_mut(|d| d.remove_temp::<Self>(window))
    }
}

/// The byte offset of character `n` of `text`, or its end.
fn byte_of(text: &str, n: usize) -> usize {
    text.char_indices().nth(n).map_or(text.len(), |(i, _)| i)
}

/// The byte offset the first `chars` characters of `text` end at.
fn head_to(text: &str, chars: usize) -> usize {
    byte_of(text, chars)
}

/// The byte offset the last `chars` characters of `text` start at.
fn tail_from(text: &str, chars: usize) -> usize {
    match chars {
        0 => text.len(),
        _ => text
            .char_indices()
            .rev()
            .nth(chars - 1)
            .map_or(0, |(i, _)| i),
    }
}

#[cfg(test)]
mod tests {
    use super::{CHARS_AROUND, CHARS_SELECTED, CaretText};

    #[test]
    fn the_selection_is_given_in_bytes_of_the_window() {
        let around = CaretText::of_chars("가나e", 3..3);
        assert_eq!((around.text(), around.selected()), ("가나e", 7..7));
        let around = CaretText::of_chars("가나e", 1..2);
        assert_eq!(around.selected(), 3..6);
        // A selection past the end is the end.
        assert_eq!(CaretText::of_chars("ab", 5..9).selected(), 2..2);
    }

    #[test]
    fn the_window_does_not_grow_with_the_text() {
        let long = "가".repeat(10_000);
        let around = CaretText::new(&long, &long, &long);
        assert_eq!(
            around.text().chars().count(),
            2 * CHARS_AROUND + CHARS_SELECTED
        );
        let start = CHARS_AROUND * 3;
        assert_eq!(around.selected(), start..start + CHARS_SELECTED * 3);
        let around = CaretText::of_chars(&long, 9_000..9_000);
        assert_eq!(around.text().chars().count(), 2 * CHARS_AROUND);
        assert_eq!(around.selected(), start..start);
    }

    #[test]
    fn what_is_published_is_taken_once() {
        let ctx = egui::Context::default();
        assert_eq!(CaretText::take(&ctx), None);
        CaretText::of_chars("ge", 2..2).publish(&ctx);
        assert_eq!(CaretText::take(&ctx), Some(CaretText::of_chars("ge", 2..2)));
        assert_eq!(CaretText::take(&ctx), None);
    }
}
