//! What a product keeps between builds of its units ([`PartMemo`]) and the work its step did,
//! in units ([`PartWork`]), which the memoized build adds to the work it counts.

use std::any::Any;

use typecore_registry::Bakes;

/// What a product keeps between builds of its units, behind the memo, with the work only it
/// counts. The product reads its own type back through `as_any` and `as_any_mut`. It moves
/// with the memo to the thread a document is handed to once opened and first built, so the memo
/// holds a `dyn PartMemo + Send`; the trait asks for no `Send` of its own, for the reason
/// [`DocumentModel`](crate::DocumentModel) gives.
pub trait PartMemo: Any {
    /// The units it holds, for the memory bound.
    fn held(&self) -> usize;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    /// The corrected pictures its builds computed and put off, if the product corrects any.
    fn bakes(&self) -> Option<&Bakes>;
    /// Forgets which units the last build made anew, as a build begins: a build that gives the
    /// kept build again or fails makes none.
    fn begin_build(&mut self);
    /// A file the product's step reads, other than a module, changed: nothing it keeps of a
    /// unit's layout is taken again.
    fn inputs_changed(&mut self);
    /// A memo of its own that holds what this one holds of its last build, for the builds of a
    /// copy of the document ([`Memo::fork`](crate::Memo::fork)): the units are shared, and a build
    /// through either leaves the other as it is. Its corrected pictures are a fork of this
    /// one's ([`Bakes::fork`]).
    fn fork(&self) -> Box<dyn PartMemo + Send>;
}

/// The work of the product's step, in units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PartWork {
    /// Units written by the product's build.
    pub parts_built: u64,
    /// Units taken from the build before.
    pub parts_reused: u64,
    /// Units taken from the build before whose positions moved.
    pub parts_moved: u64,
    /// Units the product compared one by one with what the build before kept of them; a unit
    /// standing where it stood, whose node was taken from the build before, is taken without
    /// the comparison.
    pub parts_compared: u64,
    /// Units whose plan was laid out.
    pub parts_laid_out: u64,
    /// Units whose hash was computed from the unit; the others' were taken from the build
    /// before.
    pub parts_hashed: u64,
}
