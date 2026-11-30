// Font family names are mixed-case proper nouns rather than code identifiers.
#![allow(clippy::doc_markdown)]

//! The faces a host supplies as an index: step 3 of the chain a deck is measured and drawn
//! through, beside the faces installed on the machine, for builds that cannot read a font
//! folder themselves (`docs/design/embedding.md` 「글꼴」).
//!
//! A page that runs the wasm build cannot walk the machine's font folders, and indexing
//! thousands of files from bytes it does not have would not be possible anyway. The host
//! reads the folders itself and hands the build an index of faces, one [`HostedFace`] per face
//! of every file: the family names the face answers to, its style, the file that holds it
//! (an opaque identifier, a URL in a browser) and its place in a collection. The bytes of a
//! file are fetched when text first asks for one of its faces and handed over with
//! [`HostedFonts::supply`].
//!
//! **Which names they answer.** Exactly the names [`crate::installed`] answers, by the same
//! rule: only the families a deck names, never a substitute the chain adds, so a substitution
//! draws alike with and without hosted faces. A family is looked up by
//! [`normalize_font_name`], so a deck's spelling of it (`Malgun Gothic`, `malgun-gothic`)
//! finds the entry however the host spelled it. Of the faces carrying one name the regular
//! slot goes to the weight nearest 400 and the bold slot to the one nearest 700, an italic
//! face losing either tie, and of two equally near the later entry wins; the host orders its
//! index so the face it prefers comes last. A face the host describes as the installed
//! listing of a folder describes ([`HostedFace::from_font_bytes`]) is therefore chosen as the
//! same file is chosen from that folder.
//!
//! **A face that has not arrived.** A lookup whose face is held in a file that has not been
//! supplied answers that it is waiting ([`HostedLookup::Waiting`]) and lists the file in
//! [`HostedFonts::pending`]; the family goes on down the chain until the bytes arrive, and a
//! build measured before the arrival is known to be stale
//! ([`HostedFonts::generation`] counts the arrivals). A file the host could not fetch is
//! given up with [`HostedFonts::fail`] and answers as absent from then on.
//!
//! **The index.** [`HostedFonts::set_faces`] replaces it when the host's installed fonts
//! change; a build reads whichever index stands when it starts ([`HostedFonts::index`]), and
//! [`HostedIndex::changed_families`] names exactly the families whose answer differs between
//! two, so only the parts that asked for one of them are laid out again.
//!
//! **Memory.** Bytes supplied are held until the [`HostedFonts`] is dropped: a deck holds the
//! files of the hosted families it names.

mod face;
mod store;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use sha2::{Digest, Sha256};

use crate::font_resolver::normalize_font_name;
use crate::font_set::slot_distance;
use crate::opentype::FontFace;
use crate::text_measurer::FontStyle;

pub use face::HostedFace;
use store::Store;
pub use store::{HostedFile, HostedLookup};

/// The [`WaitingFace::group`] of a hosted file that has not arrived: no group of the app set,
/// so a deck's list of the app set's groups it waits for does not name it.
pub const HOSTED_GROUP: &str = "hosted";

/// The hosted faces as one reading of the host's index found them, with the slot each name's
/// regular and bold faces fill.
pub struct HostedIndex {
    generation: u64,
    faces: Vec<HostedFace>,
    /// Name to the index of the entry that fills its regular slot.
    regular: BTreeMap<String, usize>,
    /// Name to the index of the entry that fills its bold slot.
    bold: BTreeMap<String, usize>,
    store: Arc<Store>,
}

impl fmt::Debug for HostedIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostedIndex")
            .field("generation", &self.generation)
            .field("faces", &self.faces.len())
            .finish_non_exhaustive()
    }
}

impl HostedIndex {
    fn new(faces: Vec<HostedFace>, generation: u64, store: Arc<Store>) -> Self {
        let mut regular: BTreeMap<String, (u32, usize)> = BTreeMap::new();
        let mut bold: BTreeMap<String, (u32, usize)> = BTreeMap::new();
        for (at, face) in faces.iter().enumerate() {
            let (is_bold, distance) = slot_distance(face.weight, face.italic);
            let slot = if is_bold { &mut bold } else { &mut regular };
            for name in &face.names {
                if slot.get(name).is_none_or(|(held, _)| distance <= *held) {
                    slot.insert(name.clone(), (distance, at));
                }
            }
        }
        let strip = |slot: BTreeMap<String, (u32, usize)>| {
            slot.into_iter().map(|(name, (_, at))| (name, at)).collect()
        };
        Self {
            generation,
            faces,
            regular: strip(regular),
            bold: strip(bold),
            store,
        }
    }

    /// How many times the host's index was replaced before this one was made.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The faces of the index, in the order the host gave them.
    #[must_use]
    pub fn faces(&self) -> &[HostedFace] {
        &self.faces
    }

    /// The files the index names, once each, in the order of their first face.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        let mut seen = BTreeSet::new();
        self.faces
            .iter()
            .map(HostedFace::file)
            .filter(move |file| seen.insert(*file))
    }

    /// The SHA-256 of the entries in order: two readings with one digest answer every family
    /// alike.
    #[must_use]
    pub fn listing_digest(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        for face in &self.faces {
            for name in &face.names {
                hash.update(name.as_bytes());
                hash.update([0]);
            }
            hash.update(face.weight.to_le_bytes());
            hash.update([u8::from(face.italic)]);
            hash.update(face.file.as_bytes());
            hash.update([0]);
            hash.update(face.face_index.to_le_bytes());
        }
        hash.finalize().into()
    }

    /// The entry that answers `name` in its regular style: the regular slot, else the bold
    /// slot when the family has no regular face.
    fn entry(&self, name: &str) -> Option<&HostedFace> {
        let key = normalize_font_name(name);
        let at = self.regular.get(&key).or_else(|| self.bold.get(&key))?;
        self.faces.get(*at)
    }

    /// The entry that answers `name` drawing `style` itself: the bold slot of a bold style,
    /// none otherwise.
    fn entry_styled(&self, name: &str, style: FontStyle) -> Option<&HostedFace> {
        if !style.bold {
            return None;
        }
        self.faces.get(*self.bold.get(&normalize_font_name(name))?)
    }

    /// The face of `name` in its regular style, saying why a family the index holds answers
    /// no face: its file has not arrived.
    #[must_use]
    pub fn lookup(&self, name: &str) -> HostedLookup {
        self.entry(name)
            .map_or(HostedLookup::Absent, |entry| self.store.read(entry))
    }

    /// [`Self::lookup`] for the face that draws `style` itself.
    #[must_use]
    pub fn lookup_styled(&self, name: &str, style: FontStyle) -> HostedLookup {
        self.entry_styled(name, style)
            .map_or(HostedLookup::Absent, |entry| self.store.read(entry))
    }

    /// The face of `name` in its regular style; `None` where no face answers or its file has
    /// not arrived, in which case the file is listed in [`HostedFonts::pending`].
    #[must_use]
    pub fn face(&self, name: &str) -> Option<Arc<FontFace>> {
        match self.lookup(name) {
            HostedLookup::Face { face, .. } => Some(face),
            HostedLookup::Waiting(_) | HostedLookup::Absent => None,
        }
    }

    /// The face of `name` that draws `style` itself, `None` where the family has none and
    /// the regular face is drawn in the style.
    #[must_use]
    pub fn styled_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        match self.lookup_styled(name, style) {
            HostedLookup::Face { face, .. } => Some(face),
            HostedLookup::Waiting(_) | HostedLookup::Absent => None,
        }
    }

    /// Every family name whose answer may differ between this index and `newer`: the names
    /// whose regular or bold entry is another one, spelled as [`normalize_font_name`] spells
    /// them.
    #[must_use]
    pub fn changed_families(&self, newer: &Self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for (mine, theirs) in [(&self.regular, &newer.regular), (&self.bold, &newer.bold)] {
            for name in mine.keys().chain(theirs.keys()) {
                let a = mine.get(name).map(|at| &self.faces[*at]);
                let b = theirs.get(name).map(|at| &newer.faces[*at]);
                if a != b {
                    out.insert(name.clone());
                }
            }
        }
        out
    }
}

/// The faces a host supplies: its index, replaced when the host's fonts change, and the bytes
/// of the files the host has handed over.
pub struct HostedFonts {
    store: Arc<Store>,
    index: Mutex<Arc<HostedIndex>>,
}

impl Default for HostedFonts {
    /// Hosted faces with an empty index.
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl fmt::Debug for HostedFonts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostedFonts")
            .field("index", &self.index())
            .finish_non_exhaustive()
    }
}

impl HostedFonts {
    /// Hosted faces with `faces` as the index and nothing supplied yet.
    #[must_use]
    pub fn new(faces: Vec<HostedFace>) -> Self {
        let store = Arc::new(Store::default());
        let index = Arc::new(HostedIndex::new(faces, 0, Arc::clone(&store)));
        Self {
            store,
            index: Mutex::new(index),
        }
    }

    /// The index as it stands: a build reads one index from start to end.
    #[must_use]
    pub fn index(&self) -> Arc<HostedIndex> {
        Arc::clone(&self.index.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Replaces the index with `faces` when they differ from the ones it holds, and answers
    /// whether it changed. Files already supplied stay supplied, so a face the new index
    /// shares with the old one is not fetched again; files only the old index named are no
    /// longer pending.
    pub fn set_faces(&self, faces: Vec<HostedFace>) -> bool {
        let current = self.index();
        if current.faces == faces {
            return false;
        }
        let next = Arc::new(HostedIndex::new(
            faces,
            current.generation + 1,
            Arc::clone(&self.store),
        ));
        let named: BTreeSet<&str> = next.files().collect();
        self.store
            .state()
            .pending
            .retain(|file| named.contains(file.as_str()));
        *self.index.lock().unwrap_or_else(PoisonError::into_inner) = next;
        true
    }

    /// Supplies `bytes` as the file `file`, replacing what was supplied under that name, and
    /// counts the arrival.
    pub fn supply(&self, file: impl Into<String>, bytes: Arc<Vec<u8>>) {
        let file = file.into();
        {
            let mut state = self.store.state();
            state.pending.remove(&file);
            state.failed.remove(&file);
            state.faces.retain(|(held, _), _| *held != file);
            state.files.insert(
                file,
                Arc::new(HostedFile {
                    bytes,
                    sha256: OnceLock::new(),
                }),
            );
        }
        self.store.arrivals.fetch_add(1, Ordering::Release);
    }

    /// Gives up on `file`, which could not be fetched, for `reason`: its faces answer as
    /// absent from now on, the text that waited for it is measured again without it, and
    /// [`Self::failures`] says why. Counted as an arrival.
    pub fn fail(&self, file: impl Into<String>, reason: impl Into<String>) {
        let (file, reason) = (file.into(), reason.into());
        {
            let mut state = self.store.state();
            state.pending.remove(&file);
            state.failed.insert(file, reason);
        }
        self.store.arrivals.fetch_add(1, Ordering::Release);
    }

    /// Whether `file` was supplied or given up: a lookup that waited for it answers
    /// otherwise now.
    #[must_use]
    pub fn has_arrived(&self, file: &str) -> bool {
        let state = self.store.state();
        state.files.contains_key(file) || state.failed.contains_key(file)
    }

    /// The files asked for that have not arrived, in file order: what a host fetches next.
    #[must_use]
    pub fn pending(&self) -> Vec<String> {
        self.store.state().pending.iter().cloned().collect()
    }

    /// How many files were supplied or given up since these hosted faces were made.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.store.arrivals.load(Ordering::Acquire)
    }

    /// The files given up and the faces that did not parse, with why, in the order they
    /// happened.
    #[must_use]
    pub fn failures(&self) -> Vec<String> {
        let state = self.store.state();
        state
            .failed
            .iter()
            .map(|(file, reason)| format!("hosted font {file} could not be fetched: {reason}"))
            .chain(state.refused.iter().cloned())
            .collect()
    }

    /// The regular faces of `families` that the index as it stands holds and whose files
    /// arrived, in that order, each once: what a chain ends in when the app set reads none
    /// of its own ([`crate::AppFonts::last_resort_faces`]).
    #[must_use]
    pub fn last_resort_faces(&self, families: &[&str]) -> Vec<Arc<FontFace>> {
        let index = self.index();
        let mut faces: Vec<Arc<FontFace>> = Vec::new();
        for face in families.iter().filter_map(|name| index.face(name)) {
            if !faces.iter().any(|f| Arc::ptr_eq(f, &face)) {
                faces.push(face);
            }
        }
        faces
    }
}

#[cfg(test)]
mod tests;
