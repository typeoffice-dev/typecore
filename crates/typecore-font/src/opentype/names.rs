//! Family names read from a face's name table.

use std::collections::HashSet;

use ttf_parser::name::Name;

use super::*;

/// The most records of the names asked for that are read of one face, and the longest of
/// them in bytes. The records share their text, so a table can hold 65,535 names of 64 KiB
/// in 1 MiB. Of 712 font files of a Mac with Office the most is 71 family names, the longest
/// 88 bytes.
const NAMES: usize = 256;
const NAME_BYTES: usize = 512;

/// The records of `face` whose id is one of `ids`, each with its text as it stands, in the
/// order of the table.
fn names_of<'a>(face: &Face<'a>, ids: &'static [u16]) -> impl Iterator<Item = (Name<'a>, String)> {
    face.names()
        .into_iter()
        .filter(|record| ids.contains(&record.name_id) && record.name.len() <= NAME_BYTES)
        .take(NAMES)
        .filter_map(|record| Some((record, name_record_text(&record)?)))
}

/// The texts of [`names_of`], trimmed, none of them empty.
pub(crate) fn texts_of(face: &Face<'_>, ids: &'static [u16]) -> impl Iterator<Item = String> {
    names_of(face, ids)
        .map(|(_, text)| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

/// `names`, each once, where it is first met.
fn each_once(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut met = HashSet::new();
    names
        .into_iter()
        .filter(|name| met.insert(name.clone()))
        .collect()
}

/// The family-bearing names `face` carries, as
/// [`FontFace::all_family_names`] answers them.
pub(super) fn family_names_of(face: &Face<'_>) -> Vec<String> {
    // Family-bearing IDs only - skip subfamily / version / etc.
    each_once(texts_of(face, &[1, 4, 6, 16, 21]))
}

/// Every name `face` is registered under, as
/// [`FontFace::registered_names`] answers them.
fn registered_names_of(face: &Face<'_>) -> Vec<String> {
    let mut names = family_names_of(face);
    if let Some(primary) = preferred_family_name(face)
        && !primary.is_empty()
        && !names.contains(&primary)
    {
        names.push(primary);
    }
    names
}

impl FontFace {
    /// Every name this face is registered under by a host that reads a
    /// font file: each family-bearing name it carries
    /// ([`Self::all_family_names`]), and its family ([`Self::family_name`])
    /// where that is not already one of them, each once, none empty.
    ///
    /// The one statement of that rule: a resolver registering a file, a
    /// font set keying its faces, and anything asking which families a
    /// file answers to ([`all_face_family_names`]) read it here, so a face
    /// one of them registers is a face the others find.
    #[must_use]
    pub fn registered_names(&self) -> Vec<String> {
        registered_names_of(&self.header_face())
    }

    /// Every spelling of the family this face shares with the other
    /// weights of its family, in every language the `name` table holds:
    /// the typographic family (`name` id 16) where the face has one,
    /// else the family (id 1).
    ///
    /// `malgunsl.ttf` names its typographic family `Malgun Gothic` in
    /// English and `맑은 고딕` in Korean, and a deck writes either. Both
    /// are the bare family, so neither may go to the Semilight face
    /// while the regular one is in the set.
    #[must_use]
    pub fn bare_family_names(&self) -> Vec<String> {
        let face = self.header_face();
        let collect = |ids| each_once(texts_of(&face, ids));
        let typographic = collect(&[16]);
        if typographic.is_empty() {
            collect(&[1])
        } else {
            typographic
        }
    }
}

/// The family a person picks each face of `data` by, each once, in the
/// file's order: the preferred family (`name` id 16) where the face has
/// one, else the family (id 1), in English where the table has it. A
/// collection answers for every face it holds. The bytes are borrowed,
/// never copied, so a collection of a hundred megabytes costs a parse of
/// its tables and nothing more; bytes that do not read answer nothing.
#[must_use]
pub fn display_family_names(data: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let face_count = ttf_parser::fonts_in_collection(data).unwrap_or(1);
    for index in 0..face_count {
        let Ok(face) = Face::parse(data, index) else {
            continue;
        };
        if let Some(name) = preferred_family_name(&face)
            && !out.contains(&name)
        {
            out.push(name);
        }
    }
    out
}

/// The `OS/2` `fsType` of every face of `data`, in the file's order, as
/// the table stores it; a face with no `OS/2` table answers `0`, which is
/// the installable licence the specification reads an absent table as.
/// What a value permits is the writer's to say; this only reads it. Bytes that do not read answer nothing.
#[must_use]
pub fn face_fs_types(data: &[u8]) -> Vec<u16> {
    let face_count = ttf_parser::fonts_in_collection(data).unwrap_or(1);
    (0..face_count)
        .filter_map(|index| Face::parse(data, index).ok())
        .map(|face| {
            face.raw_face()
                .table(Tag::from_bytes(b"OS/2"))
                .and_then(|os2| os2.get(8..10))
                .map_or(0, |bytes| u16::from_be_bytes([bytes[0], bytes[1]]))
        })
        .collect()
}

/// The preferred family of `face`: `name` id 16 over id 1, Windows
/// English over Mac English over any other record of the same id.
pub(crate) fn preferred_family_name(face: &Face<'_>) -> Option<String> {
    // Preferred family (id 16) wins when available; otherwise plain
    // family (id 1). Walk records in order, prefer Windows English
    // (platform 3, language 0x0409), fall back to Mac English
    // (platform 1, language 0).
    let mut best: Option<(u8, String)> = None;
    for (rec, text) in names_of(face, &[16, 1]) {
        // Score: prefer name_id 16 (preferred family) over 1; within the
        // same id, prefer Windows English (platform 3, language 0x0409)
        // over Mac English. Higher score wins.
        let score: u8 = match (rec.name_id, rec.platform_id, rec.language_id) {
            (16, ttf_parser::PlatformId::Windows, 0x0409) => 8,
            (16, ttf_parser::PlatformId::Macintosh, 0) => 7,
            (16, _, _) => 6,
            (1, ttf_parser::PlatformId::Windows, 0x0409) => 4,
            (1, ttf_parser::PlatformId::Macintosh, 0) => 3,
            (1, _, _) => 2,
            _ => 0,
        };
        match &best {
            Some((cur_score, _)) if *cur_score >= score => {}
            _ => best = Some((score, text)),
        }
    }
    best.map(|(_, name)| name)
}

/// Convenience: walk every TTC sub-face in `data` and return the
/// union of [`FontFace::registered_names`] across all faces. Handy for
/// system-font scanners that want a flat alias list per file. The bytes
/// are borrowed, never copied: a session reads the names of every face a
/// package carries when it opens, and a copy of each file per face read
/// was freed at once and left the process's footprint that much larger.
#[must_use]
pub fn all_face_family_names(data: &[u8]) -> Vec<String> {
    let face_count = ttf_parser::fonts_in_collection(data).unwrap_or(1);
    each_once(
        (0..face_count)
            .filter_map(|index| Face::parse(data, index).ok())
            .flat_map(|face| registered_names_of(&face)),
    )
}
