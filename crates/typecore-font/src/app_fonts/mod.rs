// Font family names are mixed-case proper nouns rather than code identifiers.
#![allow(clippy::doc_markdown)]

//! The app font set: the faces a deck is measured and drawn in when it carries none of its own.
//!
//! The set is the list pinned in `fonts/fonts.lock` at the repository root, compiled in here
//! as text. The files themselves are not compiled in: `scripts/fetch-fonts.py` puts them in a
//! cache, and the host hands this module an [`AppFontSource`] that reads them from there (a
//! directory on the desktop, bytes the host fetched in the browser).
//!
//! **Every file is checked against its pinned SHA-256 when it is read**, and a file that does
//! not match is refused: it is recorded in [`AppFonts::failures`] and the family answers as
//! absent, so a run asking for it goes on down the chain and the report names what it drew in.
//!
//! **Memory.** A file is read and parsed on the first request for its family and style and is
//! then held until the [`AppFonts`] is dropped. The bound is the sum of the files the decks open
//! in that lifetime have asked for, at most the whole set; [`AppFonts::held_bytes`] reports it.
//! The last-resort list ([`LAST_RESORT_FAMILIES`]) is read when a chain is built over the set,
//! about 20 MB, most of it the one CJK face in it.
//!
//! **Faces that arrive later.** A source may answer that a file has not arrived yet
//! ([`io::ErrorKind::WouldBlock`]): a browser host fetches each file when a deck's text first
//! asks for it ([`ArrivingSource`]). Such an answer is neither held nor recorded as a failure;
//! the family answers as absent for now, the file is listed in [`AppFonts::pending`], and it is
//! read again on the next request. The source's [`generation`](AppFontSource::generation)
//! counts the files that arrived, so a build measured before an arrival is known to be stale
//! and the next build measures again with the faces that arrived.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use sha2::{Digest, Sha256};

use crate::hosted::{HOSTED_GROUP, HostedFonts};
#[cfg(not(target_arch = "wasm32"))]
use crate::installed::InstalledFonts;
use crate::lazy::FaceList;
use crate::opentype::{FontError, FontFace};
use crate::text_measurer::FontStyle;

pub mod coverage;
mod deck;

pub use deck::{DocumentFontResolver, InstalledSeen};

const LOCK: &str = include_str!("../../../../fonts/fonts.lock");

/// The families that end the resolution chain, in the order the chain tries them, each read in
/// its regular style.
///
/// Liberation Sans is first because a family nothing maps draws in it (the design's last row:
/// Latin text of an unknown family takes Liberation Sans). The rest carry the scripts it lacks;
/// [`crate::last_resort::face_for_text`] takes the first face covering a run, so their order
/// matters only where two of them cover the same characters. Noto Sans Symbols 2 ends the list:
/// it holds the pictographs a symbol face's characters stand for ([`crate::symbol_faces`]) that
/// the faces before it lack.
pub const LAST_RESORT_FAMILIES: &[&str] = &[
    "Liberation Sans",
    "Noto Sans CJK KR",
    "Noto Sans Arabic",
    "Noto Sans Hebrew",
    "Noto Sans Devanagari",
    "Noto Sans Thai",
    "STIX Two Math",
    "Noto Sans Symbols 2",
];

/// Which face of a family a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppStyle {
    /// Upright, regular weight.
    Regular,
    /// Upright, bold.
    Bold,
    /// Italic, regular weight.
    Italic,
    /// Italic, bold.
    BoldItalic,
    /// A variable face whose axes draw every weight; the caller pins them.
    Variable,
}

impl AppStyle {
    fn parse(token: &str) -> Option<Self> {
        Some(match token {
            "regular" => Self::Regular,
            "bold" => Self::Bold,
            "italic" => Self::Italic,
            "bold-italic" => Self::BoldItalic,
            "variable" => Self::Variable,
            _ => return None,
        })
    }

    const fn of(style: FontStyle) -> Self {
        match (style.bold, style.italic) {
            (false, false) => Self::Regular,
            (true, false) => Self::Bold,
            (false, true) => Self::Italic,
            (true, true) => Self::BoldItalic,
        }
    }
}

/// One font file of the set as the lock pins it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppFontFile {
    /// The file name in the cache.
    pub file: String,
    /// The family the file reports.
    pub family: String,
    /// A second family name the file answers to: the standalone name of a pan-CJK file's
    /// region (`Noto Sans JP` for `Noto Sans CJK JP`), the two being one design.
    pub also: Option<String>,
    /// Which face of the family it is.
    pub style: AppStyle,
    /// The group the apps fetch the file with ([`AppFontGroup`]).
    pub group: String,
    /// Whether the file's group ships with the apps rather than being fetched on request.
    pub essential: bool,
    /// The file's size in bytes.
    pub bytes: u64,
    /// Where the file is published: the file itself for every group the apps fetch on
    /// confirmation, which is where an app fetches it from unless it is given another
    /// address; an archive holding it for some files of the essential groups.
    pub url: String,
    /// The SHA-256 the bytes must have.
    pub sha256: [u8; 32],
}

/// A group of the set's files that the apps ship or fetch together: a language and design of
/// the CJK faces (`sans-jp`, `serif-kr`), or `base`, every face that is not CJK. The lock
/// names each file's group; a group's size is the sum of its files'.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppFontGroup {
    /// The group's identifier as the lock spells it: stable, and what the apps key the
    /// group's localized name by.
    pub id: String,
    /// Whether the apps ship the group: the essential set (plan 04, D11). Every other group
    /// is fetched only on the user's confirmation.
    pub essential: bool,
    /// The sum of its files' sizes, in bytes.
    pub bytes: u64,
    /// Its files, by file name, in lock order.
    pub files: Vec<String>,
}

/// Why the set or one of its files could not be used.
#[derive(Debug)]
pub enum AppFontError {
    /// The compiled-in lock does not read; `line` is 1-based.
    Lock {
        /// The line that does not read.
        line: usize,
        /// What is wrong with it.
        message: String,
    },
    /// The source could not read the file.
    Read {
        /// The file asked for.
        file: String,
        /// What the source answered.
        error: io::Error,
    },
    /// The bytes are not the ones the lock pins.
    Hash {
        /// The file whose bytes differ.
        file: String,
    },
    /// The bytes match the pin and still do not parse as a font.
    Parse {
        /// The file that does not parse.
        file: String,
        /// What the parser said.
        error: FontError,
    },
    /// A chain over the set ends in no face ([`AppFonts::last_resort_faces`]): its folder is
    /// missing or holds none of the files, and it reads no installed face in their place, so
    /// no run finds a face.
    NoFace {
        /// The first failure the set recorded, or empty when it recorded none.
        first: String,
    },
}

impl fmt::Display for AppFontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lock { line, message } => write!(f, "fonts.lock line {line}: {message}"),
            Self::Read { file, error } => write!(f, "app font {file} could not be read: {error}"),
            Self::Hash { file } => write!(f, "app font {file} is not the file fonts.lock pins"),
            Self::Parse { file, error } => write!(f, "app font {file} does not parse: {error}"),
            Self::NoFace { first } => write!(f, "the app font set reads no face: {first}"),
        }
    }
}

impl std::error::Error for AppFontError {}

/// The font files of the set, as the compiled-in lock lists them. License files are left out.
///
/// # Errors
///
/// [`AppFontError::Lock`] when the lock does not read.
pub fn app_font_files() -> Result<Vec<AppFontFile>, AppFontError> {
    parse_lock(LOCK)
}

/// The groups of the set's files, in the order the lock first names each.
///
/// # Errors
///
/// [`AppFontError::Lock`] when the lock does not read.
pub fn app_font_groups() -> Result<Vec<AppFontGroup>, AppFontError> {
    Ok(groups_of(&app_font_files()?))
}

fn groups_of(files: &[AppFontFile]) -> Vec<AppFontGroup> {
    let mut groups: Vec<AppFontGroup> = Vec::new();
    for file in files {
        let at = match groups.iter().position(|g| g.id == file.group) {
            Some(at) => at,
            None => {
                groups.push(AppFontGroup {
                    id: file.group.clone(),
                    essential: file.essential,
                    bytes: 0,
                    files: Vec::new(),
                });
                groups.len() - 1
            }
        };
        let group = &mut groups[at];
        group.bytes += file.bytes;
        group.files.push(file.file.clone());
    }
    groups
}

fn parse_lock(text: &str) -> Result<Vec<AppFontFile>, AppFontError> {
    let mut entries: Vec<(usize, BTreeMap<&str, &str>)> = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        let number = index + 1;
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[file]]" {
            entries.push((number, BTreeMap::new()));
            continue;
        }
        let bad = |message: &str| AppFontError::Lock {
            line: number,
            message: message.to_string(),
        };
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| bad("expected key = \"value\""))?;
        let value = value.trim();
        let value = match value.strip_prefix('"') {
            Some(rest) => rest
                .strip_suffix('"')
                .ok_or_else(|| bad("the quoted string does not end"))?,
            None if value == "true"
                || value == "false"
                || (!value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())) =>
            {
                value
            }
            None => {
                return Err(bad(
                    "the value is not a quoted string, an integer or a boolean",
                ));
            }
        };
        let (_, fields) = entries
            .last_mut()
            .ok_or_else(|| bad("a key before the first [[file]]"))?;
        fields.insert(key.trim(), value);
    }
    let mut files = Vec::new();
    for (line, fields) in entries {
        let bad = |message: String| AppFontError::Lock { line, message };
        let field = |key: &str| {
            fields
                .get(key)
                .copied()
                .ok_or_else(|| bad(format!("the entry has no {key}")))
        };
        let file = field("file")?;
        let Some(family) = fields.get("family").copied() else {
            // A license text: fetched beside the fonts, never read as one.
            continue;
        };
        let style = field("style")?;
        let style = AppStyle::parse(style).ok_or_else(|| bad(format!("unknown style {style}")))?;
        let sha256 = decode_sha256(field("sha256")?)
            .ok_or_else(|| bad("sha256 is not 64 hexadecimal digits".to_string()))?;
        let group = field("group")?;
        let essential = match fields.get("essential").copied() {
            None | Some("false") => false,
            Some("true") => true,
            Some(other) => return Err(bad(format!("essential is not a boolean: {other}"))),
        };
        let bytes = field("bytes")?
            .parse::<u64>()
            .map_err(|_| bad("bytes is not an integer".to_string()))?;
        let url = field("url")?;
        files.push(AppFontFile {
            file: file.to_string(),
            family: family.to_string(),
            also: fields.get("also").map(|name| (*name).to_string()),
            style,
            group: group.to_string(),
            essential,
            bytes,
            url: url.to_string(),
            sha256,
        });
    }
    Ok(files)
}

fn decode_sha256(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 {
        return None;
    }
    let mut out = [0_u8; 32];
    for (slot, pair) in out.iter_mut().zip(hex.as_bytes().chunks(2)) {
        let text = std::str::from_utf8(pair).ok()?;
        *slot = u8::from_str_radix(text, 16).ok()?;
    }
    Some(out)
}

/// Where the bytes of the set's files come from.
pub trait AppFontSource: Send + Sync {
    /// The bytes of `file`, a file name the lock lists.
    ///
    /// # Errors
    ///
    /// Whatever kept the source from reading it; `NotFound` when it holds no such file, and
    /// `WouldBlock` when the file has not arrived yet and may be asked for again.
    fn read(&self, file: &str) -> io::Result<Arc<Vec<u8>>>;

    /// How many files have arrived since the source was made: changes when a file it answered
    /// `WouldBlock` for can now be read. A source that never answers `WouldBlock` keeps 0.
    fn generation(&self) -> u64 {
        0
    }

    /// Whether `file`, which the source answered `WouldBlock` for, may be read now. A build
    /// that measured text waiting for it measures that text again once it has, and
    /// [`AppFonts::pending`] lists only the files this answers no for. The default answers yes,
    /// which suits a source that never answers `WouldBlock`; a source that does answers no
    /// until the file can be read, or its files are never listed as pending.
    fn has_arrived(&self, _file: &str) -> bool {
        true
    }
}

/// The files in a directory, as `scripts/fetch-fonts.py` leaves them.
#[derive(Debug, Clone)]
pub struct DirectorySource {
    dir: PathBuf,
}

impl DirectorySource {
    /// The files in `dir`.
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }
}

impl AppFontSource for DirectorySource {
    fn read(&self, file: &str) -> io::Result<Arc<Vec<u8>>> {
        let path = self.dir.join(file);
        std::fs::read(&path)
            .map(Arc::new)
            .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", path.display())))
    }
}

/// Files the host already holds as bytes, keyed by file name: what a browser host builds from
/// the files it fetched.
#[derive(Debug, Clone, Default)]
pub struct MemorySource {
    files: BTreeMap<String, Arc<Vec<u8>>>,
}

impl MemorySource {
    /// A source holding nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `bytes` under `file`, replacing what was there.
    pub fn insert(&mut self, file: impl Into<String>, bytes: Arc<Vec<u8>>) {
        self.files.insert(file.into(), bytes);
    }
}

impl AppFontSource for MemorySource {
    fn read(&self, file: &str) -> io::Result<Arc<Vec<u8>>> {
        self.files.get(file).cloned().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, format!("{file} was not supplied"))
        })
    }
}

/// Files that arrive one by one while the set is in use, keyed by file name: what a browser
/// host builds while it fetches each file a deck's text asks for. A file not supplied yet
/// answers `WouldBlock`. Clones share the files, so the host keeps one to supply them while
/// the set reads through another.
#[derive(Debug, Clone, Default)]
pub struct ArrivingSource {
    shared: Arc<Arriving>,
}

#[derive(Debug, Default)]
struct Arriving {
    files: Mutex<BTreeMap<String, Arc<Vec<u8>>>>,
    arrivals: AtomicU64,
}

impl ArrivingSource {
    /// A source to which nothing has arrived.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Supplies `bytes` under `file`, replacing what was there, and counts the arrival.
    pub fn insert(&self, file: impl Into<String>, bytes: Arc<Vec<u8>>) {
        self.shared
            .files
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(file.into(), bytes);
        self.shared.arrivals.fetch_add(1, Ordering::Release);
    }

    /// Whether `file` has arrived.
    #[must_use]
    pub fn holds(&self, file: &str) -> bool {
        self.shared
            .files
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(file)
    }
}

impl AppFontSource for ArrivingSource {
    fn read(&self, file: &str) -> io::Result<Arc<Vec<u8>>> {
        let files = self
            .shared
            .files
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        files.get(file).cloned().ok_or_else(|| {
            io::Error::new(io::ErrorKind::WouldBlock, format!("{file} has not arrived"))
        })
    }

    fn generation(&self) -> u64 {
        self.shared.arrivals.load(Ordering::Acquire)
    }

    fn has_arrived(&self, file: &str) -> bool {
        self.holds(file)
    }
}

/// The app font set over one source, reading each file on first request.
pub struct AppFonts {
    files: Vec<AppFontFile>,
    source: Box<dyn AppFontSource>,
    /// Parsed faces by index into `files`; `None` records a file that failed.
    held: Mutex<BTreeMap<usize, Option<Arc<FontFace>>>>,
    failures: Mutex<Vec<AppFontError>>,
    /// Files asked for that the source answered `WouldBlock` for and that have not been read
    /// since.
    pending: Mutex<BTreeSet<String>>,
    /// The faces installed on the machine, read between the deck's faces and the set's
    /// where the host turned them on ([`Self::with_installed`]).
    #[cfg(not(target_arch = "wasm32"))]
    installed: Option<Arc<InstalledFonts>>,
    /// The faces the host supplies as an index, read after the installed faces and before
    /// the set's ([`Self::with_hosted`]).
    hosted: Option<Arc<HostedFonts>>,
}

impl fmt::Debug for AppFonts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppFonts")
            .field("files", &self.files.len())
            .field("held_bytes", &self.held_bytes())
            .finish_non_exhaustive()
    }
}

impl AppFonts {
    /// The set the lock pins, read through `source`.
    ///
    /// # Errors
    ///
    /// [`AppFontError::Lock`] when the compiled-in lock does not read.
    pub fn new(source: impl AppFontSource + 'static) -> Result<Self, AppFontError> {
        Ok(Self {
            files: app_font_files()?,
            source: Box::new(source),
            held: Mutex::new(BTreeMap::new()),
            failures: Mutex::new(Vec::new()),
            pending: Mutex::new(BTreeSet::new()),
            #[cfg(not(target_arch = "wasm32"))]
            installed: None,
            hosted: None,
        })
    }

    /// The set reading `installed` between the deck's own faces and its own: the step a
    /// desktop app turns on from 「컴퓨터에 설치된 글꼴 사용」 and the CLI from
    /// `--system-fonts`. Only the families a deck names are looked up there
    /// ([`crate::installed`]).
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn with_installed(mut self, installed: Arc<InstalledFonts>) -> Self {
        self.installed = Some(installed);
        self
    }

    /// The installed faces the set reads, when the host turned them on.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn installed(&self) -> Option<&Arc<InstalledFonts>> {
        self.installed.as_ref()
    }

    /// The set reading `hosted` after the installed faces and before its own: the faces a
    /// page that runs the wasm build learns of from its host ([`crate::hosted`]). Like the
    /// installed faces they answer only the families a deck names.
    #[must_use]
    pub fn with_hosted(mut self, hosted: Arc<HostedFonts>) -> Self {
        self.hosted = Some(hosted);
        self
    }

    /// The hosted faces the set reads, when the host gave it any.
    #[must_use]
    pub fn hosted(&self) -> Option<&Arc<HostedFonts>> {
        self.hosted.as_ref()
    }

    /// The installed and hosted faces as they stand: what a build measuring now reads.
    #[must_use]
    pub fn installed_seen(&self) -> InstalledSeen {
        InstalledSeen::of(self)
    }

    /// The SHA-256 of what a text measured with the set reads of it beside the faces the deck
    /// names: every file's pinned SHA-256 and whether it reads now, the listing of the
    /// installed faces where the set reads them
    /// ([`crate::installed::InstalledIndex::listing_digest`]), and the hosted faces with
    /// whether each file has arrived ([`crate::hosted::HostedIndex::listing_digest`]). Two
    /// sets with one digest measure every text alike.
    #[must_use]
    pub fn measure_digest(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        for file in self.files() {
            hash.update(file.sha256);
            hash.update([u8::from(self.has_arrived(&file.file))]);
        }
        for failure in self.failures().iter().chain(&self.pending()) {
            hash.update(failure.as_bytes());
            hash.update([0]);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(installed) = &self.installed {
            hash.update(installed.index().listing_digest());
        }
        if let Some(hosted) = &self.hosted {
            let index = hosted.index();
            hash.update(index.listing_digest());
            for file in index.files() {
                hash.update([u8::from(hosted.has_arrived(file))]);
            }
            for failure in hosted.failures() {
                hash.update(failure.as_bytes());
                hash.update([0]);
            }
        }
        hash.finalize().into()
    }

    /// The set the lock pins, read through `source`, refused when it reads none of the
    /// [`LAST_RESORT_FAMILIES`] faces ([`require_a_face`](Self::require_a_face)). Every command
    /// that lays out or draws text builds its set here, so a missing or empty folder stops it at
    /// startup with the first file that did not read.
    ///
    /// # Errors
    ///
    /// [`AppFontError::Lock`] when the compiled-in lock does not read, and
    /// [`AppFontError::NoFace`] when the set reads no face.
    pub fn checked(source: impl AppFontSource + 'static) -> Result<Self, AppFontError> {
        let set = Self::new(source)?;
        set.require_a_face()?;
        Ok(set)
    }

    /// The files the set holds, as the lock lists them.
    #[must_use]
    pub fn files(&self) -> &[AppFontFile] {
        &self.files
    }

    /// The face of `family` in `style`, read on first request.
    ///
    /// Answers only with a face drawn for that style: a file of exactly that style, or for the
    /// plain style a variable file. A bold request on a family whose only file is variable
    /// answers `None`, and the caller pins the regular face's axes
    /// ([`crate::variants::pin_axes`]). The family matches a file's family or its `also` name,
    /// without regard to ASCII case.
    #[must_use]
    pub fn face(&self, family: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        match self.lookup(family, style) {
            AppLookup::Face(face) => Some(face),
            AppLookup::Waiting(_) | AppLookup::Absent => None,
        }
    }

    /// [`face`](Self::face), saying why a family the set holds answers no face: its file has
    /// not arrived ([`AppLookup::Waiting`]), as against the set holding no such face or its
    /// file failing ([`AppLookup::Absent`]).
    #[must_use]
    pub fn lookup(&self, family: &str, style: FontStyle) -> AppLookup {
        let wanted = AppStyle::of(style);
        let pick = |accept: AppStyle| {
            self.files
                .iter()
                .position(|file| file.style == accept && Self::answers_to(file, family))
        };
        let Some(index) = pick(wanted).or_else(|| {
            if wanted == AppStyle::Regular {
                pick(AppStyle::Variable)
            } else {
                None
            }
        }) else {
            return AppLookup::Absent;
        };
        match self.load(index) {
            Loaded::Face(face) => AppLookup::Face(face),
            Loaded::Waiting => AppLookup::Waiting(WaitingFace::of(&self.files[index])),
            Loaded::Failed => AppLookup::Absent,
        }
    }

    /// The face of `family` in `style` if its file has arrived, asking for no file that has
    /// not: what a run that waits for a hosted file is answered with ([`crate::hold`]).
    #[must_use]
    pub fn held_face(&self, family: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        let wanted = AppStyle::of(style);
        let pick = |accept: AppStyle| {
            self.files
                .iter()
                .position(|file| file.style == accept && Self::answers_to(file, family))
        };
        let index = pick(wanted).or_else(|| {
            (wanted == AppStyle::Regular)
                .then(|| pick(AppStyle::Variable))
                .flatten()
        })?;
        if !self.source.has_arrived(&self.files[index].file) {
            return None;
        }
        match self.load(index) {
            Loaded::Face(face) => Some(face),
            Loaded::Waiting | Loaded::Failed => None,
        }
    }

    fn answers_to(file: &AppFontFile, family: &str) -> bool {
        file.family.eq_ignore_ascii_case(family)
            || file
                .also
                .as_deref()
                .is_some_and(|also| also.eq_ignore_ascii_case(family))
    }

    /// Whether the set has a file of `family`, whatever its style, without reading it.
    #[must_use]
    pub fn has_family(&self, family: &str) -> bool {
        self.files.iter().any(|file| Self::answers_to(file, family))
    }

    /// The regular faces of [`LAST_RESORT_FAMILIES`] in order, leaving out any that fail to
    /// read, every one read. When the set reads none of them and reads the installed faces
    /// ([`Self::with_installed`]), the installed faces of those families and then of the
    /// operating system's own ([`InstalledFonts::last_resort_faces`]), then the hosted faces of
    /// those families ([`HostedFonts::last_resort_faces`]): a desktop app whose app set is
    /// missing still draws every run. A chain does not read the list whole; it asks
    /// [`Self::last_resort_list`] entry by entry.
    #[must_use]
    pub fn last_resort_faces(&self) -> Vec<Arc<FontFace>> {
        let own = self.own_last_resort_faces();
        if own.is_empty() {
            self.rescue_faces()
        } else {
            own
        }
    }

    /// The faces a chain ends in when the set reads none of its own: the installed faces of
    /// [`LAST_RESORT_FAMILIES`] and of the operating system's own, then the hosted faces of
    /// those families.
    #[must_use]
    pub fn rescue_faces(&self) -> Vec<Arc<FontFace>> {
        let mut faces: Vec<Arc<FontFace>> = Vec::new();
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(installed) = &self.installed {
            faces.extend(installed.last_resort_faces(LAST_RESORT_FAMILIES));
        }
        if let Some(hosted) = &self.hosted {
            faces.extend(hosted.last_resort_faces(LAST_RESORT_FAMILIES));
        }
        faces
    }

    /// Whether the set reads installed or hosted faces that could stand in for its own
    /// last-resort faces ([`Self::rescue_faces`]).
    #[must_use]
    pub fn has_rescue(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if self.installed.is_some() {
            return true;
        }
        self.hosted.is_some()
    }

    /// The faces the chain ends in as a list that reads an entry when a walk asks for it: the
    /// regular faces of [`LAST_RESORT_FAMILIES`] in order.
    #[must_use]
    pub fn last_resort_list(self: &Arc<Self>) -> FaceList {
        FaceList::of_app(self, LAST_RESORT_FAMILIES)
    }

    /// The set's own regular faces of [`LAST_RESORT_FAMILIES`], the installed faces left out.
    fn own_last_resort_faces(&self) -> Vec<Arc<FontFace>> {
        LAST_RESORT_FAMILIES
            .iter()
            .filter_map(|family| self.face(family, FontStyle::default()))
            .collect()
    }

    /// The file of `family` in `style` when it has not arrived, asking for it.
    #[must_use]
    pub fn waiting_of(&self, family: &str, style: FontStyle) -> Option<WaitingFace> {
        match self.lookup(family, style) {
            AppLookup::Waiting(waiting) => Some(waiting),
            AppLookup::Face(_) | AppLookup::Absent => None,
        }
    }

    /// Whether the set's regular face of `family` may carry `ch`: false only when the set
    /// knows without reading the file that it has no glyph for it. A family the set does not
    /// know may carry anything.
    #[must_use]
    pub fn may_carry(&self, family: &str, ch: char) -> bool {
        let wanted = AppStyle::of(FontStyle::default());
        self.files
            .iter()
            .position(|file| {
                (file.style == wanted || file.style == AppStyle::Variable)
                    && Self::answers_to(file, family)
            })
            .is_none_or(|index| coverage::may_carry(&self.files[index].sha256, ch))
    }

    /// Whether a chain over the set ends in at least one face. The list is asked entry by
    /// entry, in order, up to the first face or the first file that has not arrived (a face
    /// that will come, so none is asked after it): a set over a missing folder or a source
    /// with none of the files reads none of its own, and without installed faces no run finds
    /// a face; [`failures`](Self::failures) says why. A set none of whose files has arrived
    /// reads no face yet.
    #[must_use]
    pub fn reads_a_face(&self) -> bool {
        for family in LAST_RESORT_FAMILIES {
            match self.lookup(family, FontStyle::default()) {
                AppLookup::Face(_) => return true,
                AppLookup::Waiting(_) => return false,
                AppLookup::Absent => {}
            }
        }
        !self.rescue_faces().is_empty()
    }

    /// Whether the set reads at least one of its own [`LAST_RESORT_FAMILIES`] faces, the
    /// installed faces left out: false when its files are missing, whatever the machine has
    /// installed.
    #[must_use]
    pub fn reads_an_own_face(&self) -> bool {
        LAST_RESORT_FAMILIES.iter().any(|family| {
            matches!(
                self.lookup(family, FontStyle::default()),
                AppLookup::Face(_)
            )
        })
    }

    /// Fails when the set reads no face ([`reads_a_face`](Self::reads_a_face)), naming the first
    /// file that did not read. Measuring text through such a set walks the whole failing chain for
    /// every fragment, which takes minutes and shows nothing.
    ///
    /// # Errors
    ///
    /// [`AppFontError::NoFace`] carrying the first failure the set recorded.
    pub fn require_a_face(&self) -> Result<(), AppFontError> {
        if self.reads_a_face() {
            return Ok(());
        }
        Err(AppFontError::NoFace {
            first: self.failures().into_iter().next().unwrap_or_default(),
        })
    }

    /// The bytes of every face read so far: what this set holds in memory.
    #[must_use]
    pub fn held_bytes(&self) -> usize {
        self.held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .flatten()
            .map(|face| face.data().len())
            .sum()
    }

    /// The files that could not be used, in the order they were asked for.
    #[must_use]
    pub fn failures(&self) -> Vec<String> {
        self.failures
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    /// The files of the set asked for that have not arrived yet, by file name: what a host
    /// fetches next from where it keeps the set. The hosted files are
    /// [`Self::pending_hosted`]. A file the source holds now ([`AppFontSource::has_arrived`])
    /// is not pending, whether or not a lookup asked for it again since: the text that waited
    /// for it may have been measured in another face once an earlier face arrived.
    #[must_use]
    pub fn pending(&self) -> Vec<String> {
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|file| !self.source.has_arrived(file))
            .cloned()
            .collect()
    }

    /// The hosted files asked for that have not arrived yet, as the host named them
    /// ([`HostedFonts::pending`]): what a host fetches next, from the addresses it gave.
    #[must_use]
    pub fn pending_hosted(&self) -> Vec<String> {
        self.hosted
            .as_ref()
            .map(|hosted| hosted.pending())
            .unwrap_or_default()
    }

    /// The faces that arrived since the set was made: the source's
    /// [`generation`](AppFontSource::generation) and the hosted files supplied or given up
    /// ([`HostedFonts::generation`]). A build measured at another generation may have drawn a
    /// family in a face that stood in for one that arrived since.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.source.generation() + self.hosted.as_ref().map_or(0, |h| h.generation())
    }

    /// Whether a file the source answered `WouldBlock` for may be read now
    /// ([`AppFontSource::has_arrived`]).
    #[must_use]
    pub fn has_arrived(&self, file: &str) -> bool {
        self.source.has_arrived(file)
    }

    /// Whether `waiting`, a file a lookup waited for, may be read now: a hosted file
    /// ([`HOSTED_GROUP`]) was supplied or given up, any other is as [`Self::has_arrived`].
    #[must_use]
    pub fn has_arrived_face(&self, waiting: &WaitingFace) -> bool {
        if waiting.group == HOSTED_GROUP {
            return self
                .hosted
                .as_ref()
                .is_none_or(|hosted| hosted.has_arrived(&waiting.file));
        }
        self.source.has_arrived(&waiting.file)
    }

    fn load(&self, index: usize) -> Loaded {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(face) = held.get(&index) {
            return Loaded::of(face.clone());
        }
        let file = &self.files[index];
        let face = match self.read_checked(file) {
            Ok(face) => {
                self.pending
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .remove(&file.file);
                Some(Arc::new(face))
            }
            Err(AppFontError::Read { error, .. }) if error.kind() == io::ErrorKind::WouldBlock => {
                // Not arrived yet: asked again on the next request.
                self.pending
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(file.file.clone());
                return Loaded::Waiting;
            }
            Err(error) => {
                self.failures
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(error);
                None
            }
        };
        held.insert(index, face.clone());
        Loaded::of(face)
    }

    fn read_checked(&self, file: &AppFontFile) -> Result<FontFace, AppFontError> {
        let bytes = self
            .source
            .read(&file.file)
            .map_err(|error| AppFontError::Read {
                file: file.file.clone(),
                error,
            })?;
        let digest: [u8; 32] = Sha256::digest(bytes.as_slice()).into();
        if digest != file.sha256 {
            return Err(AppFontError::Hash {
                file: file.file.clone(),
            });
        }
        FontFace::from_shared(bytes, 0).map_err(|error| AppFontError::Parse {
            file: file.file.clone(),
            error,
        })
    }
}

/// What [`AppFonts::lookup`] answers for a family in a style.
#[derive(Debug, Clone)]
pub enum AppLookup {
    /// The face, read and checked.
    Face(Arc<FontFace>),
    /// The set holds the face, and its file has not arrived: the source answered
    /// [`io::ErrorKind::WouldBlock`] (a group the apps fetch only on the user's
    /// confirmation, or a file a browser is still fetching).
    Waiting(WaitingFace),
    /// The set holds no such face, or its file could not be used.
    Absent,
}

/// A file of the set that text asked for and that has not arrived.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WaitingFace {
    /// The file, by file name.
    pub file: String,
    /// Its group ([`AppFontGroup::id`]).
    pub group: String,
}

impl WaitingFace {
    fn of(file: &AppFontFile) -> Self {
        Self {
            file: file.file.clone(),
            group: file.group.clone(),
        }
    }
}

/// What reading one file of the set gave.
enum Loaded {
    Face(Arc<FontFace>),
    Waiting,
    Failed,
}

impl Loaded {
    fn of(face: Option<Arc<FontFace>>) -> Self {
        face.map_or(Self::Failed, Self::Face)
    }
}

#[cfg(test)]
mod tests;
