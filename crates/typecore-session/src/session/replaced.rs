//! What a session's builds replaced ([`Session::free_replaced`]).

use super::Session;

impl Session {
    /// Frees up to `count` parts the builds replaced that nobody shows any more, and answers how
    /// many it freed ([`typecore_doc::Memo::free_replaced`]): an owner calls it while it has
    /// nothing else to do, so neither the build that replaced them nor the window that shows
    /// that build frees them all at once. An owner that never does holds those of the last
    /// builds.
    pub fn free_replaced(&mut self, count: usize) -> usize {
        self.memo.free_replaced(count)
    }

    /// The parts the builds replaced that are held still.
    #[must_use]
    pub fn held_replaced(&self) -> usize {
        self.memo.held_replaced()
    }
}
