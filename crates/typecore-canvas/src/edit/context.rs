//! The secondary press in edit mode (the one that opens a shortcut menu): it selects what the
//! menu then acts on, as PowerPoint 16.114 does (measured with its shape menu): a press on an
//! element outside the selection selects that element alone, a press on an element already
//! selected keeps the selection as it is, a press inside the words being edited keeps them edited
//! with the caret where it was, and a press on the page where no element is selects the layout
//! whose frame it lands in, or clears the selection outside every layout. A press on a member of
//! a selected group keeps the group, which a primary press would step into. While points are
//! edited a press on the path keeps them edited and selects the vertex it lands on, and one
//! beside it leaves them and is a press as any other. It starts no drag, places no caret and
//! changes nothing of the document: the intents it hands back are view state only.

use egui::{Event, Key, Modifiers};
use typecore_draw::NodeKey;

use super::points::PointEdit;
use super::{EditState, Intent, Whole, inside_element, point};
use crate::hit::{Answers, Target};

/// What the owner of the deck asks of edit mode outside a pointer or a key of its own, from a
/// menu row, a command or when the keyboard is stepped onto the canvas. The canvas answers at its
/// next draw, where the slide's answers are at hand, a key's step through the same path as the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// Enter the words of the one element selected with all of them selected (「텍스트 편집」), as
    /// Enter does, or those of the page on a canvas in words mode.
    EnterWords,
    /// Leave the words being edited with the element kept selected (「텍스트 편집 끝내기」), as
    /// Escape does.
    LeaveWords,
    /// Choose what [`Whole`] names of the table worked in (「선택」).
    Choose(Whole),
    /// Edit the points of the one element selected (「점 편집」), or stop editing them.
    EditPoints,
    /// Make this edit of the path whose points are edited, on what the last secondary press
    /// landed on.
    Point(PointEdit),
}

impl EditState {
    /// Asks for `asked` at the next draw.
    pub fn ask(&mut self, asked: Asked) {
        self.asked = Some(asked);
    }

    /// Answers what the owner asked for ([`EditState::ask`]). `holds_text` answers whether an
    /// element draws words.
    pub fn answer(
        &mut self,
        asked: Asked,
        slide: &dyn Answers,
        holds_text: impl Fn(&NodeKey) -> bool,
    ) -> Vec<Intent> {
        let key = match asked {
            Asked::EnterWords => Key::Enter,
            Asked::LeaveWords => Key::Escape,
            Asked::Choose(whole) => return self.choose_whole(slide, whole),
            Asked::EditPoints => return self.toggle_points(slide),
            Asked::Point(edit) => return self.point_edit(edit).into_iter().collect(),
        };
        let event = Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.event(&event, slide, holds_text)
    }

    /// Point editing started for the one element selected, the words being edited left first, or
    /// ended where it is on.
    fn toggle_points(&mut self, slide: &dyn Answers) -> Vec<Intent> {
        if self.end_points() {
            return Vec::new();
        }
        let out = self.leave_words();
        if self.start_points() {
            self.follow_points(slide);
        }
        self.queued(out)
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
        let scale = self.scale;
        if let Some(points) = &mut self.points {
            points.press_menu(point(at), scale);
            // Beside the path the menu is the one of what is pressed there, and the points are left.
            if points.under.is_some() {
                return out;
            }
            self.end_points();
        }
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
