//! A layout of the page as edit mode selects it. A layout not written as a group is seen
//! through: a press on what it holds selects the element, never the layout. It is selected by a
//! press on its name tag, by a press inside its frame where no element is, and by Escape from
//! what it holds, the innermost layout first and then the one around it.
//!
//! It is selected alone. An element added to the selection takes its place, so a command reads
//! either elements or one layout.

use typecore_draw::NodeKey;

use super::{EditState, Intent, top_of};
use crate::hit::Answers;

impl EditState {
    /// A press on the name tag of the layout `key`: the words being edited are left and the
    /// layout is selected.
    pub fn press_layout(&mut self, key: NodeKey) -> Vec<Intent> {
        let mut out = self.leave_words();
        self.drag = None;
        self.cells = None;
        out.extend(self.select(vec![key]));
        self.queued(out)
    }

    /// The selection `key` is added to: the elements selected, without a layout selected
    /// alone.
    pub(super) fn elements_with(&self, slide: &dyn Answers, key: NodeKey) -> Vec<NodeKey> {
        let mut keys = self.elements_only(slide);
        keys.push(key);
        keys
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
