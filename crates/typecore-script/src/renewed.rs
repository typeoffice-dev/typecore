//! Which children of a document's root an evaluation put anew, told against the tree it made
//! them in ([`Renewed`]).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// The number the next tree read is given.
static NEXT_TREE: AtomicU64 = AtomicU64::new(0);

/// The children of the root one evaluation put anew.
///
/// An evaluation that runs only the changed modules makes their calls again in the tree of the
/// evaluation before: some children of the root stand anew, every other child is the node that
/// tree holds ([`Shared::ptr_eq`](typecore_registry::Shared::ptr_eq)), and the root's own
/// props, key and position are that tree's. Every other evaluation reads its tree whole, as
/// does one on a new engine, and a tree made or changed by hand is whole too.
///
/// The places say nothing about any tree but the one they were put anew in. A holder that
/// missed a tree (the evaluation of a build that failed, or one whose tree equalled the tree
/// held) asks [`Renewed::since`] with what it holds and is told to read the tree whole.
#[derive(Debug, Clone)]
pub struct Renewed {
    /// The number of the tree these places stand in; no other tree read has it.
    tree: u64,
    /// The tree this one was made from, and the places put anew in it.
    from: Option<(u64, Arc<[usize]>)>,
}

impl Renewed {
    /// A tree read whole.
    #[must_use]
    pub fn whole() -> Self {
        Renewed {
            tree: NEXT_TREE.fetch_add(1, Ordering::Relaxed),
            from: None,
        }
    }

    /// A tree made from `before`'s, the children of its root at `places` put anew.
    pub(crate) fn within(before: &Renewed, places: Vec<usize>) -> Self {
        Renewed {
            from: Some((before.tree, places.into())),
            ..Renewed::whole()
        }
    }

    /// The indices among the root's children put anew in the tree of the evaluation before, in
    /// order; `None` for a tree read whole. Only a holder of that very tree may read them as
    /// what changed: any other asks [`Renewed::since`].
    #[must_use]
    pub fn places(&self) -> Option<&[usize]> {
        self.from.as_ref().map(|(_, places)| &**places)
    }

    /// The indices among the root's children that differ from the tree `held` came with, in
    /// order: none for that tree itself, and `None` when this tree was read whole or made from
    /// another tree than that one.
    #[must_use]
    pub fn since(&self, held: &Renewed) -> Option<&[usize]> {
        if self.tree == held.tree {
            return Some(&[]);
        }
        self.from
            .as_ref()
            .filter(|(before, _)| *before == held.tree)
            .map(|(_, places)| &**places)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_answer_only_for_the_tree_they_were_put_anew_in() {
        let first = Renewed::whole();
        let second = Renewed::within(&first, vec![3]);
        let third = Renewed::within(&second, vec![1, 4]);
        assert_eq!(first.places(), None);
        assert_eq!(second.places(), Some(&[3][..]));
        assert_eq!(second.since(&first), Some(&[3][..]));
        assert_eq!(third.since(&second), Some(&[1, 4][..]));
        assert_eq!(third.since(&third.clone()), Some(&[][..]));
        assert_eq!(
            third.since(&first),
            None,
            "a holder that missed the tree between reads the tree whole"
        );
        assert_eq!(
            first.since(&second),
            None,
            "an older tree than the one held"
        );
        assert_eq!(Renewed::whole().since(&third), None);
    }
}
