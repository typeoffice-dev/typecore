//! The faces of a document's own fonts, kept by content ([`DocumentFaces`]): the font files of its
//! folder's `fonts/`, and the faces it embeds in its package, which the product lists
//! ([`EmbeddedList`]) and unwraps to font files. Each is registered under the names its faces
//! report, or under the typeface the document's list names for an embedded face.
//!
//! A file or part is read and parsed once per content: [`DocumentFaces`] keeps each file's faces by
//! its identity, which the document's files and assets give without reading a released file
//! again, and a build with the same content takes the faces kept, with what they computed for
//! the build before.
//!
//! Bound: one entry per distinct content under `fonts/` and one per embedded part in the last
//! call. A document's embedded font files are at most [`EMBEDDED_BYTES`] together and register
//! at most [`EMBEDDED_FACES`] faces: a part is compressed, and a list may name one part for any
//! number of typefaces. A part that takes more work to unwrap than its font file is long
//! ([`WORK_PER_BYTE`]) takes the room of a longer one, whether it gives a font or not. A font of
//! either kind that asks for more than its bytes are worth ([`within_bounds`]) is not read.

use std::cell::Cell;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typecore_font::bounds::within_bounds;
use typecore_font::{FontFace, ParsedSetFont, SetFont, is_ttc, ttc_face_count};
use typecore_model::assets::{AssetId, Assets, DocumentFiles};

use crate::fonts::{FONT_FOLDER, is_font_path};

/// How long the font files a document embeds may be together, unwrapped.
const EMBEDDED_BYTES: usize = 256 << 20;
/// The work of unwrapping a part that is worth a byte of its font file. A part an application
/// writes is decoded once and written once, and each byte of its outlines is gone through some
/// one time.
const WORK_PER_BYTE: u64 = 8;
/// How many faces a document's list of embedded fonts may register, one face counted for each
/// typeface that names it.
const EMBEDDED_FACES: usize = 4096;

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
    /// The embedded fonts are longer together, or register more faces, than are read.
    TooLarge,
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

/// Gives the font file the bytes of a part, stored at a path, hold, and adds to the count what
/// it did on the way to it, in bytes made and steps taken, also where it gives none.
pub type Unwrap<'a> = dyn Fn(&[u8], &str, &mut u64) -> Result<Vec<u8>, UnreadReason> + 'a;

/// An embedded part as it was read.
#[derive(Clone)]
struct EmbeddedPart {
    /// What it takes of [`EMBEDDED_BYTES`]: the length of the font file it gave, or what the
    /// work of unwrapping it is worth where that is more. A build that finds the part kept takes
    /// as much, so it reads the parts after it as a first build does.
    cost: usize,
    gave: Gave,
    /// The faces it gave under each typeface of the last list that names it.
    named: BTreeMap<String, Arc<ParsedSetFont>>,
}

#[derive(Clone)]
enum Gave {
    /// Every font of the part parsed.
    Font(ParsedSetFont),
    /// The part gave no font file.
    Unread(UnreadReason),
    /// The part gave a font file that does not parse, with the parser's message.
    Invalid(String),
    /// The font file did not fit beside the others and was let go.
    LetGo,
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

/// An embedded part by its path and the identity of its content.
type Key = (String, AssetId);

/// The faces of a document's own fonts, kept by content: the files under `fonts/` and the
/// parts its product lists as embedded. A copy shares the parsed faces.
#[derive(Clone, Default)]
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
    /// unchanged and through `unwrap` where it is not. A part kept before and absent now is let
    /// go; no list lets every part go.
    pub fn embedded(
        &mut self,
        list: Option<&EmbeddedList>,
        assets: &Assets,
        unwrap: &Unwrap<'_>,
    ) -> Embedded {
        let mut out = Embedded::default();
        let mut kept = BTreeMap::new();
        let mut room = EMBEDDED_BYTES;
        let mut faces = EMBEDDED_FACES;
        for entry in list.iter().flat_map(|list| &list.typefaces) {
            let typeface = &entry.typeface;
            for (r_id, path) in &entry.faces {
                let unread = |reason| UnreadFace {
                    typeface: Some(typeface.clone()),
                    source: r_id.clone(),
                    reason,
                };
                if !list.is_some_and(|list| list.enabled) {
                    out.unread.push(unread(UnreadReason::NotEnabled));
                    continue;
                }
                let key = path
                    .as_ref()
                    .and_then(|path| Some((path.clone(), assets.id(path)?)));
                let Some(key) = key else {
                    out.unread.push(unread(UnreadReason::Missing));
                    continue;
                };
                let part = match kept.entry(key) {
                    Entry::Occupied(part) => part.into_mut(),
                    Entry::Vacant(place) => {
                        let held = self.embedded.remove(place.key());
                        match self.part(held, assets, &place.key().0, &mut room, unwrap) {
                            Ok((part, parsed)) => {
                                out.parsed += u64::from(parsed);
                                place.insert(part)
                            }
                            Err(reason) => {
                                out.unread.push(unread(reason));
                                continue;
                            }
                        }
                    }
                };
                match &part.gave {
                    Gave::Font(font) => {
                        let Some(left) = faces.checked_sub(font.faces().count()) else {
                            out.unread.push(unread(UnreadReason::TooLarge));
                            continue;
                        };
                        faces = left;
                        let face = part
                            .named
                            .entry(typeface.clone())
                            .or_insert_with(|| Arc::new(font.named(typeface)));
                        out.faces.push(Arc::clone(face));
                    }
                    Gave::Unread(reason) => out.unread.push(unread(*reason)),
                    Gave::Invalid(message) => {
                        out.invalid.get_or_insert_with(|| message.clone());
                    }
                    Gave::LetGo => out.unread.push(unread(UnreadReason::TooLarge)),
                }
            }
        }
        // A typeface renamed in edit after edit leaves none of its names behind.
        let listed: BTreeSet<&str> = list
            .iter()
            .flat_map(|list| &list.typefaces)
            .map(|entry| entry.typeface.as_str())
            .collect();
        for part in kept.values_mut() {
            part.named.retain(|name, _| listed.contains(name.as_str()));
        }
        self.embedded = kept;
        self.count(out.parsed);
        out
    }

    /// The part at `path`, `held` from the call before or read and parsed now, and whether it
    /// was read. What it costs is taken from `room`; once one does not fit, none after it does.
    ///
    /// # Errors
    ///
    /// [`UnreadReason::Missing`] when its file cannot be loaded, which is not kept: the files may
    /// be whole again in the next call. [`UnreadReason::TooLarge`] when no room was left before
    /// it.
    fn part(
        &self,
        held: Option<EmbeddedPart>,
        assets: &Assets,
        path: &str,
        room: &mut usize,
        unwrap: &Unwrap<'_>,
    ) -> Result<(EmbeddedPart, bool), UnreadReason> {
        if *room == 0 {
            return Err(UnreadReason::TooLarge);
        }
        let let_go = |cost| EmbeddedPart {
            cost,
            gave: Gave::LetGo,
            named: BTreeMap::new(),
        };
        if let Some(part) = held {
            match room.checked_sub(part.cost) {
                // It holds no font file to let go.
                None if matches!(part.gave, Gave::Unread(_)) => {
                    *room = 0;
                    return Ok((part, false));
                }
                None => {
                    *room = 0;
                    return Ok((let_go(part.cost), false));
                }
                Some(left) if !matches!(part.gave, Gave::LetGo) => {
                    *room = left;
                    return Ok((part, false));
                }
                Some(_) => {}
            }
        }
        let bytes = assets.load(path).map_err(|_| UnreadReason::Missing)?;
        let mut work = 0;
        let unwrapped = unwrap(&bytes, path, &mut work);
        let worth = usize::try_from(work / WORK_PER_BYTE).unwrap_or(usize::MAX);
        let (cost, gave) = match unwrapped {
            Err(reason) => {
                *room = room.saturating_sub(worth);
                (worth, Gave::Unread(reason))
            }
            Ok(file) => {
                let cost = file.len().max(worth);
                let Some(left) = room.checked_sub(cost) else {
                    *room = 0;
                    return Ok((let_go(cost), true));
                };
                *room = left;
                let font = SetFont {
                    bytes: Arc::new(file),
                    family: None,
                };
                let gave = match ParsedSetFont::parse(&font) {
                    Ok(font) => Gave::Font(font),
                    Err(e) => Gave::Invalid(e.to_string()),
                };
                (cost, gave)
            }
        };
        let part = EmbeddedPart {
            cost,
            gave,
            named: BTreeMap::new(),
        };
        Ok((part, true))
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

/// The faces of a file, or none where it is not a font every face of which parses, or not
/// [`within_bounds`].
fn parse(bytes: Arc<Vec<u8>>) -> Option<Arc<ParsedSetFont>> {
    if !every_face_parses(&bytes) || !within_bounds(&bytes) {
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

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    const FONT: &[u8] = include_bytes!("../../../testing/fixtures/fonts/TypecoreTest-Regular.ttf");

    /// A list of `typefaces`, each with the parts it names, their relationship IDs the paths.
    fn list(typefaces: &[(&str, &[&str])]) -> EmbeddedList {
        EmbeddedList {
            enabled: true,
            typefaces: typefaces
                .iter()
                .map(|(typeface, parts)| EmbeddedTypeface {
                    typeface: (*typeface).to_owned(),
                    faces: parts
                        .iter()
                        .map(|path| ((*path).to_owned(), Some((*path).to_owned())))
                        .collect(),
                })
                .collect(),
        }
    }

    fn assets(parts: &[(&str, &[u8])]) -> Assets {
        let mut assets = Assets::new();
        for (path, bytes) in parts {
            assets.insert((*path).to_owned(), bytes.to_vec());
        }
        assets
    }

    fn too_large(embedded: &Embedded) -> Vec<&str> {
        embedded
            .unread
            .iter()
            .filter(|face| face.reason == UnreadReason::TooLarge)
            .map(|face| face.source.as_str())
            .collect()
    }

    #[test]
    fn a_part_two_typefaces_name_is_read_once_and_shared() {
        let assets = assets(&[("one", FONT)]);
        let list = list(&[("First", &["one", "one"]), ("Second", &["one"])]);
        let mut faces = DocumentFaces::default();
        let embedded = faces.embedded(Some(&list), &assets, &|bytes, _, _| Ok(bytes.to_vec()));
        assert_eq!((embedded.parsed, faces.held()), (1, 1));
        let families: Vec<_> = embedded.faces.iter().map(|face| face.family()).collect();
        assert_eq!(families, [Some("First"), Some("First"), Some("Second")]);
        let file = |face: &ParsedSetFont| {
            let (face, _) = face.faces().next().expect("a face");
            face.shared_data()
        };
        assert!(Arc::ptr_eq(
            &file(&embedded.faces[0]),
            &file(&embedded.faces[2])
        ));
        // The next build takes the same faces, with what they computed for this one.
        let again = faces.embedded(Some(&list), &assets, &|_, _, _| unreachable!("it is kept"));
        assert_eq!(again.parsed, 0);
        assert!(Arc::ptr_eq(&embedded.faces[2], &again.faces[2]));
    }

    /// Each part states more than a third of what the parts may be together: the third does
    /// not fit, and no part after it is unwrapped, now or in the next build.
    #[test]
    fn parts_past_what_a_document_may_embed_are_not_read() {
        let assets = assets(&[
            ("a", b"a"),
            ("b", b"b"),
            ("c", b"c"),
            ("d", b"d"),
            ("e", FONT),
        ]);
        let list = list(&[("Large", &["a", "b", "c", "d", "e", "c"])]);
        let unwrapped = RefCell::new(Vec::new());
        let unwrap = |bytes: &[u8], path: &str, _: &mut u64| {
            unwrapped.borrow_mut().push(path.to_owned());
            Ok(match bytes {
                FONT => FONT.to_vec(),
                _ => vec![0; EMBEDDED_BYTES / 3 + 1],
            })
        };
        let mut faces = DocumentFaces::default();
        let embedded = faces.embedded(Some(&list), &assets, &unwrap);
        assert_eq!(too_large(&embedded), ["c", "d", "e", "c"]);
        assert_eq!(*unwrapped.borrow(), ["a", "b", "c"]);
        let again = faces.embedded(Some(&list), &assets, &unwrap);
        assert_eq!(too_large(&again), too_large(&embedded));
        assert_eq!((again.parsed, unwrapped.borrow().len()), (0, 3));
        // With room for it again, a part that was let go is read as in a first build.
        let shorter = self::list(&[("Large", &["a", "c", "e"])]);
        let after = faces.embedded(Some(&shorter), &assets, &unwrap);
        assert!(too_large(&after).is_empty());
        assert_eq!(after.faces.len(), 1);
    }

    /// A thousand parts that take the work of a third of the room each and give nothing: the
    /// fourth is not unwrapped, now or in the next build, and each keeps its own reason.
    #[test]
    fn parts_that_give_no_font_take_the_room_their_work_is_worth() {
        let names: Vec<String> = (0..1000).map(|n| format!("part {n}")).collect();
        let parts: Vec<(&str, &[u8])> = names
            .iter()
            .map(|name| (name.as_str(), name.as_bytes()))
            .collect();
        let assets = assets(&parts);
        let paths: Vec<&str> = names.iter().map(String::as_str).collect();
        let list = list(&[("Broken", &paths)]);
        let unwrapped = Cell::new(0);
        let unwrap = |_: &[u8], _: &str, work: &mut u64| {
            unwrapped.set(unwrapped.get() + 1);
            *work += WORK_PER_BYTE * (EMBEDDED_BYTES as u64 / 3 + 1);
            Err(UnreadReason::Compressed)
        };
        let mut faces = DocumentFaces::default();
        for parsed in [3, 0] {
            let embedded = faces.embedded(Some(&list), &assets, &unwrap);
            assert_eq!((embedded.parsed, unwrapped.get()), (parsed, 3));
            let broken = |face: &&UnreadFace| face.reason == UnreadReason::Compressed;
            assert_eq!(embedded.unread.iter().filter(broken).count(), 3);
            assert_eq!(too_large(&embedded), &paths[3..]);
        }
    }

    /// A short font a part takes long to give costs what the work is worth.
    #[test]
    fn a_font_costs_no_less_than_the_work_of_unwrapping_it() {
        let assets = assets(&[("a", FONT), ("b", FONT), ("c", FONT)]);
        let list = list(&[("Slow", &["a", "b", "c"])]);
        let unwrap = |bytes: &[u8], _: &str, work: &mut u64| {
            *work += WORK_PER_BYTE * (EMBEDDED_BYTES as u64 / 2);
            Ok(bytes.to_vec())
        };
        let mut faces = DocumentFaces::default();
        for parsed in [2, 0] {
            let embedded = faces.embedded(Some(&list), &assets, &unwrap);
            assert_eq!((embedded.parsed, embedded.faces.len()), (parsed, 2));
            assert_eq!(too_large(&embedded), ["c"]);
        }
    }

    /// The part is kept by its content and its names stand beside it: each takes the one font read,
    /// and only the last is held.
    #[test]
    fn a_typeface_renamed_again_and_again_holds_its_last_name() {
        let assets = assets(&[("one", FONT)]);
        let mut faces = DocumentFaces::default();
        for n in 0..20 {
            let name = format!("Name {n}");
            let list = list(&[(&name, &["one"])]);
            let embedded = faces.embedded(Some(&list), &assets, &|bytes, _, _| Ok(bytes.to_vec()));
            assert_eq!(embedded.parsed, u64::from(n == 0));
            assert_eq!(embedded.faces.len(), 1);
            let held = faces.embedded.values().flat_map(|part| part.named.keys());
            assert_eq!(held.collect::<Vec<_>>(), [&name]);
        }
    }

    #[test]
    fn typefaces_past_the_faces_a_document_registers_are_left_out() {
        let assets = assets(&[("one", FONT)]);
        let names: Vec<String> = (0..=EMBEDDED_FACES).map(|n| format!("Face {n}")).collect();
        let entries: Vec<(&str, &[&str])> = names
            .iter()
            .map(|name| (name.as_str(), &["one"] as &[&str]))
            .collect();
        let mut faces = DocumentFaces::default();
        let list = list(&entries);
        let embedded = faces.embedded(Some(&list), &assets, &|bytes, _, _| Ok(bytes.to_vec()));
        assert_eq!(embedded.faces.len(), EMBEDDED_FACES);
        assert_eq!(too_large(&embedded), ["one"]);
        assert_eq!(embedded.parsed, 1);
    }
}
