//! The work a product's step did, in units ([`PartWork`]), which the memoized build adds to
//! the work it counts.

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
