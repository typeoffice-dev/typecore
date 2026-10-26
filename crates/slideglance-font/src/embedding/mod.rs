//! A face made into the embedded font part a deck saves (`ppt/fonts/fontN.fntdata`), as
//! PowerPoint 16.114 for Mac saves one with 「파일에 글꼴 포함」 on.
//!
//! The part is an Embedded OpenType container ([`eot`]) of version 0x00020002 holding the
//! face's sfnt with neither MicroType Express compression nor the XOR flag: PowerPoint
//! writes its parts compressed, and reads an uncompressed container alike
//! (`testing/powerpoint-probes/undrawn-parts`, `font-eot2`; `embedded-fonts`).
//!
//! The face's OS/2 `fsType` decides whether it may be embedded ([`Permission`]): a face
//! licensed for restricted embedding or for bitmaps only is refused, and one that forbids
//! subsetting is embedded whole. With characters given, a TrueType face is subset to them
//! ([`subset`]): every glyph keeps its ID, the glyphs nothing reaches lose their outlines,
//! and the character map keeps only the characters. A face of a collection is taken out of
//! it first. A face with CFF outlines is embedded whole.

mod eot;
mod subset;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use ttf_parser::Face;

use crate::sfnt::{self, Tag};
use crate::ttc;

pub use subset::REQUIRED_CHARACTERS;

const OS2: Tag = *b"OS/2";
const CFF: Tag = *b"CFF ";
const CFF2: Tag = *b"CFF2";
const GLYF: Tag = *b"glyf";
/// The digital signature, which no longer holds once the face is rewritten.
const DSIG: Tag = *b"DSIG";
const OS2_FS_TYPE: usize = 8;

const FS_TYPE_RESTRICTED: u16 = 0x0002;
const FS_TYPE_PREVIEW_PRINT: u16 = 0x0004;
const FS_TYPE_EDITABLE: u16 = 0x0008;
const FS_TYPE_NO_SUBSETTING: u16 = 0x0100;
const FS_TYPE_BITMAP_ONLY: u16 = 0x0200;

/// What a face's OS/2 `fsType` allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    /// Installable embedding (no usage bit set).
    Installable,
    /// Editable embedding.
    Editable,
    /// Preview and print embedding.
    PreviewPrint,
    /// Restricted license embedding: the face may not be embedded.
    Restricted,
}

/// A face's embedding licence: its usage permission and the two flags beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Licence {
    /// The usage permission.
    pub permission: Permission,
    /// The face may be embedded only whole.
    pub no_subsetting: bool,
    /// Only the face's bitmaps may be embedded.
    pub bitmap_only: bool,
}

impl Licence {
    /// The licence `fs_type` states. Where several usage bits are set the least restrictive
    /// applies, as the OpenType specification says.
    #[must_use]
    pub fn of(fs_type: u16) -> Self {
        let permission = if fs_type & 0x000F == 0 {
            Permission::Installable
        } else if fs_type & FS_TYPE_EDITABLE != 0 {
            Permission::Editable
        } else if fs_type & FS_TYPE_PREVIEW_PRINT != 0 {
            Permission::PreviewPrint
        } else if fs_type & FS_TYPE_RESTRICTED != 0 {
            Permission::Restricted
        } else {
            // Bit 0 alone is reserved; it grants nothing past installable embedding.
            Permission::Installable
        };
        Licence {
            permission,
            no_subsetting: fs_type & FS_TYPE_NO_SUBSETTING != 0,
            bitmap_only: fs_type & FS_TYPE_BITMAP_ONLY != 0,
        }
    }

    /// Whether the outlines of a face under this licence may be embedded.
    #[must_use]
    pub fn allows_outlines(self) -> bool {
        self.permission != Permission::Restricted && !self.bitmap_only
    }
}

/// Why a face was not embedded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmbedRefusal {
    /// The face's licence allows no embedding of its outlines.
    Licence(Licence),
    /// The bytes hold no face at that index, or its tables do not read.
    Malformed,
}

impl fmt::Display for EmbedRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Licence(l) if l.bitmap_only => {
                f.write_str("its licence (OS/2 fsType) allows embedding its bitmaps only")
            }
            Self::Licence(_) => {
                f.write_str("its licence (OS/2 fsType) is restricted: it may not be embedded")
            }
            Self::Malformed => f.write_str("the font file does not read"),
        }
    }
}

impl std::error::Error for EmbedRefusal {}

/// An embedded font part made from a face.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedPart {
    /// The part's bytes: the Embedded OpenType container.
    pub bytes: Vec<u8>,
    /// Whether the face was subset.
    pub subset: bool,
    /// Why a face asked to be subset was embedded whole: `None` when it was subset or was
    /// asked to be embedded whole.
    pub whole_because: Option<WholeReason>,
}

/// Why a face asked to be subset was embedded whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WholeReason {
    /// Its licence forbids subsetting.
    NoSubsetting,
    /// Its outlines are CFF, which the subsetter does not rewrite.
    Cff,
}

/// The licence of face `index` of the font file `data`, or `None` where it states no OS/2
/// table (a face with none is installable, as Apple's faces without one are).
#[must_use]
pub fn licence(data: &[u8], index: u32) -> Option<Licence> {
    let face = face_sfnt(data, index)?;
    let (_, tables) = sfnt::tables(&face)?;
    let os2 = tables.get(&OS2)?;
    let fs_type = u16::from_be_bytes(os2.get(OS2_FS_TYPE..OS2_FS_TYPE + 2)?.try_into().ok()?);
    Some(Licence::of(fs_type))
}

/// Face `index` of the font file `data` as the embedded part a deck saves: subset to
/// `characters` (with [`REQUIRED_CHARACTERS`] and the characters of the face's family name)
/// where they are given and the face allows it, whole where they are not.
///
/// # Errors
///
/// [`EmbedRefusal::Licence`] for a face whose licence allows no embedding of its outlines,
/// [`EmbedRefusal::Malformed`] for one that does not read.
pub fn embed_face(
    data: &[u8],
    index: u32,
    characters: Option<&BTreeSet<char>>,
) -> Result<EmbeddedPart, EmbedRefusal> {
    let face = face_sfnt(data, index).ok_or(EmbedRefusal::Malformed)?;
    let (version, tables) = sfnt::tables(&face).ok_or(EmbedRefusal::Malformed)?;
    let licence = licence(&face, 0).unwrap_or(Licence::of(0));
    if !licence.allows_outlines() {
        return Err(EmbedRefusal::Licence(licence));
    }
    let names = eot::Names::of(&face).ok_or(EmbedRefusal::Malformed)?;
    let cff = tables.contains_key(&CFF) || tables.contains_key(&CFF2);
    let (sfnt_bytes, subset, whole_because) = match characters {
        None => (rewritten(version, &tables, None), false, None),
        Some(_) if licence.no_subsetting => (
            rewritten(version, &tables, None),
            false,
            Some(WholeReason::NoSubsetting),
        ),
        Some(_) if cff || !tables.contains_key(&GLYF) => (
            rewritten(version, &tables, None),
            false,
            Some(WholeReason::Cff),
        ),
        Some(chars) => {
            let mut wanted: BTreeSet<char> = chars.clone();
            wanted.extend(REQUIRED_CHARACTERS.chars());
            wanted.extend(names.family.chars());
            let subset_tables =
                subset::subset(&face, &tables, &wanted).ok_or(EmbedRefusal::Malformed)?;
            (rewritten(version, &tables, Some(subset_tables)), true, None)
        }
    };
    Ok(EmbeddedPart {
        bytes: eot::container(&sfnt_bytes, &names, subset).ok_or(EmbedRefusal::Malformed)?,
        subset,
        whole_because,
    })
}

/// The face's tables written again without the signature, with `replaced` in place of the
/// tables it names.
fn rewritten(
    version: u32,
    tables: &BTreeMap<Tag, &[u8]>,
    replaced: Option<BTreeMap<Tag, Vec<u8>>>,
) -> Vec<u8> {
    let mut out: BTreeMap<Tag, Vec<u8>> = tables
        .iter()
        .filter(|(tag, _)| **tag != DSIG)
        .map(|(tag, data)| (*tag, data.to_vec()))
        .collect();
    out.extend(replaced.unwrap_or_default());
    sfnt::write(version, &out)
}

/// Whether face `index` of the font file `data` is italic (OS/2 `fsSelection`); `false` for
/// a face that does not parse.
#[must_use]
pub fn is_italic(data: &[u8], index: u32) -> bool {
    Face::parse(data, index).is_ok_and(|f| f.is_italic())
}

/// Face `index` of `data` as a standalone sfnt: the file itself when it is not a collection.
fn face_sfnt(data: &[u8], index: u32) -> Option<Vec<u8>> {
    if ttc::is_ttc(data) {
        ttc::extract_ttc_faces(data).into_iter().nth(index as usize)
    } else if index == 0 {
        Some(data.to_vec())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_least_restrictive_usage_bit_applies() {
        assert_eq!(Licence::of(0).permission, Permission::Installable);
        assert_eq!(Licence::of(0x0002).permission, Permission::Restricted);
        assert_eq!(Licence::of(0x0004).permission, Permission::PreviewPrint);
        assert_eq!(Licence::of(0x0008).permission, Permission::Editable);
        assert_eq!(Licence::of(0x000A).permission, Permission::Editable);
        assert_eq!(Licence::of(0x0006).permission, Permission::PreviewPrint);
        assert!(!Licence::of(0x0002).allows_outlines());
        assert!(!Licence::of(0x0208).allows_outlines());
        assert!(Licence::of(0x0108).allows_outlines());
        assert!(Licence::of(0x0108).no_subsetting);
    }
}
