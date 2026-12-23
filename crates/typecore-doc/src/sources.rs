//! The files an owner holds of an open document: its module sources whole, every other file in an
//! asset store that releases bytes past a budget and reads them again from where the document
//! lives.
//!
//! A build reads [`Sources`] as [`DocumentFiles`]: the document it builds keeps the files its parts
//! refer to in the same store, naming the contents the sources name without reading them, so a
//! picture is held once for the sources, the build a memo keeps and the copy an owner shows,
//! and one clock decides which bytes those copies let go of together.
//!
//! Bound: the module sources whole; each path's name ([`FileNames`]); of the other files, their
//! paths and identities, and their bytes up to the budget once [`Sources::release`] runs, when a
//! source to read them again is attached. Without a source every file is held, as a [`Files`]
//! map holds it.

use std::borrow::Cow;
use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::io;
use std::iter::Peekable;
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
use std::sync::Arc;

use typecore_model::assets::{
    AssetError, AssetId, AssetSource, Assets, DocumentFiles, FileBytes, under,
};

#[cfg(not(target_arch = "wasm32"))]
use crate::OwnFolder;
use crate::{FileNames, Files, is_module};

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
    /// The names the files take, as file systems compare them.
    names: FileNames,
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
        let mut names = FileNames::default();
        for path in files.paths() {
            names.take(path);
        }
        let mut out = Sources {
            files,
            names,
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
        if !self.contains_key(&path) {
            self.names.take(&path);
        }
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

    /// Puts `bytes` at `path` as [`Sources::replace`] does, for files another build of the
    /// document reads: the bytes stay held, since where a released file is read again the
    /// document's own stands at the path ([`Assets::insert_held`]).
    pub fn replace_held(&mut self, path: &str, bytes: Vec<u8>) {
        self.remove_unread(path);
        if is_module(path) {
            self.modules.insert(path.to_owned(), bytes);
        } else {
            self.files.insert_held(path.to_owned(), bytes);
        }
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
        if self.contains_key(path) {
            self.names.give_back(path);
        }
        self.modules.remove(path);
        self.files.remove(path);
    }

    /// The bytes at `path` before a change, read again where they were released.
    fn take_old(&mut self, path: &str) -> Result<Option<Vec<u8>>, AssetError> {
        if let Some(bytes) = self.modules.remove(path) {
            self.names.give_back(path);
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

    /// The names the files take: whether a new file's path would stand on one of them.
    pub fn names(&self) -> &FileNames {
        &self.names
    }

    /// The paths of the files, in order: the module paths and the other files' paths, each
    /// held in order, merged as they are read.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        Merged {
            a: self.modules.keys().map(String::as_str).peekable(),
            b: self.files.paths().peekable(),
        }
    }

    /// The paths that start with `prefix`, in order: the module paths and the other files'
    /// paths from where the prefix starts, merged as they are read.
    pub fn paths_under<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = &'a str> {
        Merged {
            a: under(&self.modules, prefix).peekable(),
            b: self.files.paths_under(prefix).peekable(),
        }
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
            .map(|path| Ok((path.to_string(), self.read(path)?.to_vec())))
            .collect()
    }
}

/// Two iterators of paths, each in order, read as one in order.
struct Merged<'a, A: Iterator<Item = &'a str>, B: Iterator<Item = &'a str>> {
    a: Peekable<A>,
    b: Peekable<B>,
}

impl<'a, A: Iterator<Item = &'a str>, B: Iterator<Item = &'a str>> Iterator for Merged<'a, A, B> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        match (self.a.peek(), self.b.peek()) {
            (Some(a), Some(b)) if b < a => self.b.next(),
            (Some(_), _) => self.a.next(),
            (None, _) => self.b.next(),
        }
    }
}

impl DocumentFiles for Sources {
    fn paths(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        Box::new(Sources::paths(self))
    }

    fn paths_under<'a>(&'a self, prefix: &'a str) -> Box<dyn Iterator<Item = &'a str> + 'a> {
        Box::new(Sources::paths_under(self, prefix))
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

#[cfg(test)]
mod tests {
    use super::{FileNames, Files, Sources};

    /// Sources whose modules and other files interleave by path.
    fn mixed() -> Sources {
        let files: Files = [
            "fonts/a.ttf",
            "fonts/b.otf",
            "kits/k/kit.json",
            "kits/k/one.tsx",
            "main.tsx",
            "media/p.png",
            "slides/a.tsx",
            "slides/b.tsx",
        ]
        .into_iter()
        .map(|p| (p.to_string(), b"x".to_vec()))
        .collect();
        Sources::from_files(files)
    }

    #[test]
    fn paths_are_the_modules_and_the_other_files_merged_in_order() {
        let sources = mixed();
        let paths: Vec<&str> = sources.paths().collect();
        let mut sorted = paths.clone();
        sorted.sort_unstable();
        assert_eq!(paths, sorted);
        assert_eq!(paths.len(), 8);
        assert!(sources.modules().contains_key("main.tsx"));
        assert!(sources.files().contains_key("media/p.png"));
    }

    /// A file written over keeps its name, and one taken out gives it back, whichever way it
    /// went.
    #[test]
    fn the_names_taken_are_those_of_the_files_held() {
        let mut sources = mixed();
        for path in ["main.tsx", "media/p.png"] {
            sources.replace(path, b"y".to_vec());
            sources.insert(path, b"z".to_vec()).expect("held");
            assert!(sources.names().holds(&path.to_uppercase()), "{path}");
            sources.remove(path).expect("held");
            assert!(!sources.names().holds(path), "{path}");
        }
        sources.remove_unread("slides/a.tsx");
        sources.remove_unread("slides/none.tsx");
        let held: Vec<String> = sources.paths().map(str::to_string).collect();
        let mut names = FileNames::default();
        held.iter().for_each(|path| names.take(path));
        assert_eq!(*sources.names(), names);
        let shared = Sources::from_assets(sources.files().clone(), Files::new());
        assert!(shared.names().holds("Fonts/A.ttf"));
    }

    #[test]
    fn paths_under_a_prefix_are_the_paths_that_start_with_it_in_order() {
        let sources = mixed();
        for prefix in ["fonts/", "kits/k/", "slides/", "media/", "main", "zzz/", ""] {
            let under: Vec<&str> = sources.paths_under(prefix).collect();
            let filtered: Vec<&str> = sources.paths().filter(|p| p.starts_with(prefix)).collect();
            assert_eq!(under, filtered, "{prefix}");
        }
    }
}
