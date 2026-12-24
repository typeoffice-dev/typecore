//! A layout of the page as edit mode selects it. A layout not written as a group is seen
//! through: a press on what it holds selects the element, never the layout. It is selected by a
//! press on its name tag, by a press inside its frame where no element is, and by Escape from
//! what it holds, the innermost layout first and then the one around it.
//!
//! It is selected alone. An element added to the selection takes its place, so a command reads
//! either elements or one layout.
//!
//! While it is selected a drag inside its frame, or by its name tag, moves it whole, whatever
//! element the press is on: the press selects that element once it is released where it was.

use egui::Modifiers;
use typecore_draw::NodeKey;

use super::{DRAW_CLICK, Drag, EditState, Intent, Still, movable, top_of};
use crate::hit::{Answers, Target};
use crate::place::holds;

/// Whether a pointer that went from the page point `from` to `at`, at `scale` screen points a page
/// px, is still the press it began as.
pub(super) fn is_press(from: (f64, f64), at: (f64, f64), scale: f64) -> bool {
    libm::hypot(at.0 - from.0, at.1 - from.1) * scale < DRAW_CLICK
}

impl EditState {
    /// Selects the layout `key` alone, leaving the words being edited: what a press on the mark
    /// of a layout does.
    pub fn press_layout(&mut self, key: NodeKey) -> Vec<Intent> {
        let mut out = self.leave_words();
        self.drag = None;
        self.cells = None;
        out.extend(self.select(vec![key]));
        self.queued(out)
    }

    /// A press at the page point `at` on the name tag of the layout `key`: it is selected, and a
    /// drag moves it.
    pub fn press_tag(&mut self, slide: &dyn Answers, key: NodeKey, at: (f64, f64)) -> Vec<Intent> {
        let out = self.press_layout(key);
        let keys = movable(slide, &self.selected);
        if !keys.is_empty() {
            self.drag = Some(Drag::Move {
                keys,
                from: at,
                still: Still::Nothing,
            });
        }
        out
    }

    /// The drag a press at the page point `at` on `target` starts of the layout selected: `None`
    /// where the press is outside its frame or on an element that is not in it, and for a layout
    /// that is not a person's to move.
    pub(super) fn layout_dragged(
        &self,
        slide: &dyn Answers,
        target: Option<&Target>,
        at: (f64, f64),
    ) -> Option<Drag> {
        let [key] = self.selected.as_slice() else {
            return None;
        };
        let layout = slide.layout().filter(|l| l.seen_through(key))?;
        let own = |t: &Target| layout.around(&t.key, Some(&t.top)).contains(&key);
        let inside = layout.shown_frame(key).is_some_and(|r| holds(r, at));
        if !inside || !target.is_none_or(own) {
            return None;
        }
        let keys = movable(slide, &self.selected);
        (!keys.is_empty()).then(|| Drag::Move {
            keys,
            from: at,
            still: Still::Presses(target.cloned()),
        })
    }

    /// The pointer was released at the page point `at`, as [`EditState::release_with`] reads it.
    /// A press the layout selected took to be moved by, released before it went anywhere, is made
    /// now on what is under it.
    pub fn released(
        &mut self,
        slide: &dyn Answers,
        at: (f64, f64),
        scale: f64,
        modifiers: Modifiers,
    ) -> Vec<Intent> {
        let press = match &self.drag {
            Some(Drag::Move {
                from,
                still: Still::Presses(target),
                ..
            }) if is_press(*from, at, scale) => (*from, target.clone()),
            _ => {
                let asked = self.release_with(slide, at, scale, modifiers);
                return asked.into_iter().collect();
            }
        };
        let (from, target) = press;
        self.drag = None;
        let pressed = self.pressed_on(slide, target, from, modifiers);
        let mut out = self.queued(pressed);
        out.extend(self.release_with(slide, from, scale, modifiers));
        out
    }

    /// The elements selected; none for a layout selected alone.
    pub(super) fn elements_only(&self, slide: &dyn Answers) -> Vec<NodeKey> {
        self.selected
            .iter()
            .filter(|k| !slide.seen_through(k))
            .cloned()
            .collect()
    }

    /// The layout a press at the slide point `at` selects where no element is.
    pub(super) fn layout_under(&self, slide: &dyn Answers, at: (f64, f64)) -> Vec<NodeKey> {
        slide
            .layout()
            .and_then(|l| l.layout_at(at))
            .cloned()
            .into_iter()
            .collect()
    }

    /// What Escape selects in place of the selection: the innermost layout that holds all of
    /// it; nothing where none does.
    pub(super) fn layout_above(&self, slide: &dyn Answers) -> Vec<NodeKey> {
        let boxes = slide.boxes();
        slide
            .layout()
            .and_then(|l| l.around_all(self.selected.iter().map(|k| (k, top_of(boxes, k)))))
            .cloned()
            .into_iter()
            .collect()
    }
}
