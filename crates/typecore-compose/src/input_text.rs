//! The text around the caret, handed to the system's input method by a desktop app: after each
//! frame the app tells its window what the widget that has the keyboard published
//! ([`CaretText`]), and before each frame it reads what the input method wrote over more than
//! the selection since. Built with the `window` feature, which the desktop apps turn on.
//!
//! macOS asks a window for its selection before it offers the accents of a letter key held
//! down, and names the letter the picked accent replaces as a range of the window's text; the
//! window hands the app that range beside the event that carries the accent
//! (`ImeReplacement`, measured on macOS 26). Here it becomes the event egui has for it, the
//! deletion around the caret (`ImeEvent::DeleteSurrounding`) put just before the commit or the
//! composition it belongs to, which is also what a browser's page sends: the words and the
//! text fields read one shape on every platform. Other systems ask nothing of the app, and
//! there the two calls only take what a frame published.

use std::sync::Arc;

use egui::{Context, Event, ImeEvent, RawInput};
use winit::window::Window;

use crate::CaretText;

/// The passes a text written over a range waits for the event that carries it.
const PASSES_KEPT: u8 = 3;

/// A text the input method wrote over characters around the selection: the event that carries
/// it (a commit, or the start of a composition) is given the deletion of those characters.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Replaced {
    text: String,
    commit: bool,
    before_chars: usize,
    after_chars: usize,
    /// The passes it has waited for its event.
    passes: u8,
}

/// What the app's first window tells the input method of the text being edited.
#[derive(Default)]
pub struct InputText {
    /// Whether the last frame published a text.
    published: bool,
    /// The texts written over a range whose events have not arrived.
    waiting: Vec<Replaced>,
    #[cfg(target_os = "macos")]
    window: Option<macos::Shown>,
}

impl InputText {
    /// Before a frame, from the app's `raw_input_hook`: gives each text the input method wrote
    /// over characters around the selection the deletion of those characters, just before the
    /// event that carries the text.
    pub fn before_frame(&mut self, raw_input: &mut RawInput) {
        #[cfg(target_os = "macos")]
        if let Some(window) = &self.window {
            self.waiting.extend(window.take_replaced());
        }
        place(&mut self.waiting, &mut raw_input.events);
    }

    /// After a frame drawn in `window` (eframe's `Frame::winit_window`): hands the input method
    /// the text around the caret the frame published, or none.
    pub fn after_frame(&mut self, ctx: &Context, window: Option<&Arc<Window>>) {
        let text = CaretText::take(ctx);
        // A frame that published nothing after one that did says so once; a text is handed
        // over every frame, since the window keeps its own copy current between frames.
        if text.is_none() && !std::mem::replace(&mut self.published, false) {
            return;
        }
        self.published = text.is_some();
        #[cfg(target_os = "macos")]
        {
            if self.window.is_none() {
                self.window = window.map(macos::Shown::new);
            }
            if let Some(window) = &self.window {
                window.publish(text.as_ref());
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = window;
    }
}

/// Puts the deletion each of `waiting` asks for before the event of `events` that carries its
/// text, in order; one whose event has not arrived waits for the next pass, [`PASSES_KEPT`] at
/// most.
fn place(waiting: &mut Vec<Replaced>, events: &mut Vec<Event>) {
    let mut from = 0;
    waiting.retain_mut(|replaced| {
        let carried = events.iter().skip(from).position(|event| match event {
            Event::Ime(ImeEvent::Commit(text)) => replaced.commit && *text == replaced.text,
            Event::Ime(ImeEvent::Preedit { text, .. }) => {
                !replaced.commit && *text == replaced.text
            }
            _ => false,
        });
        match carried {
            Some(n) => {
                let deletion = Event::Ime(ImeEvent::DeleteSurrounding {
                    before_chars: replaced.before_chars,
                    after_chars: replaced.after_chars,
                });
                events.insert(from + n, deletion);
                from += n + 2;
                false
            }
            None => {
                replaced.passes += 1;
                replaced.passes < PASSES_KEPT
            }
        }
    });
}

#[cfg(target_os = "macos")]
mod macos {
    use std::sync::Arc;

    use winit::platform::macos::{ImeSurroundingText, WindowExtMacOS};
    use winit::window::Window;

    use super::Replaced;
    use crate::CaretText;

    /// The window the input method asks.
    pub(super) struct Shown(Arc<Window>);

    impl Shown {
        pub(super) fn new(window: &Arc<Window>) -> Self {
            Self(Arc::clone(window))
        }

        pub(super) fn publish(&self, text: Option<&CaretText>) {
            self.0.set_ime_surrounding_text(text.and_then(surrounding));
        }

        pub(super) fn take_replaced(&self) -> impl Iterator<Item = Replaced> {
            self.0
                .take_ime_replacements()
                .into_iter()
                .map(|replacement| Replaced {
                    text: replacement.text,
                    commit: replacement.commit,
                    before_chars: replacement.before_chars,
                    after_chars: replacement.after_chars,
                    passes: 0,
                })
        }
    }

    /// `text` as the window takes it. The window refuses a text longer than it reads or a
    /// selection off a character's edge, neither of which a [`CaretText`] is: its window of the
    /// text is shorter, and its selection is cut at characters.
    pub(super) fn surrounding(text: &CaretText) -> Option<ImeSurroundingText> {
        let selected = text.selected();
        ImeSurroundingText::new(text.text(), selected.end, selected.start).ok()
    }
}

#[cfg(test)]
mod tests {
    use egui::{Event, ImeEvent};

    use super::{PASSES_KEPT, Replaced, place};

    fn replaced(text: &str, commit: bool) -> Replaced {
        Replaced {
            text: text.into(),
            commit,
            before_chars: 1,
            after_chars: 0,
            passes: 0,
        }
    }

    fn commit(text: &str) -> Event {
        Event::Ime(ImeEvent::Commit(text.into()))
    }

    fn preedit(text: &str) -> Event {
        Event::Ime(ImeEvent::Preedit {
            text: text.into(),
            active_range_chars: None,
        })
    }

    fn deletion() -> Event {
        Event::Ime(ImeEvent::DeleteSurrounding {
            before_chars: 1,
            after_chars: 0,
        })
    }

    #[test]
    fn the_deletion_stands_just_before_the_event_that_carries_the_text() {
        // The accent picked by its digit is a commit; one an arrow key walks to composes.
        let mut waiting = vec![replaced("é", true), replaced("ù", false)];
        let mut events = vec![
            Event::Text("g".into()),
            commit("é"),
            commit("é"),
            preedit("ù"),
            preedit("ú"),
        ];
        place(&mut waiting, &mut events);
        assert_eq!(
            events,
            [
                Event::Text("g".into()),
                deletion(),
                commit("é"),
                commit("é"),
                deletion(),
                preedit("ù"),
                preedit("ú"),
            ]
        );
        assert_eq!(waiting, []);
    }

    /// The longest window of text, of characters of four bytes, is one the window takes.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_longest_caret_text_is_one_the_window_takes() {
        use crate::{CHARS_AROUND, CHARS_SELECTED, CaretText};

        let long = "😀".repeat(CHARS_AROUND + CHARS_SELECTED);
        let text = CaretText::new(&long, &long, &long);
        let taken = super::macos::surrounding(&text).expect("a text the window takes");
        assert_eq!(taken.text(), text.text());
        assert_eq!(
            (taken.anchor(), taken.cursor()),
            (text.selected().start, text.selected().end)
        );
    }

    #[test]
    fn a_text_whose_event_has_not_arrived_waits_a_few_passes() {
        let mut waiting = vec![replaced("é", true)];
        // A composition of the same text is not the commit.
        let mut events = vec![preedit("é")];
        place(&mut waiting, &mut events);
        assert_eq!(events, [preedit("é")]);
        let mut events = vec![commit("é")];
        place(&mut waiting, &mut events);
        assert_eq!(events, [deletion(), commit("é")]);
        assert_eq!(waiting, []);

        let mut waiting = vec![replaced("é", true)];
        for _ in 0..PASSES_KEPT {
            place(&mut waiting, &mut Vec::new());
        }
        assert_eq!(waiting, [], "dropped once it has waited its passes");
    }
}
