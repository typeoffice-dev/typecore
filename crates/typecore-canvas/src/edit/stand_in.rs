//! Elements of the page drawn as another drawing draws its own, while the owner shows what a
//! change it offers would make of them (a design pointed at in a list of designs): nothing is
//! asked of the document, and the page answers for the elements as its build does, so what is
//! selected stays marked where it stands.

use std::sync::Arc;

use typecore_draw::NodeKey;
use typecore_render::renderer::Rendered;

use super::EditState;

/// What the page draws in the place of some of its elements: the elements, and the drawing
/// whose own elements, in the page's coordinates, stand in for them.
#[derive(Clone, Debug)]
pub struct StandIn {
    pub keys: Vec<NodeKey>,
    pub drawn: Arc<Rendered>,
}

/// One drawing standing in for the same elements.
impl PartialEq for StandIn {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.drawn, &other.drawn) && self.keys == other.keys
    }
}

impl EditState {
    /// Draws the elements `keys` as `drawn` draws its own until [`EditState::end_instead`]: the
    /// box the two reach is drawn again, and nothing is asked of the document's owner.
    pub fn draw_instead(&mut self, keys: Vec<NodeKey>, drawn: Arc<Rendered>) {
        self.stand_in = Some(StandIn { keys, drawn });
    }

    /// Draws the elements from the build again; whether another drawing stood in for them.
    pub fn end_instead(&mut self) -> bool {
        self.stand_in.take().is_some()
    }
}
