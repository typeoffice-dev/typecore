//! The keys of words being edited that the page's owner carries out itself
//! ([`crate::Canvas::owner_keys`]): keys that, where the caret stands, mean more than the words
//! of one element, such as ↓ on the last line of a page that another page follows, or Return
//! that makes two pages of one.
//!
//! The canvas reads a frame's keys in order and asks the owner of each where the keys before it
//! left the caret, so a key typed right after a letter is judged with that letter in the words.
//! At the first key the owner takes, the canvas settles what the words hold open (a composition
//! the key ends, a deletion the input method asked for), reads no more of what the frame typed
//! and answers the key with what was typed after it ([`OwnerKey::rest`]): the owner gives it to
//! the canvas that holds the words once it has done what the key asks.

use egui::{Event, Key, Modifiers};
use typecore_text::editing::Placed;

use crate::edit::{EditState, Intent, Words};
use crate::hit::Answers;

/// Whether a key pressed in words being edited is the owner's: the words, the body they are
/// drawn in (none for a shape's that states none yet), the key and the modifiers held.
pub type OwnerKeys<'a> = &'a dyn Fn(&Words, Option<&Placed<'_>>, Key, Modifiers) -> bool;

/// A key of the words being edited the canvas left to the page's owner.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnerKey {
    pub key: Key,
    pub modifiers: Modifiers,
    /// What the frame typed after it, in order; the canvas read none of it.
    pub rest: Vec<Event>,
}

/// What keys read without a widget ask ([`crate::Canvas::keys`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeysAsked {
    /// The edits they ask for, in order.
    pub intents: Vec<Intent>,
    /// The key left to the page's owner, which ended what was read.
    pub owner_key: Option<OwnerKey>,
}

/// What `events` typed into words: keys, text, pasted text and the input method's. The pointer's
/// events, which the canvas reads apart from the keys, and the window's own stand among them.
fn typed(events: &[Event]) -> Vec<Event> {
    let types = |event: &&Event| {
        matches!(
            event,
            Event::Key { .. } | Event::Text(_) | Event::Paste(_) | Event::Ime(_)
        )
    };
    events.iter().filter(types).cloned().collect()
}

impl EditState {
    /// The key `event` presses while words are edited, when `takes` says it is the owner's,
    /// with the edits that settle the words before it: as before any other key, a deletion the
    /// input method asked for is written and a composition the key ends is ended. `after` are
    /// the frame's events that follow it.
    pub(crate) fn owner_key(
        &mut self,
        takes: OwnerKeys<'_>,
        event: &Event,
        after: &[Event],
        slide: &dyn Answers,
    ) -> Option<(OwnerKey, Vec<Intent>)> {
        let Event::Key {
            key,
            pressed: true,
            modifiers,
            ..
        } = event
        else {
            return None;
        };
        let words = self.editing.as_mut()?;
        let body = slide.body(&words.key, words.cell);
        if !takes(words, body.as_ref(), *key, *modifiers) {
            return None;
        }
        let settled = words.settle(event);
        let owners = OwnerKey {
            key: *key,
            modifiers: *modifiers,
            rest: typed(after),
        };
        Some((owners, self.queued(settled)))
    }
}
