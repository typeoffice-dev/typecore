//! The structure indexes of a build's modules ([`IndexedModule`]), which a command that edits
//! the source reads in place of parsing the module again: each made on the first ask, and kept
//! while no edit writes the module. The memo shares one holder with every build it makes and,
//! before each build, lets go of the indexes of the files that build is told changed (of every
//! index for a build of every file), so a build it returns again reads the new text too.
//!
//! An owner that writes a module can give the holder the index of the text it wrote, made from
//! the held one through its patches, after the build; the next ask then reads it unparsed.
//!
//! Bound: one index per module asked about since it was last written (or given since), held as
//! long as the memo or a build that shares the holder.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use typecore_author::{IndexedModule, Product};
use typecore_registry::Diagnostic;

use crate::DocumentFiles;

/// Why a module has no structure index.
#[derive(Debug, Clone, PartialEq)]
pub enum ModuleIndexError {
    /// No module at the path, or one whose bytes do not read as UTF-8.
    Unreadable(String),
    /// The module's text does not parse: its `syntax` diagnostics.
    Syntax {
        file: String,
        diagnostics: Vec<Diagnostic>,
    },
}

impl fmt::Display for ModuleIndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModuleIndexError::Unreadable(file) => write!(f, "{file}: the module does not read"),
            ModuleIndexError::Syntax { file, diagnostics } => match diagnostics.first() {
                Some(first) => write!(f, "{file}: {first}"),
                None => write!(f, "{file}: the module does not parse"),
            },
        }
    }
}

impl Error for ModuleIndexError {}

/// The modules' structure indexes a memo shares with the builds it makes
/// (the product's builds).
/// Two holders are equal whatever they have made: what one holds is the module's own index,
/// which a build of the same files would make again.
pub struct ModuleIndexes {
    /// The product the modules are indexed against.
    product: Product,
    held: Mutex<BTreeMap<String, Arc<IndexedModule>>>,
    /// Modules indexed so far.
    indexed: AtomicU64,
}

impl ModuleIndexes {
    /// No index yet; each made against `product`.
    #[must_use]
    pub fn new(product: Product) -> Self {
        ModuleIndexes {
            product,
            held: Mutex::new(BTreeMap::new()),
            indexed: AtomicU64::new(0),
        }
    }

    /// The index of the module at `path` of `files`, the files the build was made from: the
    /// one held, or one made now and held.
    ///
    /// # Errors
    ///
    /// [`ModuleIndexError`] for a module that does not read or does not parse.
    pub fn module(
        &self,
        files: &dyn DocumentFiles,
        path: &str,
    ) -> Result<Arc<IndexedModule>, ModuleIndexError> {
        if let Some(held) = self.lock().get(path) {
            return Ok(Arc::clone(held));
        }
        let unreadable = || ModuleIndexError::Unreadable(path.to_string());
        let bytes = files.read(path).map_err(|_| unreadable())?;
        let text: Arc<str> = str::from_utf8(&bytes).map_err(|_| unreadable())?.into();
        let made = Arc::new(IndexedModule::new(path, text, self.product).map_err(
            |diagnostics| ModuleIndexError::Syntax {
                file: path.to_string(),
                diagnostics,
            },
        )?);
        self.indexed.fetch_add(1, Ordering::Relaxed);
        self.lock().insert(path.to_string(), Arc::clone(&made));
        Ok(made)
    }

    /// The index held of the module at `path`, without making one.
    #[must_use]
    pub fn held_module(&self, path: &str) -> Option<Arc<IndexedModule>> {
        self.lock().get(path).cloned()
    }

    /// Holds `module` as the index of its file when its text is the file's in `files` (the
    /// files of the build that shares this holder): an owner that brought an index through
    /// the patches it wrote ([`IndexedModule::patched`]) gives it here after the build, in
    /// place of the parse the next ask would make. Whether it is held; a module whose text
    /// is not the file's is not.
    pub fn hold(&self, files: &dyn DocumentFiles, module: Arc<IndexedModule>) -> bool {
        let current = files
            .read(&module.file)
            .is_ok_and(|bytes| *bytes == *module.text.as_bytes());
        if current {
            self.lock().insert(module.file.clone(), module);
        }
        current
    }

    /// Modules indexed so far: a caller counts what one command indexed by the difference of
    /// two readings.
    #[must_use]
    pub fn indexed(&self) -> u64 {
        self.indexed.load(Ordering::Relaxed)
    }

    /// The modules held.
    #[must_use]
    pub fn held(&self) -> usize {
        self.lock().len()
    }

    /// Lets go of the indexes of the modules `written`, which the build about to run was told
    /// changed; of every index for `None` (a build of every file). Costs the written paths, not
    /// the modules held.
    pub fn forget(&self, written: Option<&BTreeSet<String>>) {
        let mut held = self.lock();
        match written {
            Some(written) => {
                for path in written {
                    held.remove(path);
                }
            }
            None => held.clear(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Arc<IndexedModule>>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PartialEq for ModuleIndexes {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl fmt::Debug for ModuleIndexes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModuleIndexes")
            .field("held", &self.lock().keys().collect::<Vec<_>>())
            .field("indexed", &self.indexed())
            .finish()
    }
}
