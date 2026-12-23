//! The secondary press in edit mode (the one that opens a shortcut menu): it selects what the
//! menu then acts on, as PowerPoint 16.114 does (measured with its shape menu): a press on an
//! element outside the selection selects that element alone, a press on an element already
//! selected keeps the selection as it is, a press inside the words being edited keeps them edited
//! with the caret where it was, and a press on the page where no element is selects the layout
//! whose frame it lands in, or clears the selection outside every layout. A press on a member of a selected group keeps the group, which a primary press
//! would step into. It starts no drag, places no caret and changes nothing of the document: the
//! intents it hands back are view state only.

use super::{EditState, Intent, Whole, inside_element};
use crate::hit::{Answers, Target};

/// What the owner of the deck asks of edit mode outside a pointer or a key of its own, from a
/// menu row or when the keyboard is stepped onto the canvas: entering the words of the one
/// element selected with the caret at their end (「텍스트 편집」, as Enter does), those of the
/// page on a canvas in words mode, leaving the words being edited with the element kept
/// selected (「텍스트 편집 끝내기」, as Escape does), or choosing what [`Whole`] names of the
/// table worked in (「선택」). The canvas answers at its next draw, where the slide's answers are
/// at hand, a key's step through the same path as the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    EnterWords,
    LeaveWords,
    Choose(Whole),
}

impl EditState {
    /// Asks for `asked` at the next draw.
    pub fn ask(&mut self, asked: Asked) {
        self.asked = Some(asked);
    }

    /// A secondary press at the slide point `at` in edit mode; `target` is the element it landed
    /// on. Hands back the selection it makes, if it changes one.
    pub fn context_press(
        &mut self,
        slide: &dyn Answers,
        target: Option<Target>,
        at: (f64, f64),
    ) -> Vec<Intent> {
        let mut out = Vec::new();
        self.drag = None;
        if let Some(words) = &self.editing {
            if inside_element(slide, &words.key, at) {
                return out;
            }
            out.extend(self.leave_words());
        }
        let before = self.selected.clone();
        match target {
            // A press on a selected group keeps the group: the menu acts on it, not on the
            // member under the pointer a primary press would step into.
            Some(t) if self.selected.contains(&t.key) || self.selected.contains(&t.top) => {}
            Some(t) => {
                let (key, ..) = self.level(slide.boxes(), t);
                self.selected = vec![key];
            }
            None => self.selected = self.layout_under(slide, at),
        }
        if self.selected != before {
            out.insert(0, Intent::Select(self.selected.clone()));
        }
        self.queued(out)
    }
}
