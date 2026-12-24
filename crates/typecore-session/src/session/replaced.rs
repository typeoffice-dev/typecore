//! What a session's builds replaced ([`Session::free_replaced`]).

use super::Session;

impl Session {
    /// Frees up to `count` parts the builds replaced that nobody shows any more, and answers how
    /// many it freed ([`typecore_doc::Memo::free_replaced`]): an owner calls it while it has
    /// nothing else to do, so neither the build that replaced them nor the window that shows
    /// that build frees them all at once. An owner that never does holds those of the last
    /// builds. While a copy is shown, those of the document behind it come after its own.
    pub fn free_replaced(&mut self, count: usize) -> usize {
        let freed = self.memo.free_replaced(count);
        let left = count.saturating_sub(freed);
        match self.behind_mut() {
            Some(document) if left > 0 => freed + document.free_replaced(left),
            _ => freed,
        }
    }

    /// The parts the builds replaced that are held still, those of the document behind a copy
    /// shown among them.
    #[must_use]
    pub fn held_replaced(&self) -> usize {
        self.memo.held_replaced() + self.behind().map_or(0, Session::held_replaced)
    }
}
