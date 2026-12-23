//! The faces of a document's own fonts, kept by content ([`DocumentFaces`]): the font files of its
//! folder's `fonts/`, and the faces it embeds in its package, which the product lists and reads
//! ([`EmbeddedList`], [`EmbeddedPart`]). Each is registered under the names its faces report,
//! or under the typeface the document's list names for an embedded face.
//!
//! A file or part is read and parsed once per content: [`DocumentFaces`] keeps each file's faces by
//! its identity, which the document's files and assets give without reading a released file
//! again, and a build with the same content takes the faces kept, with what they computed for
//! the build before.
//!
//! Bound: one entry per distinct content under `fonts/` and one per embedded part (per
//! typeface) in the last call.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typecore_font::{FontFace, ParsedSetFont, SetFont, is_ttc, ttc_face_count};
use typecore_model::assets::{AssetId, Assets, DocumentFiles};

use crate::fonts::{FONT_FOLDER, is_font_path};

thread_local! {
    /// The font files read and parsed on this thread, the work a caller sharing one
    /// [`DocumentFaces`] between its build and its review is counted by.
    static PARSES: Cell<u64> = const { Cell::new(0) };
}

/// The font files read and parsed on the calling thread so far, the files under `fonts/`
/// and the embedded parts alike, by every [`DocumentFaces`].
pub fn face_parses() -> u64 {
    PARSES.with(Cell::get)
}

/// A font the document supplies that gave nothing to measure with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadFace {
    /// The typeface the document's list names for an embedded face; `None` for a file of the
    /// folder, which no list names.
    pub typeface: Option<String>,
    /// Where the font came from: the relationship ID of an embedded face, or the
    /// folder-relative path of a file under `fonts/`.
    pub source: String,
    pub reason: UnreadReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnreadReason {
    /// No font relationship of the document has the ID, or its file is not in the document.
    Missing,
    /// The face is MicroType Express compressed and does not decode.
    Compressed,
    /// The file holds no font.
    Malformed,
    /// A file of the folder's `fonts/` that is not a font file.
    NotAFont,
    /// The document does not let its embedded faces be used.
    NotEnabled,
    /// The part is a bare sfnt rather than the container the product reads.
    Bare,
}

/// One font file of the folder's `fonts/` the layout measured with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderFace {
    /// The file's content identity ([`AssetId`]).
    pub file: [u8; 32],
    /// Every family name its faces answer to, as
    /// [`typecore_font::InstalledRecord::named`] spells them.
    pub names: BTreeSet<String>,
}

/// What an embedded part gave, as it is kept: the product reads a part's bytes into one.
#[derive(Clone)]
pub enum EmbeddedPart {
    /// The face, every font of the part parsed.
    Face(Arc<ParsedSetFont>),
    /// The part gave no font file.
    Unread(UnreadReason),
    /// The part gave a font file that does not parse, with the parser's message.
    Invalid(String),
}

/// The faces a document embeds, as its product lists them: whether the document lets them be
/// used, and each typeface with the relationship IDs of its faces and the path each names.
pub struct EmbeddedList {
    pub enabled: bool,
    pub typefaces: Vec<EmbeddedTypeface>,
}

/// One typeface of an [`EmbeddedList`]: its faces' relationship IDs, in order, each with the
/// path of the part it names, `None` where no font relationship has the ID.
pub struct EmbeddedTypeface {
    pub typeface: String,
    pub faces: Vec<(String, Option<String>)>,
}

/// The embedded faces of one document.
#[derive(Default)]
pub struct Embedded {
    /// The faces that parsed, in the order the list names them.
    pub faces: Vec<Arc<ParsedSetFont>>,
    /// The parser's message for the first face that was read and did not parse.
    pub invalid: Option<String>,
    /// The parts that gave no font.
    pub unread: Vec<UnreadFace>,
    /// The parts read and parsed in this call because none was kept for them.
    pub parsed: u64,
}

/// An embedded part by the typeface that names it, its path and the identity of its content.
type Key = (String, String, AssetId);

/// The faces of a document's own fonts, kept by content: the files under `fonts/` and the
/// parts its product lists as embedded.
#[derive(Default)]
pub struct DocumentFaces {
    /// Each content's faces, or none where it holds no font.
    parsed: BTreeMap<AssetId, Option<Arc<ParsedSetFont>>>,
    /// What each embedded part gave.
    embedded: BTreeMap<Key, EmbeddedPart>,
    /// Files and parts read and parsed so far.
    parses: u64,
}

impl DocumentFaces {
    /// Faces of its own that hold what these hold, each parsed font shared, and have parsed
    /// nothing yet.
    #[must_use]
    pub fn fork(&self) -> Self {
        DocumentFaces {
            parsed: self.parsed.clone(),
            embedded: self.embedded.clone(),
            parses: 0,
        }
    }

    /// The folder's fonts, in path order, and the files under `fonts/` with a font extension
    /// that hold no font, from what is kept where the content is unchanged.
    pub fn faces(
        &mut self,
        files: &dyn DocumentFiles,
    ) -> (Vec<Arc<ParsedSetFont>>, Vec<UnreadFace>) {
        let mut faces = Vec::new();
        let mut unread = Vec::new();
        let mut kept = BTreeMap::new();
        for path in files
            .paths_under(FONT_FOLDER)
            .filter(|path| is_font_path(path))
        {
            let missing = || UnreadFace {
                typeface: None,
                source: path.to_string(),
                reason: UnreadReason::Missing,
            };
            let Ok(id) = files.id(path) else {
                unread.push(missing());
                continue;
            };
            let parsed = match self.parsed.remove(&id).or_else(|| kept.get(&id).cloned()) {
                Some(parsed) => parsed,
                None => {
                    let Ok(bytes) = files.read(path) else {
                        unread.push(missing());
                        continue;
                    };
                    self.count(1);
                    parse(Arc::new(bytes.to_vec()))
                }
            };
            match &parsed {
                Some(font) => faces.push(Arc::clone(font)),
                None => unread.push(UnreadFace {
                    typeface: None,
                    source: path.to_string(),
                    reason: UnreadReason::NotAFont,
                }),
            }
            kept.insert(id, parsed);
        }
        self.parsed = kept;
        (faces, unread)
    }

    /// The faces `list` names, read from `assets`, from what is kept where a part's content is
    /// unchanged; `read` gives what a part's bytes, stored at a path, give for a typeface. A
    /// part kept before and absent now is let go; no list lets every part go.
    pub fn embedded(
        &mut self,
        list: Option<&EmbeddedList>,
        assets: &Assets,
        read: &dyn Fn(&[u8], &str, &str) -> EmbeddedPart,
    ) -> Embedded {
        let mut out = Embedded::default();
        let mut kept = BTreeMap::new();
        let Some(list) = list else {
            self.embedded = kept;
            return out;
        };
        for entry in &list.typefaces {
            let typeface = &entry.typeface;
            for (r_id, path) in &entry.faces {
                let unread = |reason| UnreadFace {
                    typeface: Some(typeface.clone()),
                    source: r_id.clone(),
                    reason,
                };
                if !list.enabled {
                    out.unread.push(unread(UnreadReason::NotEnabled));
                    continue;
                }
                let (key, part) = match self.part(assets, typeface, path.as_deref(), &kept, read) {
                    Ok((key, part, parsed)) => {
                        out.parsed += u64::from(parsed);
                        (key, part)
                    }
                    Err(reason) => {
                        out.unread.push(unread(reason));
                        continue;
                    }
                };
                match &part {
                    EmbeddedPart::Face(face) => out.faces.push(Arc::clone(face)),
                    EmbeddedPart::Unread(reason) => out.unread.push(unread(*reason)),
                    EmbeddedPart::Invalid(message) => {
                        out.invalid.get_or_insert_with(|| message.clone());
                    }
                }
                kept.insert(key, part);
            }
        }
        self.embedded = kept;
        self.count(out.parsed);
        out
    }

    /// The part at `path`, kept or read and parsed now, with its key and whether it was read.
    ///
    /// # Errors
    ///
    /// [`UnreadReason::Missing`] when no path was found for it or its file cannot be loaded.
    /// Neither is kept: the list and the files may be whole again in the next call.
    fn part(
        &mut self,
        assets: &Assets,
        typeface: &str,
        path: Option<&str>,
        kept: &BTreeMap<Key, EmbeddedPart>,
        read: &dyn Fn(&[u8], &str, &str) -> EmbeddedPart,
    ) -> Result<(Key, EmbeddedPart, bool), UnreadReason> {
        let path = path.ok_or(UnreadReason::Missing)?;
        let id = assets.id(path).ok_or(UnreadReason::Missing)?;
        let key = (typeface.to_owned(), path.to_owned(), id);
        if let Some(part) = self
            .embedded
            .remove(&key)
            .or_else(|| kept.get(&key).cloned())
        {
            return Ok((key, part, false));
        }
        let bytes = assets.load(path).map_err(|_| UnreadReason::Missing)?;
        let part = read(&bytes, path, typeface);
        Ok((key, part, true))
    }

    /// The font files of the folder as the last [`Self::faces`] read them, by content and in
    /// content order, each with the family names its faces answer to.
    pub fn folder_faces(&self) -> Vec<FolderFace> {
        self.parsed
            .iter()
            .filter_map(|(id, font)| {
                font.as_ref().map(|font| FolderFace {
                    file: id.0,
                    names: font.normalized_names(),
                })
            })
            .collect()
    }

    /// Files and parts read and parsed so far.
    pub fn parses(&self) -> u64 {
        self.parses
    }

    /// The contents kept.
    pub fn held(&self) -> usize {
        self.parsed.len() + self.embedded.len()
    }

    fn count(&mut self, parsed: u64) {
        self.parses += parsed;
        PARSES.with(|p| p.set(p.get() + parsed));
    }
}

/// The faces of a file, or none where it is not a font every face of which parses.
fn parse(bytes: Arc<Vec<u8>>) -> Option<Arc<ParsedSetFont>> {
    if !every_face_parses(&bytes) {
        return None;
    }
    let font = SetFont {
        bytes,
        family: None,
    };
    ParsedSetFont::parse(&font).ok().map(Arc::new)
}

/// Whether the file holds at least one face and every face of it parses: the test the
/// resolver of the document's own faces applies when it registers a file, which fails the
/// whole layout on a file that does not pass it.
fn every_face_parses(bytes: &Arc<Vec<u8>>) -> bool {
    let count = if is_ttc(bytes) {
        ttc_face_count(bytes)
    } else {
        Some(1)
    };
    count.is_some_and(|n| {
        n > 0 && (0..n).all(|i| FontFace::from_shared(Arc::clone(bytes), i).is_ok())
    })
}
