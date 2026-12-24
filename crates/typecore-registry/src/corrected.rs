//! The corrected pictures a build computes: a picture whose `corrections` name no `picture`
//! of their own draws the one computed from its original
//! ([`typecore_image::corrections::correct_file`]), named by
//! [`rels::corrected_path`] and put into the document's assets.
//!
//! **Memory and edits.** The picture's bytes are held by the document's asset store like any other
//! file of the document, under its budget and released least recently loaded first. [`Bakes`]
//! remembers what each computation made, by the original's identity and the corrections: the
//! picture's identity and length, a weak reference to its bytes, and the bytes themselves for
//! the most recently used pictures, at most [`BAKE_BUDGET`] bytes beside the one used last. A
//! build that names a picture an earlier build computed takes it from the store, held or
//! released, without computing it, so an edit that changes no correction computes nothing and
//! an edit of one picture's corrections computes that picture once. A picture the store
//! released is loaded again from the bytes [`Bakes`] holds, and computed again from its
//! original ([`Recompute`]) only when they were released too. A full build drops what it did
//! not name: [`Bakes`] holds at most one entry per corrected picture of the last full build.
//!
//! **Off the build's thread.** An owner that edits a document live sets its bakes deferred
//! ([`Bakes::set_deferred`]): a build that would compute a picture puts in its place, at the
//! same path, a provisional picture (the original reduced toward [`PREVIEW_SIZE`] and corrected
//! with the picture's corrections) and records a [`PendingBake`]. The provisional picture is made
//! once, by the first build that puts the picture off; the builds after it take it again until the
//! picture is computed or fails, so an edit elsewhere in the document makes none. Every deferred build
//! records again each picture it still puts off. The owner runs each one off the build's thread
//! ([`PendingBake::run`]) and builds again: the computation counts as landed ([`Bakes::landed`]),
//! so that build, of unchanged inputs, takes the picture without computing it rather than returning
//! the build before. A document written as a package holds the computed pictures only:
//! [`complete_bakes`] replaces every provisional picture of a document before it is written.
//!
//! **A provisional picture offered.** An owner that previews corrections while they are edited
//! decodes the original once ([`provisional_preview`]) and can make the provisional picture of
//! the values it writes from it ([`provisional_picture`]), off the build's thread or before the
//! edit; [`Bakes::offer_provisional`] hands it to the next build, which takes it in place of
//! decoding the original again. The two functions are the ones a build makes its own with, so
//! the picture taken is the picture the build would make, byte for byte.
//!
//! **A copy of the document beside it.** The builds of a copy (a data row's values shown in the
//! document) take their pictures through a fork ([`Bakes::fork`]), which keeps to what these do:
//! where these put a computation off, the fork shows the provisional picture made for it and
//! computes nothing, and takes the picture once these have computed it.
//!
//! **An original that cannot be read.** A computation whose original cannot be read counts as
//! landed like a failed one, and the builds after it report the picture as not made without
//! reading the original again, until an owner says a file changed
//! ([`Bakes::forget_unreadable`]), so the build that meets the failure shows its diagnostic.
//!
//! Bound of the provisional pictures: at most one a corrected picture the last full build named
//! and put off, each a PNG of the original halved to the smallest size still at least
//! [`PREVIEW_SIZE`]: at most the pixel budget an original is decoded at (48 MiB of RGBA), the
//! original's own size when a side of it is under twice [`PREVIEW_SIZE`]'s, and a quarter of the
//! budget once halved; the document's asset store holds the same bytes as that picture's
//! source, so they are held once. Each goes when its picture is computed or fails, or a full
//! build no longer names it. An offered picture is held until the next build ends: one.

use std::collections::HashMap;
use std::error::Error;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use typecore_image::Pixels;
use typecore_image::corrections::{CorrectError, Corrections, Preview, correct_file, encode_png};
use typecore_model::assets::{AssetError, AssetId, AssetSource, Assets, DocumentFiles};

use crate::rels;

/// The bytes of corrected pictures [`Bakes`] holds beside the one used last: a picture at the
/// pixel budget of `typecore-image` (4096 by 3072, 48 MiB of RGBA) fits as a PNG, with room
/// for smaller ones.
pub const BAKE_BUDGET: usize = 64 * 1024 * 1024;

/// What a corrected picture is kept by: its original's identity and the corrections.
type Key = (AssetId, Corrections);

/// What one computation made: the picture's identity and length, its bytes while some store
/// holds them, the bytes held here while they fit the budget, the last build that named it and
/// when it was last used.
#[derive(Clone)]
struct Entry {
    id: AssetId,
    len: usize,
    bytes: Weak<[u8]>,
    held: Option<Arc<[u8]>>,
    named: u64,
    used: u64,
}

/// The size a provisional picture is corrected at, at least, where the original is larger:
/// what a picture is drawn at on a common screen.
pub const PREVIEW_SIZE: (u32, u32) = (1920, 1080);

/// The preview a build's provisional picture of the picture file `bytes` is corrected from:
/// [`Preview::new`] for [`PREVIEW_SIZE`].
///
/// # Errors
///
/// [`CorrectError`] for a file that does not decode or a picture that takes no corrections.
pub fn provisional_preview(bytes: &[u8]) -> Result<Preview, CorrectError> {
    let (width, height) = PREVIEW_SIZE;
    Preview::new(bytes, width, height)
}

/// The provisional picture of `pixels`, a [`provisional_preview`] corrected
/// ([`Preview::correct`]): the PNG a build puts in place of the computed picture.
///
/// # Errors
///
/// [`CorrectError::Encode`] when the PNG cannot be written.
pub fn provisional_picture(pixels: &Pixels) -> Result<Vec<u8>, CorrectError> {
    encode_png(pixels.width, pixels.height, &pixels.to_rgba8())
}

struct Cache {
    /// Whether a build puts provisional pictures in place of those it would compute.
    deferred: bool,
    /// The pictures deferred builds put off, by key, until an owner takes them.
    pending: Vec<PendingBake>,
    /// The provisional pictures deferred builds put in place of those they put off, by key, and
    /// the last build that named them: kept until the picture is computed or fails, or a full
    /// build no longer names it.
    provisional: HashMap<Key, (Arc<[u8]>, u64)>,
    /// The provisional picture an owner offered for the next build, until a build takes it or
    /// ends.
    offered: Option<(Key, Arc<[u8]>)>,
    /// How many pictures put off were computed or failed since the first build: a build after
    /// one of them lands takes it, where a build of the same inputs would otherwise be the
    /// build before.
    landed: u64,
    entries: HashMap<Key, Entry>,
    /// The pictures whose computation failed, why, and the last build that named them: a
    /// refused picture is not decoded again by the next build.
    failed: HashMap<Key, (String, u64)>,
    /// The pictures whose original could not be read, why, and the last build that named them:
    /// reported without reading it again until an owner says a file changed.
    unreadable: HashMap<Key, (String, u64)>,
    /// The build naming pictures now, counted from the first.
    build: u64,
    /// The pictures computed so far.
    computed: u64,
    /// The provisional pictures made so far.
    previewed: u64,
    /// Orders the entries by their last use.
    clock: u64,
    /// The bytes the entries hold.
    held: usize,
    /// The most bytes the entries hold beside the one used last.
    budget: usize,
    /// The bakes these were forked from, asked for each picture these hold nothing of.
    from: Option<Bakes>,
    /// Whether what the builds put off is recorded for an owner of these to compute.
    records: bool,
}

impl Default for Cache {
    fn default() -> Self {
        Self {
            deferred: false,
            pending: Vec::new(),
            provisional: HashMap::new(),
            offered: None,
            landed: 0,
            entries: HashMap::new(),
            failed: HashMap::new(),
            unreadable: HashMap::new(),
            build: 0,
            computed: 0,
            previewed: 0,
            clock: 0,
            held: 0,
            budget: BAKE_BUDGET,
            from: None,
            records: true,
        }
    }
}

impl Cache {
    /// Whether the picture of `key` was computed or failed, so no build computes it.
    fn knows(&self, key: &Key) -> bool {
        self.entries.contains_key(key)
            || self.failed.contains_key(key)
            || self.unreadable.contains_key(key)
    }

    /// The picture of `key` was computed or failed: its provisional picture goes, and a build
    /// that put it off is told it has landed.
    fn land(&mut self, key: &Key) {
        if self.provisional.remove(key).is_some() {
            self.landed += 1;
        }
    }

    fn tick(&mut self) -> u64 {
        self.clock += 1;
        self.clock
    }

    /// The bytes of `key`'s picture, held here or by some store, marked as used now; `None`
    /// when both released them.
    fn take(&mut self, key: &Key) -> Option<Arc<[u8]>> {
        let used = self.tick();
        let e = self.entries.get_mut(key)?;
        e.used = used;
        let bytes = e.held.clone().or_else(|| e.bytes.upgrade())?;
        self.hold(key, &bytes);
        Some(bytes)
    }

    /// Holds `bytes` for `key`, then releases the bytes of the least recently used other
    /// entries until what is held fits the budget beside `key`'s.
    fn hold(&mut self, key: &Key, bytes: &Arc<[u8]>) {
        let Some(e) = self.entries.get_mut(key) else {
            return;
        };
        if e.held.is_none() {
            e.held = Some(Arc::clone(bytes));
            self.held += bytes.len();
        }
        let own = bytes.len();
        while self.held > self.budget.saturating_add(own) {
            let Some(oldest) = self
                .entries
                .iter()
                .filter(|(k, e)| *k != key && e.held.is_some())
                .min_by_key(|(_, e)| e.used)
                .map(|(k, _)| *k)
            else {
                return;
            };
            if let Some(released) = self.entries.get_mut(&oldest).and_then(|e| e.held.take()) {
                self.held -= released.len();
            }
        }
    }
}

/// The corrected pictures computed by the builds that share it ([`SlideMemo`] keeps one for
/// the builds of one document): at most one entry per picture the last full build named, each an
/// identity, a length and a weak reference, and the bytes of the most recently used pictures
/// to a budget ([`BAKE_BUDGET`] by default) beside the one used last.
#[derive(Clone, Default)]
pub struct Bakes {
    cache: Arc<Mutex<Cache>>,
}

impl fmt::Debug for Bakes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Bakes")
            .field("held", &self.held())
            .field("computed", &self.computed())
            .finish()
    }
}

/// Why a corrected picture could not be made.
#[derive(Debug)]
pub enum BakeError {
    /// The original could not be read.
    Original(AssetError),
    /// The original could not be corrected.
    Correct(CorrectError),
    /// An earlier build or computation could not read or correct the same original with the
    /// same corrections, for the reason it gives.
    Failed(String),
}

impl fmt::Display for BakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Original(e) => e.fmt(f),
            Self::Correct(e) => e.fmt(f),
            Self::Failed(why) => f.write_str(why),
        }
    }
}

impl Error for BakeError {}

/// A corrected picture as a build takes it: its identity and length, and its bytes when some
/// store still holds them or it was computed now.
struct Baked {
    id: AssetId,
    len: usize,
    bytes: Option<Arc<[u8]>>,
}

impl Bakes {
    fn lock(&self) -> MutexGuard<'_, Cache> {
        // Every entry is whole between two statements, also when a thread panicked.
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The pictures computed so far by the builds that share these bakes.
    #[must_use]
    pub fn computed(&self) -> u64 {
        self.lock().computed
    }

    /// The provisional pictures deferred builds made so far, each from its original.
    #[must_use]
    pub fn previewed(&self) -> u64 {
        self.lock().previewed
    }

    /// How many pictures deferred builds put off have been computed, or have failed, since the
    /// first build: what an owner's build of unchanged inputs compares to tell that it has a
    /// picture to take. A fork has it computed by the bakes it came from, so it first takes from
    /// them each picture it shows provisionally that has landed there.
    #[must_use]
    pub fn landed(&self) -> u64 {
        let shown: Vec<Key> = {
            let cache = self.lock();
            match &cache.from {
                Some(_) => cache.provisional.keys().copied().collect(),
                None => return cache.landed,
            }
        };
        for key in &shown {
            self.learn(key);
        }
        self.lock().landed
    }

    /// Bakes holding at most `budget` bytes beside the picture used last; the default holds
    /// [`BAKE_BUDGET`].
    #[must_use]
    pub fn with_budget(budget: usize) -> Self {
        let cache = Cache {
            budget,
            ..Cache::default()
        };
        Self {
            cache: Arc::new(Mutex::new(cache)),
        }
    }

    /// Bakes of their own for the builds of a copy of the document beside it: they put off what
    /// these put off, and take from these each picture they hold nothing of, the computed one or
    /// the provisional one shown until it is, whose bytes both share. What they put off is no
    /// one's to compute ([`Bakes::take_pending`] answers nothing): these have it computed, unless
    /// the copy's owner computes its own ([`Bakes::record_pending`]).
    /// Nothing the copy's builds compute, put off or drop reaches these.
    #[must_use]
    pub fn fork(&self) -> Self {
        let fork = {
            let cache = self.lock();
            Cache {
                deferred: cache.deferred,
                landed: cache.landed,
                budget: cache.budget,
                from: Some(self.clone()),
                records: false,
                ..Cache::default()
            }
        };
        Self {
            cache: Arc::new(Mutex::new(fork)),
        }
    }

    /// Takes what the bakes these were forked from hold of `key`'s picture, where these know
    /// nothing of it: the computed picture or why it failed, else its provisional picture.
    fn learn(&self, key: &Key) {
        let from = {
            let cache = self.lock();
            match &cache.from {
                Some(from) if !cache.knows(key) => from.clone(),
                _ => return,
            }
        };
        // One lock at a time: the builds of the document beside take pictures meanwhile.
        let (entry, failed, unreadable, provisional) = {
            let cache = from.lock();
            (
                cache.entries.get(key).cloned(),
                cache.failed.get(key).map(|(why, _)| why.clone()),
                cache.unreadable.get(key).map(|(why, _)| why.clone()),
                cache.provisional.get(key).map(|(b, _)| Arc::clone(b)),
            )
        };
        let mut cache = self.lock();
        let build = cache.build;
        if let Some(entry) = entry {
            let bytes = entry.held.clone().or_else(|| entry.bytes.upgrade());
            let used = cache.tick();
            cache.entries.insert(
                *key,
                Entry {
                    held: None,
                    named: build,
                    used,
                    ..entry
                },
            );
            if let Some(bytes) = bytes {
                cache.hold(key, &bytes);
            }
            cache.land(key);
        } else if let Some(why) = failed {
            cache.failed.insert(*key, (why, build));
            cache.land(key);
        } else if let Some(why) = unreadable {
            cache.unreadable.insert(*key, (why, build));
            cache.land(key);
        } else if let Some(bytes) = provisional {
            cache.provisional.entry(*key).or_insert((bytes, build));
        }
    }

    /// Makes the builds from now on put a provisional picture in place of each picture they
    /// would compute and record it as a [`PendingBake`] (`true`), or compute it (`false`, the
    /// default).
    pub fn set_deferred(&self, deferred: bool) {
        self.lock().deferred = deferred;
    }

    /// Records from now on what the deferred builds of a fork put off: its copy of the document
    /// is edited, so it puts off pictures the bakes it was forked from know nothing of.
    pub fn record_pending(&self) {
        self.lock().records = true;
    }

    /// The pictures deferred builds put off since the last call, each once: run each off the
    /// build's thread ([`PendingBake::run`]) and build again.
    #[must_use]
    pub fn take_pending(&self) -> Vec<PendingBake> {
        std::mem::take(&mut self.lock().pending)
    }

    /// Hands the next build `picture` as the provisional picture of the original `original`
    /// identifies (its identity in the document's assets) with `corrections`: the build that puts
    /// that picture off takes it in place of making it from the original. `picture` is
    /// [`provisional_picture`] of [`provisional_preview`] of the original corrected with
    /// `corrections`; it replaces an earlier offer and is dropped when the next build ends.
    pub fn offer_provisional(
        &self,
        original: AssetId,
        corrections: Corrections,
        picture: Arc<[u8]>,
    ) {
        self.lock().offered = Some(((original, corrections), picture));
    }

    /// Lets the builds from now on read again the originals that could not be read: what an
    /// owner calls when it builds with a file changed.
    pub fn forget_unreadable(&self) {
        self.lock().unreadable.clear();
    }

    /// The pictures remembered for the next build.
    #[must_use]
    pub fn held(&self) -> usize {
        self.lock().entries.len()
    }

    /// The bytes of the pictures held here.
    #[must_use]
    pub fn held_bytes(&self) -> usize {
        self.lock().held
    }

    /// Starts a build: what it names is kept by [`Bakes::finish`].
    pub fn begin(&self) {
        self.lock().build += 1;
    }

    /// Ends a full build: what it did not name is dropped.
    pub fn finish(&self) {
        let mut cache = self.lock();
        let build = cache.build;
        cache.entries.retain(|_, e| e.named == build);
        cache.failed.retain(|_, (_, named)| *named == build);
        cache.provisional.retain(|_, (_, named)| *named == build);
        cache.unreadable.retain(|_, (_, named)| *named == build);
        cache.offered = None;
        cache.held = cache
            .entries
            .values()
            .filter_map(|e| e.held.as_ref())
            .map(|b| b.len())
            .sum();
    }

    /// The corrected picture of the original `original` identifies: remembered from an
    /// earlier computation, or computed now from the bytes `read` gives.
    fn bake<B: AsRef<[u8]>>(
        &self,
        original: AssetId,
        corrections: &Corrections,
        read: impl FnOnce() -> Result<B, AssetError>,
    ) -> Result<Baked, BakeError> {
        let key = (original, *corrections);
        self.learn(&key);
        {
            let mut cache = self.lock();
            let build = cache.build;
            if let Some(e) = cache.entries.get_mut(&key) {
                e.named = build;
                let (id, len) = (e.id, e.len);
                let bytes = cache.take(&key);
                return Ok(Baked { id, len, bytes });
            }
            if let Some((why, named)) = cache.failed.get_mut(&key) {
                *named = build;
                return Err(BakeError::Failed(why.clone()));
            }
            if let Some((why, named)) = cache.unreadable.get_mut(&key) {
                *named = build;
                return Err(BakeError::Failed(why.clone()));
            }
        }
        self.compute(original, corrections, read)
    }

    /// The corrected picture of the original `original` identifies, computed now from the bytes
    /// `read` gives and remembered; a failure is remembered too.
    fn compute<B: AsRef<[u8]>>(
        &self,
        original: AssetId,
        corrections: &Corrections,
        read: impl FnOnce() -> Result<B, AssetError>,
    ) -> Result<Baked, BakeError> {
        let key = (original, *corrections);
        // Computed without the lock: another build may take other pictures meanwhile.
        let bytes = read().map_err(|e| {
            let mut cache = self.lock();
            let build = cache.build;
            cache.unreadable.insert(key, (e.to_string(), build));
            cache.land(&key);
            BakeError::Original(e)
        })?;
        let bytes: Arc<[u8]> = match correct_file(bytes.as_ref(), corrections) {
            Ok(bytes) => Arc::from(bytes),
            Err(e) => {
                let mut cache = self.lock();
                let build = cache.build;
                cache.failed.insert(key, (e.to_string(), build));
                cache.land(&key);
                return Err(BakeError::Correct(e));
            }
        };
        let id = AssetId::of(&bytes);
        let mut cache = self.lock();
        cache.computed += 1;
        cache.land(&key);
        let named = cache.build;
        let used = cache.tick();
        if let Some(old) = cache.entries.insert(
            key,
            Entry {
                id,
                len: bytes.len(),
                bytes: Arc::downgrade(&bytes),
                held: None,
                named,
                used,
            },
        ) && let Some(held) = old.held
        {
            cache.held -= held.len();
        }
        cache.hold(&key, &bytes);
        Ok(Baked {
            id,
            len: bytes.len(),
            bytes: Some(bytes),
        })
    }
}

impl Bakes {
    /// Whether a build would compute the picture of `original` and `corrections`: no
    /// computation of it is remembered, done or failed.
    fn unknown(&self, original: AssetId, corrections: &Corrections) -> bool {
        let key = (original, *corrections);
        self.learn(&key);
        !self.lock().knows(&key)
    }

    /// The picture a deferred build shows in place of the one it puts off: the original
    /// corrected with `corrections` at its [`provisional_preview`], as a PNG, made by the first
    /// build that puts it off (or offered for it) and taken again by the builds after it until
    /// it is computed or fails.
    fn provisional<B: AsRef<[u8]>>(
        &self,
        original: AssetId,
        corrections: &Corrections,
        read: impl FnOnce() -> Result<B, AssetError>,
    ) -> Result<Arc<[u8]>, BakeError> {
        let key = (original, *corrections);
        {
            let mut cache = self.lock();
            let build = cache.build;
            if let Some((bytes, named)) = cache.provisional.get_mut(&key) {
                *named = build;
                return Ok(Arc::clone(bytes));
            }
            if cache.offered.as_ref().is_some_and(|(k, _)| *k == key)
                && let Some((_, bytes)) = cache.offered.take()
            {
                cache.provisional.insert(key, (Arc::clone(&bytes), build));
                return Ok(bytes);
            }
        }
        let bytes = read().map_err(BakeError::Original)?;
        let pixels = provisional_preview(bytes.as_ref())
            .and_then(|preview| preview.correct(corrections))
            .map_err(|e| {
                let mut cache = self.lock();
                let build = cache.build;
                cache.failed.insert(key, (e.to_string(), build));
                BakeError::Correct(e)
            })?;
        let png: Arc<[u8]> = Arc::from(provisional_picture(&pixels).map_err(BakeError::Correct)?);
        let mut cache = self.lock();
        cache.previewed += 1;
        let build = cache.build;
        cache.provisional.insert(key, (Arc::clone(&png), build));
        Ok(png)
    }

    /// Records `pending` once; a fork whose owner computes none records nothing, as the bakes it
    /// was forked from have the picture computed.
    fn defer(&self, pending: PendingBake) {
        let mut cache = self.lock();
        if !cache.records {
            return;
        }
        let key = (pending.id, pending.corrections);
        if !cache.pending.iter().any(|p| (p.id, p.corrections) == key) {
            cache.pending.push(pending);
        }
    }

    /// The bytes of the corrected picture the original `original` identifies makes with
    /// `corrections`, for a store that released it: held here or by another store, or computed
    /// again from the bytes `read` gives and held.
    fn reload<B: AsRef<[u8]>>(
        &self,
        original: AssetId,
        corrections: &Corrections,
        read: impl FnOnce() -> Result<B, AssetError>,
    ) -> Result<Arc<[u8]>, BakeError> {
        let key = (original, *corrections);
        if let Some(bytes) = self.lock().take(&key) {
            return Ok(bytes);
        }
        let bytes = read().map_err(BakeError::Original)?;
        let bytes: Arc<[u8]> =
            Arc::from(correct_file(bytes.as_ref(), corrections).map_err(BakeError::Correct)?);
        let mut cache = self.lock();
        cache.computed += 1;
        cache.hold(&key, &bytes);
        Ok(bytes)
    }
}

/// A corrected picture a deferred build put off computing: computed by [`PendingBake::run`], on
/// any thread, into the bakes it came from, where the next build takes it.
#[derive(Clone)]
pub struct PendingBake {
    /// The original alone, in the store of the document's assets.
    original: Assets,
    path: String,
    /// The original's identity.
    id: AssetId,
    corrections: Corrections,
    bakes: Bakes,
}

impl fmt::Debug for PendingBake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PendingBake")
            .field("original", &self.path)
            .field("corrections", &self.corrections)
            .finish()
    }
}

impl PendingBake {
    /// The document path of the original the picture is computed from.
    #[must_use]
    pub fn original(&self) -> &str {
        &self.path
    }

    /// The corrections the picture is computed with.
    #[must_use]
    pub fn corrections(&self) -> &Corrections {
        &self.corrections
    }

    /// Computes the picture and keeps it in the bakes it came from, unless a build or another
    /// run computed it meanwhile. The work is one [`correct_file`]; it reads the original
    /// through the document's asset store and touches nothing else, so it can run on any thread.
    ///
    /// # Errors
    ///
    /// [`BakeError`] when the original cannot be read or corrected.
    pub fn run(&self) -> Result<(), BakeError> {
        if !self.bakes.unknown(self.id, &self.corrections) {
            return Ok(());
        }
        self.bakes
            .compute(self.id, &self.corrections, || {
                self.original.load(&self.path)
            })
            .map(|_| ())
    }
}

/// A provisional picture's bytes, for the store to read again once released.
struct Provisional(Arc<[u8]>);

impl AssetSource for Provisional {
    fn read(&self, _name: &str) -> Result<Vec<u8>, String> {
        Ok(self.0.to_vec())
    }
}

/// Replaces in `assets` every corrected picture that is provisional (a deferred build's) by the
/// computed one, taken from `bakes` or computed now; returns how many it replaced. What writes
/// a document as a package calls it first, so the package holds the computed pictures only.
///
/// # Errors
///
/// [`BakeError`] for a picture that cannot be computed.
pub fn complete_bakes(assets: &mut Assets, bakes: &Bakes) -> Result<usize, BakeError> {
    let corrected: Vec<(String, String, Corrections)> = assets
        .paths()
        .filter_map(|path| {
            let (original, c) = rels::corrected_from(path)?;
            Some((path.to_string(), original.to_string(), c))
        })
        .collect();
    let mut replaced = 0;
    for (path, original, c) in corrected {
        let Some(id) = assets.id(&original) else {
            continue;
        };
        let known = {
            let cache = bakes.lock();
            cache.entries.get(&(id, c)).map(|e| e.id)
        };
        if known.is_some() && known == assets.id(&path) {
            continue;
        }
        let store = &*assets;
        let baked = match known {
            Some(_) => bakes.bake(id, &c, || store.load(&original))?,
            None => bakes.compute(id, &c, || store.load(&original))?,
        };
        let bytes = match baked.bytes {
            Some(bytes) => bytes,
            None => bakes.reload(id, &c, || store.load(&original))?,
        };
        let source = recompute(assets, &original, id, &c, bakes);
        assets.insert_computed(path.clone(), baked.id, baked.len, Some(bytes), source, path);
        replaced += 1;
    }
    Ok(replaced)
}

/// The source a corrected picture of `original` (a path of `assets`) is read again from.
fn recompute(
    assets: &Assets,
    original: &str,
    id: AssetId,
    corrections: &Corrections,
    bakes: &Bakes,
) -> Arc<dyn AssetSource> {
    let mut alone = Assets::sharing(assets);
    alone.share(original.to_string(), assets, original);
    Arc::new(Recompute {
        original: alone,
        path: original.to_string(),
        id,
        corrections: *corrections,
        bakes: bakes.clone(),
    })
}

/// Where the asset store reads a corrected picture again once released: the bytes [`Bakes`]
/// holds, or computed again from its original, which the store reads again where it reads the
/// document's files.
struct Recompute {
    /// The original alone, in the store of the document's assets.
    original: Assets,
    path: String,
    /// The original's identity.
    id: AssetId,
    corrections: Corrections,
    bakes: Bakes,
}

impl AssetSource for Recompute {
    fn read(&self, _name: &str) -> Result<Vec<u8>, String> {
        self.bakes
            .reload(self.id, &self.corrections, || {
                self.original.load(&self.path)
            })
            .map(|bytes| bytes.to_vec())
            .map_err(|e| e.to_string())
    }
}

/// Puts into `assets` at `path` the corrected picture of the document file `original` with
/// `corrections`, taken from the store when `bakes` remembers it, computed now otherwise. An
/// original `files` does not hold puts nothing; the caller reports it where the picture's layer
/// refers to it.
///
/// # Errors
///
/// [`BakeError`] for a picture that cannot be made, which the caller reports naming it.
pub fn put_corrected(
    assets: &mut Assets,
    files: &dyn DocumentFiles,
    bakes: &Bakes,
    path: &str,
    original: &str,
    corrections: &Corrections,
) -> Result<(), BakeError> {
    let Ok(id) = files.put(original, assets) else {
        return Ok(());
    };
    let deferred = bakes.lock().deferred;
    if deferred && bakes.unknown(id, corrections) {
        let bytes = bakes.provisional(id, corrections, || files.read(original))?;
        let mut alone = Assets::sharing(assets);
        alone.share(original.to_string(), assets, original);
        bakes.defer(PendingBake {
            original: alone,
            path: original.to_string(),
            id,
            corrections: *corrections,
            bakes: bakes.clone(),
        });
        assets.insert_computed(
            path.to_string(),
            AssetId::of(&bytes),
            bytes.len(),
            Some(Arc::clone(&bytes)),
            Arc::new(Provisional(bytes)),
            path.to_string(),
        );
        return Ok(());
    }
    let baked = bakes.bake(id, corrections, || files.read(original))?;
    let source = recompute(assets, original, id, corrections, bakes);
    assets.insert_computed(
        path.to_string(),
        baked.id,
        baked.len,
        baked.bytes,
        source,
        path.to_string(),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of one pixel, (200, 120, 40) opaque.
    const PIXEL: [u8; 70] = [
        137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6,
        0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 56, 81, 161, 241, 31,
        0, 5, 220, 2, 104, 136, 146, 152, 241, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
    ];

    fn read() -> Result<&'static [u8], AssetError> {
        Ok(&PIXEL)
    }

    /// The bytes held stay within the budget beside the picture used last: a released picture
    /// whose bytes are still held loads without computing, one past the budget is computed
    /// again once.
    #[test]
    fn held_bytes_stay_within_the_budget_beside_the_picture_used_last() {
        let bakes = Bakes::with_budget(0);
        let original = AssetId::of(&PIXEL);
        let a = Corrections {
            brightness: 20_000,
            ..Corrections::NEUTRAL
        };
        let b = Corrections {
            brightness: 40_000,
            ..Corrections::NEUTRAL
        };
        bakes.begin();
        let first = bakes.bake(original, &a, read).unwrap();
        drop(first);
        let second = bakes.bake(original, &b, read).unwrap();
        let len = second.len;
        drop(second);
        assert_eq!(bakes.computed(), 2);
        assert_eq!(bakes.held(), 2, "both remembered");
        assert_eq!(
            bakes.held_bytes(),
            len,
            "only the picture used last is held"
        );
        // The picture used last loads from what is held; the other is computed again.
        bakes.reload(original, &b, read).unwrap();
        assert_eq!(bakes.computed(), 2);
        bakes.reload(original, &a, read).unwrap();
        assert_eq!(bakes.computed(), 3);
        // A budget the pictures fit holds both.
        let roomy = Bakes::with_budget(1 << 20);
        roomy.begin();
        drop(roomy.bake(original, &a, read).unwrap());
        drop(roomy.bake(original, &b, read).unwrap());
        roomy.reload(original, &a, read).unwrap();
        roomy.reload(original, &b, read).unwrap();
        assert_eq!(roomy.computed(), 2);
        // A full build that names neither drops them and their bytes.
        roomy.begin();
        roomy.finish();
        assert_eq!((roomy.held(), roomy.held_bytes()), (0, 0));
    }

    /// A fork takes a computed picture and the provisional one of a computation put off without
    /// making either, takes the picture put off once it is computed, and leaves the bakes it came
    /// from as they were.
    #[test]
    fn a_fork_takes_the_pictures_made_and_gives_nothing_back() {
        let bakes = Bakes::default();
        let original = AssetId::of(&PIXEL);
        let bright = |brightness| Corrections {
            brightness,
            ..Corrections::NEUTRAL
        };
        let (made, put_off, own) = (bright(20_000), bright(40_000), bright(60_000));
        bakes.begin();
        let first = bakes.bake(original, &made, read).unwrap();
        bakes.set_deferred(true);
        let shown = bakes.provisional(original, &put_off, read).unwrap();
        bakes.finish();
        let before = (bakes.computed(), bakes.previewed(), bakes.landed());

        let fork = bakes.fork();
        fork.begin();
        assert!(!fork.unknown(original, &made));
        let taken = fork.bake(original, &made, read).unwrap();
        assert_eq!((taken.id, taken.len), (first.id, first.len));
        assert!(fork.unknown(original, &put_off), "put off there and here");
        let provisional = fork.provisional(original, &put_off, read).unwrap();
        assert!(Arc::ptr_eq(&provisional, &shown), "the same bytes");
        assert!(fork.unknown(original, &own));
        fork.provisional(original, &own, read).unwrap();
        let put_off_here = || PendingBake {
            original: Assets::default(),
            path: "pixel.png".into(),
            id: original,
            corrections: own,
            bakes: fork.clone(),
        };
        fork.defer(put_off_here());
        assert!(fork.take_pending().is_empty(), "it computes none");
        fork.record_pending();
        fork.defer(put_off_here());
        assert_eq!(fork.take_pending().len(), 1, "an edited copy's own");
        fork.finish();
        assert_eq!((fork.computed(), fork.previewed()), (0, 1), "its own alone");
        assert_eq!(
            (bakes.computed(), bakes.previewed(), bakes.landed()),
            before
        );
        assert!(bakes.unknown(original, &own) && bakes.held() == 1);

        // Computed there: told here before the next build, which takes it.
        let told = fork.landed();
        assert_eq!(fork.landed(), told, "nothing landed");
        bakes.bake(original, &put_off, read).unwrap();
        assert_eq!(fork.landed(), told + 1);
        assert_eq!(fork.landed(), told + 1, "told once");
        fork.begin();
        assert!(!fork.unknown(original, &put_off));
        fork.finish();
        assert_eq!(fork.computed(), 0);
    }
}
