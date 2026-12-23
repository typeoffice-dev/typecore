//! The asset store: the bytes of a deck's pictures, media, fonts and embedded packages, each
//! identified by the BLAKE3 hash of its content, so identical bytes under several paths are held
//! once.
//!
//! **Memory.** An [`Assets`] names contents by path; the contents live in a store its copies
//! share. A clone of a deck's assets (the build a memo keeps and the copy an owner shows) names
//! the same contents in the same store, so their bytes are held once, a release in one copy
//! releases them in every copy, and one clock orders what each copy loads. A content no copy
//! names any more is dropped with the last copy that named it. The names are shared too until one
//! copy changes them, so a clone costs the same whatever number of files a deck has.
//!
//! A store holds every content's bytes until its owner attaches an [`AssetSource`] that can
//! read them again. From then on [`Assets::release_to`] releases the least recently loaded
//! contents of the store until the bytes held fit a budget ([`ASSET_BUDGET`] for the desktop
//! process), and [`Assets::load`] reads a released content back, checking its hash. An owner
//! loads what a slide shows before drawing or writing it and releases after; without a source
//! nothing is released and the store holds at most the bytes of the files its copies name,
//! released when the last copy is dropped.
//!
//! A content can also come with a source of its own: [`Assets::insert_released`] names a
//! content by its identity and length, held by nothing until it is first loaded and read from
//! that source (a part of the package a deck was read from, inflated on demand). Such a
//! content is released past the budget like any other, whether or not the store has a source.
//! A content computed from other files ([`Assets::insert_computed`], a corrected picture) has
//! a source of its own that computes it again when it is loaded while released. A file as
//! another build of the document has it ([`Assets::insert_held`]) can be read nowhere again,
//! since the source reads another content at its path: it stands apart from the store's
//! contents and beside the budget, held while a copy names it.
//!
//! [`DocumentFiles`] is a deck's files as a build reads them: by path, each read through the store
//! that holds it.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::{Bound, Deref};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

/// The bytes the desktop process holds of a deck's assets after releasing: a quarter of the
/// 600 MB idle target, leaving the rest to fonts, the model and the display lists.
pub const ASSET_BUDGET: usize = 150 * 1024 * 1024;

/// An asset's identity: the BLAKE3 hash of its bytes. Two contents have one identity only when
/// they are the same bytes, in every run and on every machine. A file that keeps identities
/// names the hash beside them ([`AssetId::HASH`]), so a reader tells identities of another hash
/// from its own.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssetId(pub [u8; 32]);

impl AssetId {
    /// The name of the hash an identity is.
    pub const HASH: &str = "blake3";

    /// The identity of `bytes`.
    pub fn of(bytes: &[u8]) -> Self {
        AssetId(*blake3::hash(bytes).as_bytes())
    }

    /// The identity of the bytes `hasher` was given.
    pub fn finish(hasher: &blake3::Hasher) -> Self {
        AssetId(*hasher.finalize().as_bytes())
    }
}

impl fmt::Display for AssetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self.0 {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Debug for AssetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AssetId({self})")
    }
}

/// Where an owner reads a released asset again: the deck folder, the package file.
pub trait AssetSource: Send + Sync {
    /// The bytes of the file the deck names `path`.
    fn read(&self, path: &str) -> Result<Vec<u8>, String>;
}

/// Why an asset could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetError {
    /// The document names no file at the path.
    Unknown(String),
    /// The asset was released and the store has no source to read it again from.
    NoSource(String),
    /// The source could not read the file.
    Read { path: String, message: String },
    /// The source's file is not the bytes the deck was built with.
    Changed { path: String },
    /// Reading the content would make the store hold more than its load limit
    /// ([`Assets::set_load_limit`]) beside the contents it cannot release.
    Limit { path: String, bound: usize },
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssetError::Unknown(path) => write!(f, "the document names no file {path}"),
            AssetError::NoSource(path) => {
                write!(f, "{path} was released and nothing can read it again")
            }
            AssetError::Read { path, message } => write!(f, "{path}: {message}"),
            AssetError::Limit { path, bound } => write!(
                f,
                "{path} does not fit within the {bound} bytes the document's files may hold once read"
            ),
            AssetError::Changed { path } => {
                write!(f, "{path} changed since the document was built")
            }
        }
    }
}

impl std::error::Error for AssetError {}

/// The guard of `mutex`, also when a thread panicked holding it: every value behind these
/// locks is whole between two statements.
fn lock<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One distinct content: its identity, its length, where it is read again when it has a
/// source of its own, its bytes while held and when it was last loaded, and how many times
/// it was read from a source.
struct Blob {
    id: AssetId,
    len: usize,
    origin: Option<Origin>,
    held: Mutex<Held>,
    reads: AtomicU64,
}

/// Where a content with a source of its own is read: the source and the name it reads it by.
#[derive(Clone)]
struct Origin {
    source: Arc<dyn AssetSource>,
    name: String,
}

struct Held {
    bytes: Option<Arc<[u8]>>,
    used: u64,
}

/// What the copies of one deck's assets share: every content any of them names, the clock
/// that orders loads, and the source released contents are read again from.
#[derive(Default)]
struct Store {
    blobs: Mutex<BTreeMap<AssetId, Weak<Blob>>>,
    clock: AtomicU64,
    source: Mutex<Option<Arc<dyn AssetSource>>>,
    /// The most bytes the store holds once a content is read from a source; `None` for no
    /// bound.
    load_limit: Mutex<Option<usize>>,
}

impl Store {
    fn tick(&self) -> u64 {
        self.clock.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// The content `id`, held as `bytes` (computed only when it is not in the store yet).
    fn blob(&self, id: AssetId, bytes: impl FnOnce() -> Arc<[u8]>) -> Arc<Blob> {
        let used = self.tick();
        let mut blobs = lock(&self.blobs);
        if let Some(blob) = blobs.get(&id).and_then(Weak::upgrade) {
            let mut held = lock(&blob.held);
            if held.bytes.is_none() {
                held.bytes = Some(bytes());
            }
            held.used = used;
            drop(held);
            return blob;
        }
        let bytes = bytes();
        let blob = Arc::new(Blob {
            id,
            len: bytes.len(),
            origin: None,
            held: Mutex::new(Held {
                bytes: Some(bytes),
                used,
            }),
            reads: AtomicU64::new(0),
        });
        Self::put(&mut blobs, &blob);
        blob
    }

    /// The content `id` of `len` bytes, read from `origin` when it is loaded: the content the
    /// store holds already, held or not, or a new one holding nothing.
    fn released(&self, id: AssetId, len: usize, origin: Origin) -> Arc<Blob> {
        let mut blobs = lock(&self.blobs);
        if let Some(blob) = blobs.get(&id).and_then(Weak::upgrade) {
            return blob;
        }
        let blob = Arc::new(Blob {
            id,
            len,
            origin: Some(origin),
            held: Mutex::new(Held {
                bytes: None,
                used: 0,
            }),
            reads: AtomicU64::new(0),
        });
        Self::put(&mut blobs, &blob);
        blob
    }

    /// The content `id` of `len` bytes, held as `bytes` when given, read again from `origin`
    /// once released: the content the store holds already when that one has a source of its
    /// own (its bytes held again when given), or a new one. A content the store holds with no
    /// source of its own is read again by the path of the copy that loads it, which names no
    /// file for a computed content, so the computed content is then a blob apart, held until no
    /// copy names it.
    fn computed(
        &self,
        id: AssetId,
        len: usize,
        bytes: Option<Arc<[u8]>>,
        origin: Origin,
    ) -> Arc<Blob> {
        let used = self.tick();
        let mut blobs = lock(&self.blobs);
        let existing = blobs.get(&id).and_then(Weak::upgrade);
        if let Some(blob) = existing.as_ref().filter(|b| b.origin.is_some()) {
            if let Some(bytes) = bytes {
                let mut held = lock(&blob.held);
                if held.bytes.is_none() {
                    held.bytes = Some(bytes);
                }
                held.used = used;
            }
            return Arc::clone(blob);
        }
        let held = bytes.is_some();
        let blob = Arc::new(Blob {
            id,
            len,
            origin: Some(origin),
            held: Mutex::new(Held {
                bytes,
                used: if held { used } else { 0 },
            }),
            reads: AtomicU64::new(0),
        });
        if existing.is_none() {
            Self::put(&mut blobs, &blob);
        }
        blob
    }

    /// Adds `blob` to `blobs`. Contents no copy names any more leave the map each time it
    /// doubles.
    fn put(blobs: &mut BTreeMap<AssetId, Weak<Blob>>, blob: &Arc<Blob>) {
        if blobs.len() >= 16 && blobs.len().is_power_of_two() {
            blobs.retain(|_, b| b.strong_count() > 0);
        }
        blobs.insert(blob.id, Arc::downgrade(blob));
    }

    /// Whether `blob`'s bytes can be read again once released: from its own source, or from
    /// the store's.
    fn can_read_again(&self, blob: &Blob) -> bool {
        blob.origin.is_some() || lock(&self.source).is_some()
    }

    /// The contents some copy still names.
    fn live(&self) -> Vec<Arc<Blob>> {
        lock(&self.blobs)
            .values()
            .filter_map(Weak::upgrade)
            .collect()
    }
}

/// The deck's files by deck path, each content held once in a store the copies share.
#[derive(Clone, Default)]
pub struct Assets {
    paths: Arc<BTreeMap<String, Arc<Blob>>>,
    store: Arc<Store>,
}

/// The bytes of a file: borrowed from where they are kept, or shared with the store that
/// holds them.
#[derive(Debug, Clone)]
pub enum FileBytes<'a> {
    Borrowed(&'a [u8]),
    Shared(Arc<[u8]>),
}

impl Deref for FileBytes<'_> {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            FileBytes::Borrowed(b) => b,
            FileBytes::Shared(b) => b,
        }
    }
}

impl AsRef<[u8]> for FileBytes<'_> {
    fn as_ref(&self) -> &[u8] {
        self
    }
}

impl Assets {
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty set of files in the store `other` keeps its contents in: what it puts there is
    /// held once with `other`'s, released by the same clock and read again from the same source.
    pub fn sharing(other: &Assets) -> Self {
        Assets {
            paths: Arc::default(),
            store: Arc::clone(&other.store),
        }
    }

    /// Names `blob` at `path`, in this copy alone.
    fn name(&mut self, path: String, blob: Arc<Blob>) {
        Arc::make_mut(&mut self.paths).insert(path, blob);
    }

    /// Puts `bytes` at `path`, replacing what was there; returns their identity.
    pub fn insert(&mut self, path: String, bytes: Vec<u8>) -> AssetId {
        let id = AssetId::of(&bytes);
        let blob = self.store.blob(id, || Arc::from(bytes));
        self.name(path, blob);
        id
    }

    /// Puts at `path` the content `id` of `len` bytes, held by nothing until it is loaded,
    /// when it is read from `source` by `name` and checked against `id`. A content the store
    /// holds already is shared as it is.
    pub fn insert_released(
        &mut self,
        path: String,
        id: AssetId,
        len: usize,
        source: Arc<dyn AssetSource>,
        name: String,
    ) -> AssetId {
        let blob = self.store.released(id, len, Origin { source, name });
        self.name(path, blob);
        id
    }

    /// Puts at `path` the content `id` of `len` bytes computed from other files (a picture's
    /// corrections): held as `bytes` when given, and read again from `source` by `name`, which
    /// computes it again, when it is loaded while released. Returns `id`.
    pub fn insert_computed(
        &mut self,
        path: String,
        id: AssetId,
        len: usize,
        bytes: Option<Arc<[u8]>>,
        source: Arc<dyn AssetSource>,
        name: String,
    ) -> AssetId {
        let blob = self.store.computed(id, len, bytes, Origin { source, name });
        self.name(path, blob);
        id
    }

    /// Puts `bytes` at `path` where the store's source reads another content: the file as
    /// another build of the document has it, held while a copy names it, whatever the budget.
    /// Returns their identity.
    pub fn insert_held(&mut self, path: String, bytes: Vec<u8>) -> AssetId {
        let id = AssetId::of(&bytes);
        // Out of the store's contents, where a release would let go of it and an equal content
        // of the document would be held with it.
        let blob = Arc::new(Blob {
            id,
            len: bytes.len(),
            origin: None,
            held: Mutex::new(Held {
                bytes: Some(Arc::from(bytes)),
                used: 0,
            }),
            reads: AtomicU64::new(0),
        });
        self.name(path, blob);
        id
    }

    /// Puts at `path` the content `from` names at `from_path`, held or released as it is,
    /// without reading it; `None` when `from` names no file there, or names a released content
    /// another store holds with no source of its own. Two sets of files in one store share the
    /// content; across stores the content joins this one's.
    pub fn share(&mut self, path: String, from: &Assets, from_path: &str) -> Option<AssetId> {
        let blob = from.paths.get(from_path)?;
        let id = blob.id;
        let blob = if Arc::ptr_eq(&self.store, &from.store) {
            Arc::clone(blob)
        } else {
            let bytes = lock(&blob.held).bytes.clone();
            match (bytes, &blob.origin) {
                (Some(bytes), _) => self.store.blob(id, || bytes),
                (None, Some(origin)) => self.store.released(id, blob.len, origin.clone()),
                (None, None) => return None,
            }
        };
        self.name(path, blob);
        Some(id)
    }

    /// Removes the file at `path`.
    pub fn remove(&mut self, path: &str) -> Option<AssetId> {
        if !self.paths.contains_key(path) {
            return None;
        }
        Arc::make_mut(&mut self.paths).remove(path).map(|b| b.id)
    }

    /// The bytes at `path` while they are held.
    pub fn get(&self, path: &str) -> Option<Arc<[u8]>> {
        lock(&self.paths.get(path)?.held).bytes.clone()
    }

    /// The identity of the file at `path`.
    pub fn id(&self, path: &str) -> Option<AssetId> {
        self.paths.get(path).map(|b| b.id)
    }

    /// How many times the content at `path` was read from a source: a load of it while it was
    /// released.
    pub fn source_reads(&self, path: &str) -> Option<u64> {
        self.paths
            .get(path)
            .map(|b| b.reads.load(Ordering::Relaxed))
    }

    /// The length of the file at `path`, held or released.
    pub fn file_len(&self, path: &str) -> Option<usize> {
        self.paths.get(path).map(|b| b.len)
    }

    /// Whether the deck names a file at `path`, held or released.
    pub fn contains_key(&self, path: &str) -> bool {
        self.paths.contains_key(path)
    }

    /// The paths of the deck's files, in order.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.paths.keys().map(String::as_str)
    }

    /// The paths that start with `prefix`, in order, read from where they start.
    pub fn paths_under<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = &'a str> {
        under(&self.paths, prefix)
    }

    /// Every file whose bytes are held, by path in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Arc<[u8]>)> {
        self.paths.iter().filter_map(|(path, blob)| {
            let bytes = lock(&blob.held).bytes.clone()?;
            Some((path.as_str(), bytes))
        })
    }

    /// A copy of every file whose bytes are held, by path.
    pub fn to_map(&self) -> BTreeMap<String, Vec<u8>> {
        self.iter()
            .map(|(path, bytes)| (path.to_owned(), bytes.to_vec()))
            .collect()
    }

    /// How many paths name a file.
    pub fn len(&self) -> usize {
        self.paths.len()
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// How many distinct contents the paths name.
    pub fn distinct(&self) -> usize {
        self.named().len()
    }

    /// The distinct contents the paths name.
    fn named(&self) -> BTreeMap<AssetId, &Arc<Blob>> {
        self.paths.values().map(|b| (b.id, b)).collect()
    }

    /// The bytes of the contents the paths name that are held now, each counted once.
    pub fn retained_bytes(&self) -> usize {
        self.named()
            .values()
            .filter(|b| lock(&b.held).bytes.is_some())
            .map(|b| b.len)
            .sum()
    }

    /// The contents the store holds for every copy that shares it, and the bytes of those
    /// held now: what the copies keep together.
    pub fn store_held(&self) -> (usize, usize) {
        let live = self.store.live();
        let bytes = live
            .iter()
            .filter(|b| lock(&b.held).bytes.is_some())
            .map(|b| b.len)
            .sum();
        (live.len(), bytes)
    }

    /// Whether `other` keeps its contents in the same store.
    pub fn shares_store(&self, other: &Assets) -> bool {
        Arc::ptr_eq(&self.store, &other.store)
    }

    /// Bounds the bytes the store holds, for every copy that shares it, once a content is read
    /// from a source: before reading one, the least recently loaded contents that can be read
    /// again are released to make room for it, and a content that does not fit beside the
    /// contents that cannot is refused with [`AssetError::Limit`]. `None` lifts the bound.
    pub fn set_load_limit(&self, limit: Option<usize>) {
        *lock(&self.store.load_limit) = limit;
    }

    /// Lets the store release bytes that `source` can read again, for every copy that shares it.
    pub fn attach_source(&mut self, source: Arc<dyn AssetSource>) {
        *lock(&self.store.source) = Some(source);
    }

    /// The bytes at `path`, read again from the source when they were released; marks them
    /// as the most recently loaded in every copy.
    pub fn load(&self, path: &str) -> Result<Arc<[u8]>, AssetError> {
        let blob = self
            .paths
            .get(path)
            .ok_or_else(|| AssetError::Unknown(path.to_owned()))?;
        let used = self.store.tick();
        {
            let mut held = lock(&blob.held);
            if let Some(bytes) = held.bytes.clone() {
                held.used = used;
                return Ok(bytes);
            }
        }
        let (source, name) = match &blob.origin {
            Some(origin) => (Arc::clone(&origin.source), origin.name.as_str()),
            None => (
                lock(&self.store.source)
                    .clone()
                    .ok_or_else(|| AssetError::NoSource(path.to_owned()))?,
                path,
            ),
        };
        let limit = *lock(&self.store.load_limit);
        if let Some(limit) = limit {
            // Room for the content first: what can be read again is let go, least recently
            // loaded first, and a content that does not fit beside what cannot is refused.
            let room = limit
                .checked_sub(blob.len)
                .ok_or_else(|| AssetError::Limit {
                    path: path.to_owned(),
                    bound: limit,
                })?;
            self.release_to(room);
            if self.store_held().1 > room {
                return Err(AssetError::Limit {
                    path: path.to_owned(),
                    bound: limit,
                });
            }
        }
        // Read without holding a lock: the source may be slow.
        blob.reads.fetch_add(1, Ordering::Relaxed);
        let bytes = source.read(name).map_err(|message| AssetError::Read {
            path: path.to_owned(),
            message,
        })?;
        if AssetId::of(&bytes) != blob.id {
            return Err(AssetError::Changed {
                path: path.to_owned(),
            });
        }
        let mut held = lock(&blob.held);
        let bytes = held.bytes.get_or_insert_with(|| Arc::from(bytes)).clone();
        held.used = used;
        Ok(bytes)
    }

    /// Releases the least recently loaded contents of the store until the bytes it holds for
    /// every copy are at most `budget`; returns the bytes released. A content with no source
    /// to read it again, its own or the store's, is never released, and counts against the
    /// budget.
    pub fn release_to(&self, budget: usize) -> usize {
        let live = self.store.live();
        let mut retained = 0;
        let mut held: Vec<(u64, &Arc<Blob>)> = live
            .iter()
            .filter_map(|b| {
                let used = {
                    let h = lock(&b.held);
                    h.bytes.as_ref()?;
                    h.used
                };
                retained += b.len;
                self.store.can_read_again(b).then_some((used, b))
            })
            .collect();
        held.sort_by_key(|(used, b)| (*used, b.id));
        let mut released = 0;
        for (_, blob) in held {
            if retained <= budget {
                break;
            }
            lock(&blob.held).bytes = None;
            retained -= blob.len;
            released += blob.len;
        }
        released
    }
}

impl PartialEq for Assets {
    /// Two sets of files are equal when they name the same contents at the same paths; what is
    /// held and the source do not count.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.paths, &other.paths)
            || self.paths.len() == other.paths.len()
                && self
                    .paths
                    .iter()
                    .zip(other.paths.iter())
                    .all(|((p, a), (q, b))| p == q && a.id == b.id)
    }
}

impl Eq for Assets {}

impl fmt::Debug for Assets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map()
            .entries(
                self.paths
                    .iter()
                    .map(|(path, blob)| (path, format!("{} ({} bytes)", blob.id, blob.len))),
            )
            .finish()
    }
}

impl<P: Into<String>> FromIterator<(P, Vec<u8>)> for Assets {
    fn from_iter<I: IntoIterator<Item = (P, Vec<u8>)>>(iter: I) -> Self {
        let mut out = Assets::new();
        out.extend(iter);
        out
    }
}

impl<P: Into<String>> Extend<(P, Vec<u8>)> for Assets {
    fn extend<I: IntoIterator<Item = (P, Vec<u8>)>>(&mut self, iter: I) {
        for (path, bytes) in iter {
            self.insert(path.into(), bytes);
        }
    }
}

/// A deck's files by deck path, as a build reads them: its module sources and the files they
/// refer to.
pub trait DocumentFiles {
    /// The paths of the files, in order.
    fn paths(&self) -> Box<dyn Iterator<Item = &str> + '_>;

    /// The paths that start with `prefix`, in order. Files kept in order by path answer from
    /// where the prefix starts, without reading the paths before it.
    fn paths_under<'a>(&'a self, prefix: &'a str) -> Box<dyn Iterator<Item = &'a str> + 'a> {
        Box::new(self.paths().filter(move |p| p.starts_with(prefix)))
    }

    /// Whether there is a file at `path`.
    fn contains(&self, path: &str) -> bool;

    /// The bytes of the file at `path`, read again where they were released.
    fn read(&self, path: &str) -> Result<FileBytes<'_>, AssetError>;

    /// The identity of the file at `path`: what a caller keeps a value computed from its
    /// bytes by. Files that hold their identities answer without reading.
    fn id(&self, path: &str) -> Result<AssetId, AssetError> {
        Ok(AssetId::of(&self.read(path)?))
    }

    /// An empty set of files for the deck built from these to keep the files it refers to.
    fn assets(&self) -> Assets {
        Assets::new()
    }

    /// Puts the file at `path` into `assets`, which [`DocumentFiles::assets`] made.
    fn put(&self, path: &str, assets: &mut Assets) -> Result<AssetId, AssetError> {
        let bytes = self.read(path)?;
        Ok(assets.insert(path.to_owned(), bytes.to_vec()))
    }
}

impl DocumentFiles for BTreeMap<String, Vec<u8>> {
    fn paths(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        Box::new(self.keys().map(String::as_str))
    }

    fn paths_under<'a>(&'a self, prefix: &'a str) -> Box<dyn Iterator<Item = &'a str> + 'a> {
        Box::new(under(self, prefix))
    }

    fn contains(&self, path: &str) -> bool {
        self.contains_key(path)
    }

    fn read(&self, path: &str) -> Result<FileBytes<'_>, AssetError> {
        self.get(path)
            .map(|b| FileBytes::Borrowed(b))
            .ok_or_else(|| AssetError::Unknown(path.to_owned()))
    }
}

impl<T: DocumentFiles + ?Sized> DocumentFiles for &T {
    fn paths(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        (**self).paths()
    }

    fn paths_under<'a>(&'a self, prefix: &'a str) -> Box<dyn Iterator<Item = &'a str> + 'a> {
        (**self).paths_under(prefix)
    }

    fn contains(&self, path: &str) -> bool {
        (**self).contains(path)
    }

    fn read(&self, path: &str) -> Result<FileBytes<'_>, AssetError> {
        (**self).read(path)
    }

    fn id(&self, path: &str) -> Result<AssetId, AssetError> {
        (**self).id(path)
    }

    fn assets(&self) -> Assets {
        (**self).assets()
    }

    fn put(&self, path: &str, assets: &mut Assets) -> Result<AssetId, AssetError> {
        (**self).put(path, assets)
    }
}

/// The keys of `map` that start with `prefix`, in order, from the first key not before it.
pub fn under<'a, V>(
    map: &'a BTreeMap<String, V>,
    prefix: &'a str,
) -> impl Iterator<Item = &'a str> {
    map.range::<str, _>((Bound::Included(prefix), Bound::Unbounded))
        .map(|(k, _)| k.as_str())
        .take_while(move |k| k.starts_with(prefix))
}

/// Whether `name`, the name of a file or a folder without its endings, is one Windows keeps for a
/// device, in whatever letter case: a file of that name is not written there, the device is.
#[must_use]
pub fn is_device_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let numbered = |port: &str| {
        let number = name.strip_prefix(port);
        number.is_some_and(|n| n.len() == 1 && n.bytes().all(|b| b.is_ascii_digit()))
    };
    matches!(name.as_str(), "con" | "prn" | "aux" | "nul") || numbered("com") || numbered("lpt")
}

#[cfg(test)]
mod tests;
