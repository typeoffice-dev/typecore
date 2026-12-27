//! What builds replaced, freed a few parts at a time.
//!
//! A build shares every part it did not make anew with the build before it, and whoever drops the
//! last share of a part frees it. An edit of every page replaces them all, so dropping the build
//! before frees a whole document at once: in the last step of the build after it, or in the frame
//! that shows that build. A [`Replaced`] holds one more share of each part replaced: dropping the
//! build before frees its lists alone, whoever drops it, and the owner of the builds frees the
//! parts between other work, a few at a time, once nobody else holds them.

use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

use crate::node::{Child, Node, Shared};

/// The children past which a node's own are held one by one: freeing a node of so many (a
/// section's pages) with all it holds is no small part of a step.
const MANY: usize = 32;

/// A share of a part.
pub trait Share: Clone + Send + 'static {
    /// The part, by where it is held: the same for every share of it.
    fn part(&self) -> usize;
    /// Whether no other share of the part is held.
    fn is_last(&self) -> bool;
}

impl<T: ?Sized + Send + Sync + 'static> Share for Arc<T> {
    fn part(&self) -> usize {
        Arc::as_ptr(self).cast::<()>() as usize
    }

    fn is_last(&self) -> bool {
        Arc::strong_count(self) == 1
    }
}

impl Share for Shared {
    fn part(&self) -> usize {
        self.as_ptr() as usize
    }

    fn is_last(&self) -> bool {
        Shared::is_last(self)
    }
}

/// A share of a part of any type.
trait Held: Send {
    fn is_last(&self) -> bool;
}

impl<T: Share> Held for T {
    fn is_last(&self) -> bool {
        Share::is_last(self)
    }
}

/// A share held, and those of the parts it holds itself: they come after it, since none of them
/// is freed while it holds them.
struct Part {
    share: Box<dyn Held>,
    under: Vec<Part>,
}

impl Part {
    fn new(share: impl Share) -> Self {
        Part {
            share: Box::new(share),
            under: Vec::new(),
        }
    }

    /// The part `was` is, a node another stands in place of now, or none, with each of its
    /// children replaced where it has many ([`MANY`]).
    fn node(was: &Shared, is: Option<&Shared>) -> Self {
        let mut part = Part::new(was.clone());
        if was.children.len() > MANY {
            let is: &[Child] = is.map_or(&[], |is| &is.children[..]);
            each_replaced(&was.children, is, None, &node, |was, is| {
                part.under.push(Part::node(was, is));
            });
        }
        part
    }

    /// How many shares it is.
    fn len(&self) -> usize {
        1 + self.under.iter().map(Part::len).sum::<usize>()
    }
}

/// A share of each part the builds replaced.
///
/// Bound: its owner's, who frees ([`Replaced::free`]) and lets go of what is over it
/// ([`Replaced::keep`]).
#[derive(Default)]
pub struct Replaced {
    parts: VecDeque<Part>,
    /// How many shares `parts` are.
    shares: usize,
}

impl Replaced {
    /// How many shares are held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.shares
    }

    /// Whether no share is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    fn hold(&mut self, part: Part) {
        self.shares += part.len();
        self.parts.push_back(part);
    }

    /// Lets go of the share of `part` alone; those under it are the next in turn.
    fn let_go(&mut self, part: Part) {
        let Part { share, under } = part;
        drop(share);
        self.shares -= 1;
        for part in under.into_iter().rev() {
            self.parts.push_front(part);
        }
    }

    /// Holds a share of each part `was`, a list of the build before, holds and `is`, the list of
    /// the build after it, does not. `places` names the only places of `is` where another part
    /// than the one `was` holds there may stand, where that is known. A part that stands at
    /// another place now is not held.
    pub fn list<T: Share>(&mut self, was: &[T], is: &[T], places: Option<&[usize]>) {
        each_replaced(was, is, places, &itself, |was, _| {
            self.hold(Part::new(was.clone()));
        });
    }

    /// Holds a share of each node under `was`, the root of the build before, that stands under
    /// `is` no more: of its children, and of theirs where a child has many ([`MANY`]). `places`
    /// names the only children of `is` that may be others, where that is known.
    pub fn tree(&mut self, was: &Node, is: &Node, places: Option<&[usize]>) {
        each_replaced(&was.children, &is.children, places, &node, |was, is| {
            self.hold(Part::node(was, is));
        });
    }

    /// Frees up to `count` parts nobody else holds and answers how many it freed. A part held
    /// elsewhere is looked at again after the others; twice `count` are looked at, so asking
    /// while the build before is still shown costs no more than that.
    pub fn free(&mut self, count: usize) -> usize {
        // Those held elsewhere go to the back, so once as many are met as there are, all were.
        let (mut freed, mut held) = (0, 0);
        while freed < count && freed + held < count.saturating_mul(2) && held < self.parts.len() {
            let Some(part) = self.parts.pop_front() else {
                break;
            };
            if part.share.is_last() {
                self.let_go(part);
                freed += 1;
            } else {
                self.parts.push_back(part);
                held += 1;
            }
        }
        freed
    }

    /// Lets go of the shares over `most`, whoever holds their parts besides.
    pub fn keep(&mut self, most: usize) {
        while self.shares > most
            && let Some(part) = self.parts.pop_front()
        {
            self.let_go(part);
        }
    }
}

/// The part an item of a list of parts is.
fn itself<T>(part: &T) -> Option<&T> {
    Some(part)
}

/// The node `child` is.
fn node(child: &Child) -> Option<&Shared> {
    match child {
        Child::Node(node) => Some(node),
        Child::Text(_) => None,
    }
}

/// Hands `replaced` each part `was` holds and `is` does not ([`Replaced::list`]), with the part
/// that stands in its place.
fn each_replaced<C, T: Share>(
    was: &[C],
    is: &[C],
    places: Option<&[usize]>,
    of: &impl Fn(&C) -> Option<&T>,
    mut replaced: impl FnMut(&T, Option<&T>),
) {
    let differs = |&at: &usize| {
        let part = |items: &[C]| items.get(at).and_then(of).map(Share::part);
        part(was) != part(is)
    };
    // What stands at a place the build after has no more is another there, or none.
    let differing: Vec<usize> = match places {
        Some(places) => places
            .iter()
            .copied()
            .chain(is.len()..was.len())
            .filter(differs)
            .collect(),
        None => (0..was.len().max(is.len())).filter(differs).collect(),
    };
    // A part that moved left its place, so it stands at one of those.
    let held: HashSet<usize> = differing
        .iter()
        .filter_map(|&at| is.get(at).and_then(of).map(Share::part))
        .collect();
    for at in differing {
        if let Some(was) = was.get(at).and_then(of)
            && !held.contains(&was.part())
        {
            replaced(was, is.get(at).and_then(of));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Weak;

    use super::*;

    fn parts(names: impl IntoIterator<Item = usize>) -> Vec<Arc<String>> {
        let part = |name: usize| Arc::new(name.to_string());
        names.into_iter().map(part).collect()
    }

    fn watched(parts: &[Arc<String>]) -> Vec<Weak<String>> {
        parts.iter().map(Arc::downgrade).collect()
    }

    fn alive(parts: &[Weak<String>]) -> usize {
        parts.iter().filter(|part| part.strong_count() > 0).count()
    }

    #[test]
    fn the_parts_of_the_build_before_are_freed_once_nobody_else_holds_them() {
        let was = parts(0..11);
        let mut is = parts(0..10);
        is.push(Arc::clone(&was[10]));
        let watched = watched(&was);
        let mut replaced = Replaced::default();
        replaced.list(&was, &is, None);
        assert_eq!(replaced.len(), 10);
        // The window shows the build before still.
        let shown = was.clone();
        drop(was);
        assert_eq!(replaced.free(4), 0);
        assert_eq!((replaced.len(), alive(&watched)), (10, 11));
        // Whoever drops it frees none of its parts.
        drop(shown);
        assert_eq!(alive(&watched), 11);
        assert_eq!(replaced.free(4), 4);
        assert_eq!(alive(&watched), 7);
        assert_eq!(replaced.free(100), 6);
        assert_eq!((replaced.len(), alive(&watched)), (0, 1));
        assert_eq!(replaced.free(4), 0);
    }

    #[test]
    fn a_part_held_elsewhere_keeps_no_other_from_being_freed() {
        let was = parts(0..20);
        let held = Arc::clone(&was[0]);
        let mut replaced = Replaced::default();
        replaced.list(&was, &[], None);
        drop(was);
        while replaced.free(3) > 0 {}
        assert_eq!(replaced.len(), 1);
        drop(held);
        assert_eq!(replaced.free(3), 1);
    }

    #[test]
    fn shares_over_the_bound_leave_their_parts_to_whoever_holds_them() {
        let was = parts(0..3);
        let mut replaced = Replaced::default();
        replaced.list(&was, &[], None);
        replaced.keep(1);
        assert_eq!(replaced.len(), 1);
        assert!(was[..2].iter().all(|part| Arc::strong_count(part) == 1));
        assert_eq!(Arc::strong_count(&was[2]), 2);
        replaced.keep(5);
        assert_eq!(replaced.len(), 1);
        // A large section goes before its pages, which are let go of one by one.
        let mut replaced = Replaced::default();
        replaced.tree(&tree(1, MANY + 1), &Node::new("Document"), None);
        assert_eq!(replaced.len(), MANY + 2);
        replaced.keep(10);
        assert_eq!(replaced.len(), 10);
        assert_eq!(replaced.free(100), 10);
        assert!(replaced.is_empty());
    }

    #[test]
    fn a_part_that_moved_is_not_held() {
        let was = parts(0..6);
        // The second taken out, the fourth made anew, the last moved to the front.
        let mut is = was.clone();
        is.remove(1);
        is[2] = Arc::new("anew".to_string());
        is.rotate_right(1);
        let anew: Vec<usize> = (0..is.len()).collect();
        for places in [None, Some(&anew[..])] {
            let mut replaced = Replaced::default();
            replaced.list(&was, &is, places);
            assert_eq!(replaced.len(), 2, "{places:?}");
        }
        // At the places known alone, nothing else is looked at.
        let mut edited = was.clone();
        edited[3] = Arc::new("anew".to_string());
        let mut replaced = Replaced::default();
        replaced.list(&was, &edited, Some(&[3]));
        assert_eq!(replaced.len(), 1);
    }

    /// A document of `sections` sections of `pages` pages each.
    fn tree(sections: usize, pages: usize) -> Node {
        let section = |_| {
            let mut section = Node::new("Section");
            section.children = (0..pages).map(|_| Child::from(Node::new("Page"))).collect();
            Child::from(section)
        };
        let mut root = Node::new("Document");
        root.children = (0..sections).map(section).collect();
        root
    }

    fn held(was: &Node, is: &Node, places: Option<&[usize]>) -> usize {
        let mut replaced = Replaced::default();
        replaced.tree(was, is, places);
        replaced.len()
    }

    /// A caller stops at the first answer of none, so none may stand for "not yet".
    #[test]
    fn the_pages_of_a_large_section_are_freed_a_few_at_a_time_without_a_stop() {
        let was = tree(2, MANY + 1);
        let mut replaced = Replaced::default();
        replaced.tree(&was, &Node::new("Document"), None);
        assert_eq!(replaced.free(4), 0, "the build before is still shown");
        drop(was);
        while replaced.free(4) > 0 {}
        assert!(replaced.is_empty(), "{} nodes are held", replaced.len());
    }

    #[test]
    fn a_tree_holds_the_nodes_replaced_and_the_children_of_a_large_one() {
        // Every section made anew, its pages with it.
        assert_eq!(held(&tree(3, MANY), &tree(3, MANY), None), 3);
        assert_eq!(
            held(&tree(3, MANY + 1), &tree(3, MANY + 1), None),
            3 * (MANY + 2)
        );
        // One page of a large section edited: the page and its section.
        let was = tree(2, MANY + 1);
        let mut is = was.clone();
        let Child::Node(section) = &mut is.children[1] else {
            panic!("a section stands there");
        };
        section.children[4] = Child::from(Node::new("Page"));
        assert_eq!(held(&was, &is, None), 2);
        assert_eq!(held(&was, &is, Some(&[1])), 2);
        // A section taken out, its pages with it.
        let mut is = was.clone();
        is.children.remove(0);
        assert_eq!(held(&was, &is, None), MANY + 2);
    }
}
