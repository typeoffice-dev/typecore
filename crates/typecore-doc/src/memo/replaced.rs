//! What the builds replaced, freed between them ([`Memo::free_replaced`]).

use typecore_registry::Replaced;
use typecore_registry::steps::yield_now;
use typecore_script::Evaluated;

use super::{Last, Memo};

/// The parts freed between two yields of a build.
const A_STEP: usize = 8;

/// The parts a build frees of those the builds before it replaced: more than one typed letter
/// replaces, so the letters of an owner that frees none between them hold no more with each.
const A_BUILD: usize = 32;

/// The shares held for each part of the document, and beside them: more than the last two builds
/// replaced, each of them every part.
const HELD: (usize, usize) = (16, 256);

/// Holds in `replaced` the elements of the tree `was` that `is`, the tree evaluated after it,
/// holds others in place of.
pub(super) fn hold_tree(replaced: &mut Replaced, was: &Evaluated, is: &Evaluated) {
    replaced.tree(&was.root, &is.root, is.renewed.since(&was.renewed));
}

impl Memo {
    /// Frees up to `count` parts the builds replaced (units of the model, elements of the
    /// evaluated tree) that nobody shows any more, and answers how many it freed: none left, or
    /// none let go of by whoever shows the build before, answers zero.
    ///
    /// Dropping a build frees none of the parts the build after it replaced, however many they
    /// are: they are held here, and an owner frees them while it has nothing else to do. A build
    /// frees a few of them itself, so an owner that never does holds those of the last builds
    /// alone.
    pub fn free_replaced(&mut self, count: usize) -> usize {
        self.replaced.free(count)
    }

    /// The parts the builds replaced that are held still ([`Memo::free_replaced`]).
    #[must_use]
    pub fn held_replaced(&self) -> usize {
        self.replaced.len()
    }

    /// Frees a build's share of the parts the builds before it replaced.
    pub(super) async fn free_a_builds_share(&mut self) {
        for _ in 0..A_BUILD / A_STEP {
            if self.free_replaced(A_STEP) == 0 {
                return;
            }
            yield_now().await;
        }
    }

    /// Keeps `last` as the last build in place of the one before it, `held` where the memo let
    /// go of that one as the build began, and holds what it replaced.
    pub(super) fn keep_last(&mut self, last: Last, held: Option<Last>) {
        let before = self.last.replace(last).or(held);
        let (Some(was), Some(is)) = (before, &self.last) else {
            return;
        };
        hold_tree(&mut self.replaced, &was.evaluated, &is.evaluated);
        if let (Ok(was), Ok(is)) = (&was.built, &is.built) {
            self.product
                .hold_replaced(self.part.as_mut(), was, is, &mut self.replaced);
            let (each, beside) = HELD;
            self.replaced.keep(each * is.parts.len() + beside);
        }
    }
}
