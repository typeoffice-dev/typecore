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

use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use sha2::{Digest, Sha256};

use crate::font_resolver::{BufferFontResolver, FontResolver, FontVariantResolver};
use crate::opentype::{FontError, FontFace};
use crate::text_measurer::FontStyle;

const LOCK: &str = include_str!("../../../fonts/fonts.lock");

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
    /// The SHA-256 the bytes must have.
    pub sha256: [u8; 32],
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
}

impl fmt::Display for AppFontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lock { line, message } => write!(f, "fonts.lock line {line}: {message}"),
            Self::Read { file, error } => write!(f, "app font {file} could not be read: {error}"),
            Self::Hash { file } => write!(f, "app font {file} is not the file fonts.lock pins"),
            Self::Parse { file, error } => write!(f, "app font {file} does not parse: {error}"),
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
        let value = value
            .trim()
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
            .ok_or_else(|| bad("the value is not a quoted string"))?;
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
        files.push(AppFontFile {
            file: file.to_string(),
            family: family.to_string(),
            also: fields.get("also").map(|name| (*name).to_string()),
            style,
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
    /// Whatever kept the source from reading it; `NotFound` when it holds no such file.
    fn read(&self, file: &str) -> io::Result<Arc<Vec<u8>>>;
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
        std::fs::read(self.dir.join(file)).map(Arc::new)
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

/// The app font set over one source, reading each file on first request.
pub struct AppFonts {
    files: Vec<AppFontFile>,
    source: Box<dyn AppFontSource>,
    /// Parsed faces by index into `files`; `None` records a file that failed.
    held: Mutex<BTreeMap<usize, Option<Arc<FontFace>>>>,
    failures: Mutex<Vec<AppFontError>>,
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
        })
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
        let wanted = AppStyle::of(style);
        let pick = |accept: AppStyle| {
            self.files
                .iter()
                .position(|file| file.style == accept && Self::answers_to(file, family))
        };
        let index = pick(wanted).or_else(|| {
            if wanted == AppStyle::Regular {
                pick(AppStyle::Variable)
            } else {
                None
            }
        })?;
        self.load(index)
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

    fn load(&self, index: usize) -> Option<Arc<FontFace>> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(face) = held.get(&index) {
            return face.clone();
        }
        let file = &self.files[index];
        let face = match self.read_checked(file) {
            Ok(face) => Some(Arc::new(face)),
            Err(error) => {
                self.failures
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(error);
                None
            }
        };
        held.insert(index, face.clone());
        face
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
}

impl DeckFontResolver {
    /// `deck`'s faces ahead of `app`'s.
    #[must_use]
    pub fn new(deck: BufferFontResolver, app: Arc<AppFonts>) -> Self {
        Self { deck, app }
    }
}

impl FontResolver for DeckFontResolver {
    fn resolve(&self, name: &str) -> Option<Arc<FontFace>> {
        self.deck
            .resolve(name)
            .or_else(|| self.app.face(name, FontStyle::default()))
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
        self.app.face(name, style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_reads_and_every_family_has_a_regular_face() {
        let files = app_font_files().expect("the lock reads");
        assert!(files.len() > 40, "{}", files.len());
        let mut families: Vec<&str> = files.iter().map(|f| f.family.as_str()).collect();
        families.dedup();
        for family in families {
            assert!(
                files.iter().any(|f| f.family == family
                    && matches!(f.style, AppStyle::Regular | AppStyle::Variable)),
                "{family} has no face for the plain style"
            );
        }
        for family in LAST_RESORT_FAMILIES {
            assert!(
                files.iter().any(|f| f.family == *family),
                "{family} is in the last-resort list and not in the lock"
            );
        }
    }

    #[test]
    fn a_malformed_lock_is_refused_with_its_line() {
        let text =
            "[[file]]\nfile = \"A.ttf\"\nfamily = \"A\"\nstyle = \"heavy\"\nsha256 = \"00\"\n";
        match parse_lock(text) {
            Err(AppFontError::Lock { line, message }) => {
                assert_eq!(line, 1);
                assert!(message.contains("heavy"), "{message}");
            }
            other => panic!("expected a lock error, got {other:?}"),
        }
        assert!(matches!(
            parse_lock("file = \"A.ttf\"\n"),
            Err(AppFontError::Lock { line: 1, .. })
        ));
    }

    #[test]
    fn bytes_that_are_not_the_pinned_file_are_refused() {
        let files = app_font_files().expect("the lock reads");
        let carlito = files
            .iter()
            .find(|f| f.family == "Carlito" && f.style == AppStyle::Regular)
            .expect("Carlito is pinned");
        let mut source = MemorySource::new();
        let wrong = crate::test_fonts::read("DejaVuSans.ttf").expect("fixture");
        source.insert(carlito.file.clone(), Arc::new(wrong));
        let set = AppFonts::new(source).expect("the lock reads");
        assert!(set.face("Carlito", FontStyle::default()).is_none());
        let failures = set.failures();
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(
            failures[0].contains("not the file fonts.lock pins"),
            "{}",
            failures[0]
        );
        assert_eq!(set.held_bytes(), 0);
    }

    #[test]
    fn a_family_the_source_lacks_answers_absent_and_says_why() {
        let set = AppFonts::new(MemorySource::new()).expect("the lock reads");
        assert!(set.face("Liberation Sans", FontStyle::default()).is_none());
        assert!(set.failures()[0].contains("was not supplied"));
        assert!(set.face("No Such Family", FontStyle::default()).is_none());
        assert_eq!(
            set.failures().len(),
            1,
            "an unknown family is not a failed file"
        );
    }
}
