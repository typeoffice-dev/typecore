//! The files an owner holds of an open document: its module sources whole, every other file in an
//! asset store that releases bytes past a budget and reads them again from where the document
//! lives.
//!
//! A build reads [`Sources`] as [`DocumentFiles`]: the document it builds keeps the files its parts
//! refer to in the same store, naming the contents the sources name without reading them, so a
//! picture is held once for the sources, the build a memo keeps and the copy an owner shows,
//! and one clock decides which bytes those copies let go of together.
//!
//! Bound: the module sources whole; of the other files, their paths and identities, and their
//! bytes up to the budget once [`Sources::release`] runs, when a source to read them again is
//! attached. Without a source every file is held, as a [`Files`] map holds it.

use std::borrow::Cow;
use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
use std::sync::Arc;

use typecore_model::assets::{AssetError, AssetId, AssetSource, Assets, DocumentFiles, FileBytes};

#[cfg(not(target_arch = "wasm32"))]
use crate::OwnFolder;
use crate::{Files, is_module};

/// The texts of a document's files as a query reads them, by borrow: a query over an owner's
/// files reads what it needs where the owner holds it and copies none of the document.
pub trait ModuleText {
    /// The text of the file at `path`: borrowed where it is held as text (every module),
    /// owned where it has to be read out of the asset store. `None` for a file that is
    /// missing, unreadable or not UTF-8.
    fn text(&self, path: &str) -> Option<Cow<'_, str>>;

    /// The document's modules ([`is_module`]) by path and text, in path order; a module that is
    /// not UTF-8 is left out.
    fn modules(&self) -> Vec<(&str, &str)>;
}

impl ModuleText for Files {
    fn text(&self, path: &str) -> Option<Cow<'_, str>> {
        let bytes = self.get(path)?;
        std::str::from_utf8(bytes).ok().map(Cow::Borrowed)
    }

    fn modules(&self) -> Vec<(&str, &str)> {
        self.iter()
            .filter(|(path, _)| is_module(path))
            .filter_map(|(path, bytes)| Some((path.as_str(), std::str::from_utf8(bytes).ok()?)))
            .collect()
    }
}

impl ModuleText for Sources {
    fn text(&self, path: &str) -> Option<Cow<'_, str>> {
        match self.modules.get(path) {
            Some(bytes) => std::str::from_utf8(bytes).ok().map(Cow::Borrowed),
            None => {
                let bytes = self.files.load(path).ok()?;
                std::str::from_utf8(&bytes)
                    .ok()
                    .map(|text| Cow::Owned(text.to_owned()))
            }
        }
    }

    fn modules(&self) -> Vec<(&str, &str)> {
        self.modules
            .iter()
            .filter_map(|(path, bytes)| Some((path.as_str(), std::str::from_utf8(bytes).ok()?)))
            .collect()
    }
}

/// A document's files as an owner holds them.
#[derive(Clone, Default)]
pub struct Sources {
    /// The module sources, by path.
    modules: BTreeMap<String, Vec<u8>>,
    /// Every other file, by path.
    files: Assets,
    /// The bytes of other files [`Sources::release`] keeps held.
    budget: Option<usize>,
}

impl Sources {
    /// Holds `files`, with nothing to read a released file again from: every file stays held.
    pub fn from_files(files: Files) -> Self {
        let mut out = Sources::default();
        for (path, bytes) in files {
            out.put_file(path, bytes);
        }
        out
    }

    /// Holds the files `files` names in their store, unread and shared, with `others` beside
    /// them: a module among `others` is held whole, any other file joins the store. A file
    /// `files` names whose bytes are released is read again where its store reads it.
    pub fn from_assets(files: Assets, others: Files) -> Self {
        let mut out = Sources {
            files,
            ..Sources::default()
        };
        for (path, bytes) in others {
            out.replace(&path, bytes);
        }
        out
    }

    /// Empty sources whose files past `budget` bytes are released by [`Sources::release`] and
    /// read again from `source`.
    pub fn with_source(source: Arc<dyn AssetSource>, budget: usize) -> Self {
        let mut out = Sources::default();
        out.files.attach_source(source);
        out.budget = Some(budget);
        out
    }

    /// Reads the document folder `root` as [`read_folder_in`](crate::read_folder_in)
    /// does with the product's own folder `own` and the hidden files `kept`, releasing files
    /// past `budget` as it goes, so no more than the budget and one file are held at once.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_folder(
        root: &Path,
        own: Option<&OwnFolder>,
        kept: &[&str],
        budget: usize,
    ) -> io::Result<Self> {
        let mut out = Sources::with_source(
            Arc::new(FolderSource {
                root: root.to_path_buf(),
                own: own.map(|own| (*own, own.read_from(root))),
            }),
            budget,
        );
        crate::visit_folder(root, own, kept, |path, bytes| {
            let module = is_module(&path);
            out.put_file(path, bytes);
            if !module {
                out.release();
            }
        })?;
        Ok(out)
    }

    /// Puts `bytes` at `path`, not reading what was there.
    fn put_file(&mut self, path: String, bytes: Vec<u8>) {
        if is_module(&path) {
            self.modules.insert(path, bytes);
        } else {
            self.files.insert(path, bytes);
        }
    }

    /// The bytes of the file at `path`, read again where they were released.
    pub fn read(&self, path: &str) -> Result<FileBytes<'_>, AssetError> {
        match self.modules.get(path) {
            Some(bytes) => Ok(FileBytes::Borrowed(bytes)),
            None => self.files.load(path).map(FileBytes::Shared),
        }
    }

    /// The identity of the file at `path`.
    pub fn id(&self, path: &str) -> Option<AssetId> {
        match self.modules.get(path) {
            Some(bytes) => Some(AssetId::of(bytes)),
            None => self.files.id(path),
        }
    }

    /// Puts `bytes` at `path` and returns what was there. When what was there was released
    /// and cannot be read again, nothing changes and the error says why.
    pub fn insert(&mut self, path: &str, bytes: Vec<u8>) -> Result<Option<Vec<u8>>, AssetError> {
        let old = self.take_old(path)?;
        self.put_file(path.to_string(), bytes);
        Ok(old)
    }

    /// Puts `bytes` at `path` without reading what was there, which may be released and
    /// changed where the store reads it.
    pub fn replace(&mut self, path: &str, bytes: Vec<u8>) {
        self.remove_unread(path);
        self.put_file(path.to_string(), bytes);
    }

    /// Removes the file at `path` and returns it, as [`Sources::insert`] returns what it
    /// replaced.
    pub fn remove(&mut self, path: &str) -> Result<Option<Vec<u8>>, AssetError> {
        let old = self.take_old(path)?;
        self.remove_unread(path);
        Ok(old)
    }

    /// Removes the file at `path` without reading it.
    pub fn remove_unread(&mut self, path: &str) {
        self.modules.remove(path);
        self.files.remove(path);
    }

    /// The bytes at `path` before a change, read again where they were released.
    fn take_old(&mut self, path: &str) -> Result<Option<Vec<u8>>, AssetError> {
        if let Some(bytes) = self.modules.remove(path) {
            return Ok(Some(bytes));
        }
        if !self.files.contains_key(path) {
            return Ok(None);
        }
        self.files.load(path).map(|b| Some(b.to_vec()))
    }

    /// Whether there is a file at `path`.
    pub fn contains_key(&self, path: &str) -> bool {
        self.modules.contains_key(path) || self.files.contains_key(path)
    }

    /// The paths of the files, in order.
    pub fn paths(&self) -> Vec<&str> {
        let mut paths: Vec<&str> = self
            .modules
            .keys()
            .map(String::as_str)
            .chain(self.files.paths())
            .collect();
        paths.sort_unstable();
        paths
    }

    /// How many files there are.
    pub fn len(&self) -> usize {
        self.modules.len() + self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The module sources held, by path.
    pub fn modules(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.modules
    }

    /// The files that are not modules, in the store a document built from them shares.
    pub fn files(&self) -> &Assets {
        &self.files
    }

    /// Releases the least recently loaded bytes of the files that are not modules, and of
    /// every build that shares their store, down to the budget; returns the bytes released.
    /// Without a source or a budget nothing is released.
    pub fn release(&self) -> usize {
        self.budget.map_or(0, |b| self.files.release_to(b))
    }

    /// Sets the budget and releases down to it now.
    pub fn set_budget(&mut self, budget: usize) {
        self.budget = Some(budget);
        self.release();
    }

    /// Every file, read again where released, as a [`Files`] map.
    pub fn to_files(&self) -> Result<Files, AssetError> {
        self.paths()
            .into_iter()
            .map(|path| Ok((path.to_string(), self.read(path)?.to_vec())))
            .collect()
    }
}

impl DocumentFiles for Sources {
    fn paths(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        Box::new(Sources::paths(self).into_iter())
    }

    fn contains(&self, path: &str) -> bool {
        self.contains_key(path)
    }

    fn read(&self, path: &str) -> Result<FileBytes<'_>, AssetError> {
        Sources::read(self, path)
    }

    fn id(&self, path: &str) -> Result<AssetId, AssetError> {
        Sources::id(self, path).ok_or_else(|| AssetError::Unknown(path.to_string()))
    }

    fn assets(&self) -> Assets {
        Assets::sharing(&self.files)
    }

    fn put(&self, path: &str, assets: &mut Assets) -> Result<AssetId, AssetError> {
        if let Some(id) = assets.share(path.to_string(), &self.files, path) {
            return Ok(id);
        }
        // A module a part refers to as a file is held whole; its bytes are copied.
        let bytes = self
            .modules
            .get(path)
            .ok_or_else(|| AssetError::Unknown(path.to_string()))?;
        Ok(assets.insert(path.to_string(), bytes.clone()))
    }
}

/// A document folder as the place an asset store reads a released file again.
#[cfg(not(target_arch = "wasm32"))]
pub struct FolderSource {
    pub root: PathBuf,
    /// The product's own folder and the folder its files were read from.
    pub own: Option<(OwnFolder, &'static str)>,
}

#[cfg(not(target_arch = "wasm32"))]
impl AssetSource for FolderSource {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let read = self
            .own
            .map_or_else(|| path.to_string(), |(own, from)| own.read_path(path, from));
        crate::read_deck_file(&self.root, &read).map_err(|e| e.to_string())
    }
}

/// The file at document path `path` under `root`.
#[cfg(not(target_arch = "wasm32"))]
pub fn disk_path(root: &Path, path: &str) -> PathBuf {
    path.split('/')
        .fold(root.to_path_buf(), |p, part| p.join(part))
}
