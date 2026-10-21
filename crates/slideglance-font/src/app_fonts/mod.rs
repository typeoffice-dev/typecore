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

use crate::font_report::FontReport;
use crate::font_resolver::{BufferFontResolver, FontResolver, FontVariantResolver};
use crate::opentype::{FontError, FontFace};
use crate::text_measurer::FontStyle;

const LOCK: &str = include_str!("../../../../fonts/fonts.lock");

/// The families that end the resolution chain, in the order the chain tries them, each read in
/// its regular style.
///
/// Liberation Sans is first because a family nothing maps draws in it (the design's last row:
/// Latin text of an unknown family takes Liberation Sans). The rest carry the scripts it lacks;
/// [`crate::last_resort::face_for_text`] takes the first face covering a run, so their order
/// matters only where two of them cover the same characters.
pub const LAST_RESORT_FAMILIES: &[&str] = &[
    "Liberation Sans",
    "Noto Sans CJK KR",
    "Noto Sans Arabic",
    "Noto Sans Hebrew",
    "Noto Sans Devanagari",
    "Noto Sans Thai",
    "STIX Two Math",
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
    /// The set reads none of the [`LAST_RESORT_FAMILIES`] faces: its folder is missing or
    /// holds none of the files, so no run finds a face.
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
        files.push(AppFontFile {
            file: file.to_string(),
            family: family.to_string(),
            also: fields.get("also").map(|name| (*name).to_string()),
            style,
            group: group.to_string(),
            essential,
            bytes,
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
    /// that measured text waiting for it measures that text again once it has; the default
    /// answers yes, so a source that cannot tell has every waiting text measured again at each
    /// arrival.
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
        })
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
    /// read.
    #[must_use]
    pub fn last_resort_faces(&self) -> Vec<Arc<FontFace>> {
        LAST_RESORT_FAMILIES
            .iter()
            .filter_map(|family| self.face(family, FontStyle::default()))
            .collect()
    }

    /// Whether the set reads at least one of [`LAST_RESORT_FAMILIES`], the faces every resolver
    /// chain ends in. A set over a missing folder or a source with none of the files reads
    /// none: no run finds a face, and [`failures`](Self::failures) says why.
    #[must_use]
    pub fn reads_a_face(&self) -> bool {
        LAST_RESORT_FAMILIES
            .iter()
            .any(|family| self.face(family, FontStyle::default()).is_some())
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

    /// The files asked for that have not arrived yet, by file name: what a host fetches next.
    #[must_use]
    pub fn pending(&self) -> Vec<String> {
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .cloned()
            .collect()
    }

    /// The source's [`generation`](AppFontSource::generation): a build measured at another
    /// generation may have drawn a family in a face that stood in for one that arrived since.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.source.generation()
    }

    /// Whether a file the source answered `WouldBlock` for may be read now
    /// ([`AppFontSource::has_arrived`]).
    #[must_use]
    pub fn has_arrived(&self, file: &str) -> bool {
        self.source.has_arrived(file)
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

/// The deck's own faces, then the app set: the first link of every chain a deck is measured
/// and drawn with.
///
/// The deck's faces (embedded and from its `fonts/` folder) answer first, by every name they
/// report; a family they do not carry is read from the app set. The substitution table, the
/// glyph-link lists and the last resort wrap this from outside
/// ([`crate::font_resolver::standard_resolver_chain`]).
pub struct DeckFontResolver {
    deck: BufferFontResolver,
    app: Arc<AppFonts>,
    /// Where an app-set face asked for whose file has not arrived is recorded
    /// ([`FontReport::record_waiting`]).
    report: Option<Arc<FontReport>>,
}

impl DeckFontResolver {
    /// `deck`'s faces ahead of `app`'s.
    #[must_use]
    pub fn new(deck: BufferFontResolver, app: Arc<AppFonts>) -> Self {
        Self {
            deck,
            app,
            report: None,
        }
    }

    /// [`new`](Self::new), recording into `report` every app-set face asked for whose file
    /// has not arrived, so the text that asked for it is known to wait for its group.
    #[must_use]
    pub fn reporting(
        deck: BufferFontResolver,
        app: Arc<AppFonts>,
        report: Arc<FontReport>,
    ) -> Self {
        Self {
            deck,
            app,
            report: Some(report),
        }
    }

    /// The app set's face of `family` in `style`, recording a file that has not arrived.
    fn app_face(&self, family: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        match self.app.lookup(family, style) {
            AppLookup::Face(face) => Some(face),
            AppLookup::Waiting(waiting) => {
                if let Some(report) = &self.report {
                    report.record_waiting(waiting);
                }
                None
            }
            AppLookup::Absent => None,
        }
    }
}

impl FontResolver for DeckFontResolver {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        self.deck
            .resolve(name)
            .or_else(|| self.app_face(name, FontStyle::default()))
    }

    fn resolve_variant_face(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        self.resolve_variant(name, style)
    }

    fn declared_faces(&self) -> Vec<Arc<FontFace>> {
        self.deck.declared_faces()
    }
}

impl FontVariantResolver for DeckFontResolver {
    fn resolve_variant(&self, name: &str, style: FontStyle) -> Option<Arc<FontFace>> {
        // A deck that carries the family answers for all of its styles, so a bold run of a
        // deck face is never drawn in the app set's bold of a same-named family.
        if self.deck.resolve(name).is_some() {
            return self.deck.resolve_variant(name, style);
        }
        if !style.bold && !style.italic {
            return None;
        }
        self.app_face(name, style)
    }
}

#[cfg(test)]
mod tests;
