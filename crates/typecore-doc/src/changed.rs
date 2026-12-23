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

impl Changed {
    /// No file.
    #[must_use]
    pub fn none() -> Self {
        Changed::Files(BTreeSet::new())
    }

    /// Takes in what `more` says changed too.
    pub fn extend(&mut self, more: &Changed) {
        match (&mut *self, more) {
            (Changed::Files(files), Changed::Files(more)) => files.extend(more.iter().cloned()),
            (Changed::All, _) => {}
            (_, Changed::All) => *self = Changed::All,
        }
    }
}
