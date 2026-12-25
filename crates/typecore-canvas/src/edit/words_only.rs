//! Words mode ([`crate::Mode::Words`]): edit mode's words alone, for a page that shows one
//! body of words to type into and no element to arrange. A press on an element that draws a
//! body, its characters or the empty body an element with no words takes a caret in, enters
//! its words with the caret there; since nothing is arranged, a press anywhere inside a shape
//! that paints no inside (an empty body) lands on it (a shape stating no words, at the start of the body its
//! first letter starts); a press inside the words being edited places the caret
//! (⇧ extends the selection) and a drag selects; a press anywhere else leaves them. Inside
//! words every event is the words' ([`Words`]), as in edit mode, and Escape leaves them.
//! Nothing is selected, moved, resized, turned, copied or deleted as an element: the only
//! intents handed back are [`Intent::Replace`] and [`Intent::Text`].

use egui::{Event, Modifiers};
use typecore_draw::NodeKey;
use typecore_model::element::ElementKind;
use typecore_text::editing::{Placed, TextPos};

use super::{Drag, EditState, Intent, Trigger, Words, inside_element, linked, point, writable};
use crate::hit::{Answers, Target};

impl Words {
    /// The words of the element `key` of `slide`, or of its table cell `cell`, with the caret
    /// where `at` puts it in the body they are drawn in. A shape of the page that records no
    /// words states none: its words are the empty body its first letter starts
    /// ([`Words::bare`]), as edit mode enters them ([`EditState::entered`]). `None` for an
    /// element that holds no words or may not be typed into.
    #[must_use]
    pub fn of(
        slide: &dyn Answers,
        key: NodeKey,
        cell: Option<(usize, usize)>,
        at: impl FnOnce(&Placed<'_>) -> TextPos,
    ) -> Option<Words> {
        if !writable(slide, &key) {
            return None;
        }
        if let Some(body) = slide.body(&key, cell) {
            return Some(Words::at(key, cell, at(&body)));
        }
        let element = slide.element(&key)?;
        (element.kind == ElementKind::Shape && element.own_part).then(|| {
            let mut words = Words::at(key, None, TextPos::default());
            words.bare = true;
            words
        })
    }
}

impl EditState {
    /// A primary press at the slide point `at` in words mode, with `modifiers` held; `target`
    /// is the element it landed on.
    pub fn words_press(
        &mut self,
        slide: &dyn Answers,
        target: Option<Target>,
        at: (f64, f64),
        modifiers: Modifiers,
    ) -> Vec<Intent> {
        let out = self.words_pressed(slide, target, at, modifiers);
        self.queued(out)
    }

    /// [`EditState::words_press`], every intent handed back as it is asked for.
    fn words_pressed(
        &mut self,
        slide: &dyn Answers,
        target: Option<Target>,
        at: (f64, f64),
        modifiers: Modifiers,
    ) -> Vec<Intent> {
        let mut out = Vec::new();
        self.drag = None;
        if let Some(words) = &mut self.editing
            && inside_element(slide, &words.key, at)
        {
            // Another cell of the table being edited takes the caret.
            let cell = match &target {
                Some(t) if t.key == words.key && t.cell.is_some() => t.cell,
                _ => words.cell,
            };
            if let Some(body) = slide.body(&words.key, cell) {
                // The words are drawn with their composition, so the place hit is a place of
                // the words once it is committed.
                let pos = body.hit(point(at));
                out.extend(words.end(Trigger::Click));
                if cell == words.cell {
                    // A click inside linked text puts the caret at its nearer edge.
                    let spans = linked::spans_of(&self.linked, &words.key, cell, Some(body.body()));
                    words.place(linked::out_of(&spans, pos, None), modifiers.shift);
                } else {
                    *words = Words::at(words.key.clone(), cell, pos);
                    out.push(Intent::Text(Some(words.editing())));
                }
                self.drag = Some(Drag::Words);
            }
            return out;
        }
        if let Some(mut words) = self.editing.take() {
            out.extend(words.end(Trigger::LeaveWords));
            out.push(Intent::Text(None));
        }
        let Some(target) = target.or_else(|| inside_shape(slide, at)) else {
            return out;
        };
        let hit = |body: &Placed<'_>| body.hit(point(at));
        let Some(words) = Words::of(slide, target.key, target.cell, hit) else {
            return out;
        };
        out.push(Intent::Text(Some(words.editing())));
        self.editing = Some(words);
        self.drag = Some(Drag::Words);
        out
    }

    /// An accessibility press on a canvas in words mode, which names no point (VoiceOver's press
    /// on the pane): the words of the page's first writable element that draws a body, or the
    /// empty body of the first shape of the page that states none, entered with the caret at
    /// their end, as a press after their last character enters them. Words being edited keep
    /// their caret.
    pub fn words_access_press(&mut self, slide: &dyn Answers) -> Vec<Intent> {
        if self.editing.is_some() {
            return Vec::new();
        }
        self.drag = None;
        let first = slide.elements().iter().find_map(|e| {
            let key = NodeKey::new(e.key.as_str()).ok()?;
            Words::of(slide, key, None, |body| body.body().end())
        });
        let Some(words) = first else {
            return Vec::new();
        };
        let out = vec![Intent::Text(Some(words.editing()))];
        self.editing = Some(words);
        self.queued(out)
    }

    /// One event while a canvas in words mode has the keyboard: inside words it is the words'
    /// ([`EditState::event`]); outside them no key acts, since there is no element to act on.
    pub fn words_event(
        &mut self,
        event: &Event,
        slide: &dyn Answers,
        holds_text: impl Fn(&NodeKey) -> bool,
    ) -> Vec<Intent> {
        if self.editing.is_none() {
            return Vec::new();
        }
        self.event(event, slide, holds_text)
    }
}

/// The topmost shape of the page's own tree whose box holds the page point `at`: what a press
/// in words mode lands on where the hit rule finds no painted inside, line or words, such as
/// an empty body.
fn inside_shape(slide: &dyn Answers, at: (f64, f64)) -> Option<Target> {
    slide.elements().iter().rev().find_map(|e| {
        let key = NodeKey::new(e.key.as_str()).ok()?;
        let inside = e.own_part && e.kind == ElementKind::Shape && inside_element(slide, &key, at);
        inside.then_some(Target {
            key,
            top: NodeKey::new(e.top.as_str()).ok()?,
            glyph: false,
            cell: None,
        })
    })
}
