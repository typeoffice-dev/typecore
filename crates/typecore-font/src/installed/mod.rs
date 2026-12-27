//! The faces installed on the machine: step 3 of the chain a deck is measured and drawn
//! through, after the deck's embedded faces and its `fonts/` folder and before the app set
//! (`docs/design/architecture.md` 「글꼴」).
//!
//! A host reads them only where the person allows it: the desktop viewer and editor from
//! their setting 「컴퓨터에 설치된 글꼴 사용」, the CLI with `--system-fonts`. The CLI,
//! agent checks, CI, VRT and consistency leave them off, and the wasm build has no such
//! source at all, so their results stay the same on every machine.
//!
//! **Which names they answer.** Only the families a deck names: a run's typeface and the
//! theme's entry for its script. A name the chain adds in place of an absent family (a
//! mapping target, a platform fallback, PowerPoint's substitutes, a glyph-link entry) is
//! taken from the deck's faces and the app set ([`FontResolver::resolve_added`]), so a
//! substitution draws alike on every machine.
//!
//! **The index.** The folders are read once, when the index is made: each `.ttf`, `.otf`,
//! `.ttc` and `.otc` file's table directory and header tables ([`FontFile`]), a few
//! kilobytes of a file that can be a hundred megabytes. Its faces are registered under the
//! names written in the file, by the rule the deck's `fonts/` folder is registered by
//! ([`crate::font_set::deck_resolver`]), so an installed family is found as it would be
//! were its files in that folder. [`InstalledFonts::system`] holds one index per process
//! over the operating system's folders ([`os_font_directories`]); the host calls
//! [`InstalledFonts::refresh`] when its folder watch reports a change, and a build reads
//! whichever index stands when it starts ([`InstalledFonts::index`]).
//!
//! **Memory.** The index holds each file's header tables. A file's bytes are read when a
//! face of it is first measured or drawn with, and held until the file changes or is
//! removed; [`InstalledIndex::held_bytes`] reports them. A deck therefore holds the files
//! of the installed families it names.
//!
//! **What a build records.** Every lookup of a family the deck names that reaches the
//! installed faces is noted in the build's [`FontReport`]
//! ([`FontReport::note_installed_ask`]), and every face they answer with is a
//! [`FontStep::Installed`] row carrying the SHA-256 of its file
//! ([`FontReport::record_installed`]). A part whose noted names miss every family an index
//! change touched ([`InstalledIndex::changed_families`]) lays out as it did.

mod platform;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

pub use platform::{os_font_directories, os_last_resort_families};

use crate::font_file::{FontFile, FontFileError};
use crate::font_resolver::{BufferFontResolver, FontResolver, FontVariantResolver};
use crate::font_set::{ParsedSetFont, keyed_parsed};
use crate::opentype::FontFace;
use crate::text_measurer::FontStyle;

#[cfg(doc)]
use crate::font_report::{FontReport, FontStep};

/// How deep below a font folder files are looked for. The deepest folder the platforms
/// install into is two below its root (`/usr/share/fonts/truetype/dejavu`); the bound keeps a
/// link cycle a folder walk does not follow from mattering either way.
const MAX_DEPTH: usize = 8;

/// The extensions of the files read as fonts, compared without regard to ASCII case.
const FONT_EXTENSIONS: [&str; 4] = ["ttf", "otf", "ttc", "otc"];

/// A file's size and modification time: a file whose stamp holds is not read again.
type Stamp = (u64, Option<SystemTime>);

/// The faces installed on the machine in a list of folders, indexed once and read again
/// when [`Self::refresh`] finds the folders changed.
pub struct InstalledFonts {
    directories: Vec<PathBuf>,
    /// The families that end a chain whose app set reads none of its last-resort faces
    /// ([`Self::last_resort_faces`]).
    last_resort: Vec<String>,
    index: Mutex<Arc<InstalledIndex>>,
}

impl fmt::Debug for InstalledFonts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InstalledFonts")
            .field("directories", &self.directories)
            .field("index", &self.index())
            .finish()
    }
}

impl InstalledFonts {
    /// The faces in `directories` and the folders below them, indexed now.
    ///
    /// A folder that does not exist holds nothing; a file that does not read as a font is
    /// listed in [`InstalledIndex::refused`] and left out.
    #[must_use]
    pub fn in_directories(directories: Vec<PathBuf>) -> Self {
        let index = InstalledIndex::read(&directories, None, 0);
        Self {
            directories,
            last_resort: Vec::new(),
            index: Mutex::new(Arc::new(index)),
        }
    }

    /// These faces, ending a chain whose app set reads none of its last-resort faces in
    /// `families`, tried in order.
    #[must_use]
    pub fn with_last_resort(mut self, families: &[&str]) -> Self {
        self.last_resort = families.iter().map(|f| (*f).to_string()).collect();
        self
    }

    /// The faces the operating system has installed ([`os_font_directories`]), indexed the
    /// first time any caller in the process asks and shared from then on.
    #[must_use]
    pub fn system() -> Arc<Self> {
        static SYSTEM: OnceLock<Arc<InstalledFonts>> = OnceLock::new();
        Arc::clone(SYSTEM.get_or_init(|| {
            Arc::new(
                Self::in_directories(os_font_directories())
                    .with_last_resort(os_last_resort_families()),
            )
        }))
    }

    /// The regular faces of `families` and then of [`Self::with_last_resort`]'s families that
    /// the index as it stands holds, in that order, each once: what a chain ends in when the
    /// app set reads none of its own ([`crate::AppFonts::last_resort_faces`]).
    #[must_use]
    pub fn last_resort_faces(&self, families: &[&str]) -> Vec<Arc<FontFace>> {
        let index = self.index();
        let mut faces: Vec<Arc<FontFace>> = Vec::new();
        let names = families
            .iter()
            .copied()
            .chain(self.last_resort.iter().map(String::as_str));
        for face in names.filter_map(|name| index.face(name)) {
            if !faces.iter().any(|f| Arc::ptr_eq(f, &face)) {
                faces.push(face);
            }
        }
        faces
    }

    /// The folders read, as given.
    #[must_use]
    pub fn directories(&self) -> &[PathBuf] {
        &self.directories
    }

    /// The index as it stands: a build reads one index from start to end.
    #[must_use]
    pub fn index(&self) -> Arc<InstalledIndex> {
        Arc::clone(&self.index.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Reads the folders' listing again and, when a font file was added, removed or changed
    /// since the index was made, makes the next index from it: a file whose size and
    /// modification time hold keeps its entry and the bytes read of it, any other is read
    /// anew. Answers whether the index changed.
    ///
    /// The host calls this when its watch of [`Self::directories`] reports a change; it
    /// walks the folders and reads each file's metadata, and the header tables of the
    /// files that changed only.
    pub fn refresh(&self) -> bool {
        let listing = list(&self.directories);
        let current = self.index();
        if current.same_listing(&listing) {
            return false;
        }
        let next = InstalledIndex::from_listing(listing, Some(&current), current.generation + 1);
        *self.index.lock().unwrap_or_else(PoisonError::into_inner) = Arc::new(next);
        true
    }
}

/// One file of an index: its stamp when read, its faces, and every name they register.
struct IndexedFile {
    stamp: Stamp,
    file: Arc<FontFile>,
    parsed: Arc<ParsedSetFont>,
    names: BTreeSet<String>,
}

/// The installed faces as one reading of the folders found them.
pub struct InstalledIndex {
    generation: u64,
    /// Every font file the folders listed, with its stamp, read or refused.
    listed: BTreeMap<PathBuf, Stamp>,
    files: BTreeMap<PathBuf, Arc<IndexedFile>>,
    faces: BufferFontResolver,
    refused: Vec<(PathBuf, String)>,
}

impl fmt::Debug for InstalledIndex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InstalledIndex")
            .field("generation", &self.generation)
            .field("files", &self.files.len())
            .field("refused", &self.refused.len())
            .field("held_bytes", &self.held_bytes())
            .finish_non_exhaustive()
    }
}

impl InstalledIndex {
    fn read(directories: &[PathBuf], previous: Option<&Self>, generation: u64) -> Self {
        Self::from_listing(list(directories), previous, generation)
    }

    fn from_listing(listing: Listing, previous: Option<&Self>, generation: u64) -> Self {
        let mut files = BTreeMap::new();
        let mut refused = Vec::new();
        for (path, stamp) in &listing.files {
            let (path, stamp) = (path.clone(), *stamp);
            let kept = previous
                .and_then(|p| p.files.get(&path))
                .filter(|held| held.stamp == stamp);
            if let Some(held) = kept {
                files.insert(path, Arc::clone(held));
                continue;
            }
            match index_file(&path, stamp) {
                Ok(file) => {
                    files.insert(path, Arc::new(file));
                }
                Err(reason) => refused.push((path, reason)),
            }
        }
        refused.extend(listing.unreadable);
        // In path order, so of two files equally near for one name the later path takes it
        // on every machine that holds both, as the deck's `fonts/` folder orders its files.
        let parsed: Vec<Arc<ParsedSetFont>> =
            files.values().map(|f| Arc::clone(&f.parsed)).collect();
        Self {
            generation,
            listed: listing.files,
            files,
            faces: keyed_parsed(&parsed),
            refused,
        }
    }

    /// Whether `listing` lists the files this index was made from, each with the stamp it
    /// had then. A refused file is read again once its stamp changes.
    fn same_listing(&self, listing: &Listing) -> bool {
        self.listed == listing.files
    }

    /// The SHA-256 of the files the folders listed, each with its size and modification
    /// time: two readings with one digest list the same files unchanged, so every family
    /// answers alike in both.
    #[must_use]
    pub fn listing_digest(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        for (path, (size, modified)) in &self.listed {
            hash.update(path.as_os_str().as_encoded_bytes());
            hash.update([0]);
            hash.update(size.to_le_bytes());
            let nanos = modified
                .and_then(|m| m.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map_or(u128::MAX, |d| d.as_nanos());
            hash.update(nanos.to_le_bytes());
        }
        hash.finalize().into()
    }

    /// How many times the folders were found changed before this index was made.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The font files indexed, in path order.
    pub fn files(&self) -> impl Iterator<Item = &Path> {
        self.files.keys().map(PathBuf::as_path)
    }

    /// The files that did not read as fonts, with why, in path order.
    #[must_use]
    pub fn refused(&self) -> &[(PathBuf, String)] {
        &self.refused
    }

    /// The face of `name` in its regular style, by the names written in the files.
    #[must_use]
    pub fn face(&self, name: &str) -> Option<Arc<FontFace>> {
        self.faces.resolve(name)
    }

    /// The face of `name` that draws `style` itself, `None` where the family has none and
    /// the regular face is drawn in the style.
    #[must_use]
    pub fn styled_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.faces.resolve_variant(name, style)
    }

    /// The files that hold the regular, bold, italic and bold italic faces of the family
    /// `name`, each once in that order: what a document takes into its own `fonts/` folder to
    /// draw the family where it is not installed. Empty when no file names the family.
    #[must_use]
    pub fn family_files(&self, name: &str) -> Vec<Arc<FontFile>> {
        let styled = [(true, false), (false, true), (true, true)]
            .into_iter()
            .filter_map(|(bold, italic)| self.styled_face(name, FontStyle { bold, italic }));
        let mut files: Vec<Arc<FontFile>> = Vec::new();
        for face in self.face(name).into_iter().chain(styled) {
            if let Some(file) = face.source_file()
                && !files.iter().any(|held| Arc::ptr_eq(held, file))
            {
                files.push(Arc::clone(file));
            }
        }
        files
    }

    /// Every family name whose answer may differ between this index and `newer`: the names
    /// registered by each file one of them holds and the other does not, or holds in
    /// another version, spelled as [`crate::font_resolver::normalize_font_name`] spells
    /// them.
    #[must_use]
    pub fn changed_families(&self, newer: &Self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut differ = |a: &Self, b: &Self| {
            for (path, file) in &a.files {
                let same = b
                    .files
                    .get(path)
                    .is_some_and(|held| Arc::ptr_eq(held, file));
                if !same {
                    out.extend(file.names.iter().cloned());
                }
            }
        };
        differ(self, newer);
        differ(newer, self);
        out
    }

    /// The bytes of every installed file read so far.
    #[must_use]
    pub fn held_bytes(&self) -> usize {
        self.files
            .values()
            .filter(|f| f.file.is_loaded())
            .filter_map(|f| f.file.bytes())
            .map(|bytes| bytes.len())
            .sum()
    }
}

fn index_file(path: &Path, stamp: Stamp) -> Result<IndexedFile, String> {
    let file = FontFile::open(path).map_err(|e: FontFileError| e.to_string())?;
    let file = Arc::new(file);
    let parsed = ParsedSetFont::from_file(&file).map_err(|e| e.to_string())?;
    let names = parsed.normalized_names();
    Ok(IndexedFile {
        stamp,
        file,
        parsed: Arc::new(parsed),
        names,
    })
}

/// The font files under a list of folders, by path, with the folders and files whose
/// metadata did not read.
#[derive(Default)]
struct Listing {
    files: BTreeMap<PathBuf, Stamp>,
    unreadable: Vec<(PathBuf, String)>,
}

fn list(directories: &[PathBuf]) -> Listing {
    let mut listing = Listing::default();
    for dir in directories {
        walk(dir, 0, &mut listing);
    }
    listing
}

fn walk(dir: &Path, depth: usize, listing: &mut Listing) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        // A folder the platform lists that this machine does not have holds nothing.
        Err(e) if e.kind() == io::ErrorKind::NotFound => return,
        Err(e) => {
            listing.unreadable.push((dir.to_path_buf(), e.to_string()));
            return;
        }
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                listing.unreadable.push((dir.to_path_buf(), e.to_string()));
                continue;
            }
        };
        let path = entry.path();
        let kind = match entry.file_type() {
            Ok(kind) => kind,
            Err(e) => {
                listing.unreadable.push((path, e.to_string()));
                continue;
            }
        };
        // A linked folder is not followed, so a link back up cannot walk forever.
        if kind.is_dir() {
            if depth < MAX_DEPTH {
                walk(&path, depth + 1, listing);
            }
            continue;
        }
        if !is_font_file(&path) {
            continue;
        }
        match fs::metadata(&path) {
            Ok(meta) if meta.is_file() => {
                listing
                    .files
                    .insert(path, (meta.len(), meta.modified().ok()));
            }
            Ok(_) => {}
            Err(e) => listing.unreadable.push((path, e.to_string())),
        }
    }
}

fn is_font_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| FONT_EXTENSIONS.iter().any(|f| e.eq_ignore_ascii_case(f)))
}

#[cfg(test)]
mod tests;
