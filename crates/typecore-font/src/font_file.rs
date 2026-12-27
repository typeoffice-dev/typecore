//! A font file on disk whose faces are known before the file is read.
//!
//! Opening one reads the file's table directory and, for each face, the
//! tables a measurer registers it by (`head`, `hhea`, `maxp`, `name`,
//! `OS/2`, `fvar`): a few kilobytes of a file that can be a hundred
//! megabytes. Those tables are copied into a small sfnt of their own per
//! face, so a [`FontFace`] made from the file answers its
//! weight, its names and which tables it carries from the same bytes the
//! whole file would give. The whole file is read the first time a face is
//! asked a question those tables cannot answer: a glyph, an advance, a
//! shaping plan.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::SystemTime;

use sha2::{Digest, Sha256};
use ttf_parser::Tag;

use crate::embedding::{Licence, licence};
use crate::{FontError, FontFace};

/// The tables copied into a face's header sfnt: what `ttf-parser` needs
/// to parse a face at all (`head`, `hhea`, `maxp`) and what a measurer
/// registers a face by (`name`, `OS/2`, `fvar`).
const HEADER_TABLES: [&[u8; 4]; 6] = [b"head", b"hhea", b"maxp", b"name", b"OS/2", b"fvar"];

/// Why a font file could not be opened.
#[derive(Debug)]
pub enum FontFileError {
    /// The file could not be read.
    Io(io::Error),
    /// The file is not an sfnt or collection this reader understands.
    NotAFont,
}

impl fmt::Display for FontFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "font file could not be read: {e}"),
            Self::NotAFont => write!(f, "not an OpenType font or collection"),
        }
    }
}

impl std::error::Error for FontFileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::NotAFont => None,
        }
    }
}

impl From<io::Error> for FontFileError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// One face of a [`FontFile`] as its header tables give it.
#[derive(Debug)]
pub(crate) struct FaceHeader {
    /// A single-face sfnt holding [`HEADER_TABLES`] as the file has them.
    pub(crate) sfnt: Arc<Vec<u8>>,
    /// Every table the face's directory lists, in the file.
    pub(crate) tags: Vec<Tag>,
}

/// A font file whose faces are known from their header tables and whose
/// bytes are read on first use.
pub struct FontFile {
    path: PathBuf,
    len: u64,
    modified: Option<SystemTime>,
    faces: Vec<FaceHeader>,
    /// The whole file once read; `None` inside when it could not be read
    /// again as it was when opened.
    bytes: OnceLock<Option<Arc<Vec<u8>>>>,
    /// The SHA-256 of [`Self::bytes`], computed the first time it is asked.
    sha256: OnceLock<Option<[u8; 32]>>,
}

impl fmt::Debug for FontFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FontFile")
            .field("path", &self.path)
            .field("faces", &self.faces.len())
            .field("loaded", &self.is_loaded())
            .finish_non_exhaustive()
    }
}

impl FontFile {
    /// Read the table directory of the file at `path` and the header
    /// tables of each face it holds.
    ///
    /// # Errors
    ///
    /// [`FontFileError::Io`] when the file does not read;
    /// [`FontFileError::NotAFont`] when it is not an sfnt or a collection.
    pub fn open(path: &Path) -> Result<Self, FontFileError> {
        let meta = fs::metadata(path)?;
        let mut file = File::open(path)?;
        let tag = read_u32(&mut file, 0)?;
        let offsets: Vec<u32> = if tag == u32::from_be_bytes(*b"ttcf") {
            let count = read_u32(&mut file, 8)?;
            if count == 0 || count > 1024 {
                return Err(FontFileError::NotAFont);
            }
            let mut table = vec![0u8; count as usize * 4];
            file.seek(SeekFrom::Start(12))?;
            file.read_exact(&mut table)?;
            table
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]]))
                .collect()
        } else {
            vec![0]
        };
        let faces = offsets
            .into_iter()
            .map(|offset| read_face_header(&mut file, u64::from(offset)))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            path: path.to_path_buf(),
            len: meta.len(),
            modified: meta.modified().ok(),
            faces,
            bytes: OnceLock::new(),
            sha256: OnceLock::new(),
        })
    }

    /// The file's path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// How many faces the file holds.
    #[must_use]
    pub fn face_count(&self) -> u32 {
        u32::try_from(self.faces.len()).unwrap_or(u32::MAX)
    }

    /// Whether the file's size and modification time are still `meta`'s.
    #[must_use]
    pub fn matches(&self, meta: &fs::Metadata) -> bool {
        self.len == meta.len() && self.modified == meta.modified().ok()
    }

    /// Whether the whole file has been read.
    #[must_use]
    pub fn is_loaded(&self) -> bool {
        self.bytes.get().is_some_and(Option::is_some)
    }

    /// The whole file, read on the first call. `None` when the file is
    /// gone or no longer the file that was opened, which a face then
    /// answers from its header tables alone: its glyphs read as missing.
    #[must_use]
    pub fn bytes(&self) -> Option<&Arc<Vec<u8>>> {
        self.bytes
            .get_or_init(|| {
                let meta = fs::metadata(&self.path).ok()?;
                if !self.matches(&meta) {
                    return None;
                }
                fs::read(&self.path).ok().map(Arc::new)
            })
            .as_ref()
    }

    /// The SHA-256 of the whole file, reading it on the first call; `None`
    /// when [`Self::bytes`] is.
    #[must_use]
    pub fn sha256(&self) -> Option<[u8; 32]> {
        *self.sha256.get_or_init(|| {
            self.bytes()
                .map(|bytes| Sha256::digest(bytes.as_slice()).into())
        })
    }

    /// The file's length in bytes when it was opened.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.len
    }

    /// Whether the licence of every face the file holds allows its outlines to go with a
    /// document ([`Licence::allows_outlines`]), read from the header tables. A face that states
    /// no `OS/2` table is under no restriction.
    #[must_use]
    pub fn allows_embedding(&self) -> bool {
        self.faces
            .iter()
            .all(|face| licence(&face.sfnt, 0).is_none_or(Licence::allows_outlines))
    }

    pub(crate) fn face(&self, index: u32) -> Option<&FaceHeader> {
        self.faces.get(index as usize)
    }

    /// Whether face `index` carries table `tag`, read from its directory.
    #[must_use]
    pub fn face_has_table(&self, index: u32, tag: Tag) -> bool {
        self.face(index).is_some_and(|f| f.tags.contains(&tag))
    }
}

/// A measurement font as a host hands it over: bytes it has read, or a
/// file read when a face of it is first measured with.
#[derive(Clone, Debug)]
pub enum FontSource {
    /// The bytes of a font file or collection.
    Bytes(Arc<Vec<u8>>),
    /// A file whose faces are read on first use.
    File(Arc<FontFile>),
}

impl From<Arc<Vec<u8>>> for FontSource {
    fn from(bytes: Arc<Vec<u8>>) -> Self {
        Self::Bytes(bytes)
    }
}

impl FontSource {
    /// How many faces the source holds.
    #[must_use]
    pub fn face_count(&self) -> u32 {
        match self {
            Self::Bytes(bytes) => ttf_parser::fonts_in_collection(bytes).unwrap_or(1),
            Self::File(file) => file.face_count(),
        }
    }

    /// Face `index` of the source.
    ///
    /// # Errors
    ///
    /// [`FontError`] when the face does not parse.
    pub fn face(&self, index: u32) -> Result<FontFace, FontError> {
        match self {
            Self::Bytes(bytes) => FontFace::from_shared(Arc::clone(bytes), index),
            Self::File(file) => FontFace::from_file(Arc::clone(file), index),
        }
    }

    /// Whether face `index` carries table `tag`, without reading a file
    /// that has not been read.
    #[must_use]
    pub fn face_has_table(&self, index: u32, tag: Tag) -> bool {
        match self {
            Self::Bytes(bytes) => {
                ttf_parser::RawFace::parse(bytes, index).is_ok_and(|raw| raw.table(tag).is_some())
            }
            Self::File(file) => file.face_has_table(index, tag),
        }
    }

    /// The whole file's bytes, read now for a file source; `None` when it
    /// cannot be read.
    #[must_use]
    pub fn bytes(&self) -> Option<Arc<Vec<u8>>> {
        match self {
            Self::Bytes(bytes) => Some(Arc::clone(bytes)),
            Self::File(file) => file.bytes().cloned(),
        }
    }
}

fn read_u32(file: &mut File, at: u64) -> io::Result<u32> {
    let mut buf = [0u8; 4];
    file.seek(SeekFrom::Start(at))?;
    file.read_exact(&mut buf)?;
    Ok(u32::from_be_bytes(buf))
}

/// The header sfnt and table list of the face whose offset table starts
/// at `at`.
fn read_face_header(file: &mut File, at: u64) -> Result<FaceHeader, FontFileError> {
    let mut head = [0u8; 12];
    file.seek(SeekFrom::Start(at))?;
    file.read_exact(&mut head)?;
    let version = [head[0], head[1], head[2], head[3]];
    let count = u16::from_be_bytes([head[4], head[5]]) as usize;
    if count == 0 || count > 512 {
        return Err(FontFileError::NotAFont);
    }
    let mut records = vec![0u8; count * 16];
    file.read_exact(&mut records)?;
    let mut tags = Vec::with_capacity(count);
    let mut kept: Vec<([u8; 4], [u8; 4], Vec<u8>)> = Vec::new();
    for record in records.as_chunks::<16>().0 {
        let tag = [record[0], record[1], record[2], record[3]];
        tags.push(Tag::from_bytes(&tag));
        if !HEADER_TABLES.iter().any(|t| **t == tag) {
            continue;
        }
        let checksum = [record[4], record[5], record[6], record[7]];
        let offset = u32::from_be_bytes([record[8], record[9], record[10], record[11]]);
        let length = u32::from_be_bytes([record[12], record[13], record[14], record[15]]);
        let mut table = vec![0u8; length as usize];
        file.seek(SeekFrom::Start(u64::from(offset)))?;
        file.read_exact(&mut table)?;
        kept.push((tag, checksum, table));
    }
    Ok(FaceHeader {
        sfnt: Arc::new(build_sfnt(version, &kept)),
        tags,
    })
}

/// A single-face sfnt of `tables`, in tag order, each 4-byte aligned.
fn build_sfnt(version: [u8; 4], tables: &[([u8; 4], [u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut sorted: Vec<&([u8; 4], [u8; 4], Vec<u8>)> = tables.iter().collect();
    sorted.sort_by_key(|(tag, _, _)| *tag);
    let count = u16::try_from(sorted.len()).unwrap_or(u16::MAX);
    let mut out = Vec::new();
    out.extend_from_slice(&version);
    out.extend_from_slice(&count.to_be_bytes());
    // searchRange, entrySelector, rangeShift: not read by the parser.
    out.extend_from_slice(&[0; 6]);
    let mut offset = 12 + 16 * sorted.len();
    let mut body = Vec::new();
    for (tag, checksum, data) in &sorted {
        out.extend_from_slice(tag);
        out.extend_from_slice(checksum);
        out.extend_from_slice(&u32::try_from(offset).unwrap_or(u32::MAX).to_be_bytes());
        out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(u32::MAX).to_be_bytes());
        body.extend_from_slice(data);
        let pad = (4 - data.len() % 4) % 4;
        body.resize(body.len() + pad, 0);
        offset += data.len() + pad;
    }
    out.extend_from_slice(&body);
    out
}
