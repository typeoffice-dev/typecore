//! The files changed since the last build ([`Changed`]), which a build reads to take what did
//! not change from the build before.

use std::collections::BTreeSet;

/// The files changed since the last build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changed {
    /// Every file: nothing built before is known to still hold.
    All,
    /// These files, by document path.
    Files(BTreeSet<String>),
}
