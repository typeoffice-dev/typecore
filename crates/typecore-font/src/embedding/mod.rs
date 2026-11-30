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

use ttf_parser::cmap::Format;
use ttf_parser::{Face, PlatformId};

use crate::sfnt::{self, Tag};
use crate::ttc;

pub use subset::{JAPANESE_CHARACTERS, KOREAN_CHARACTERS, REQUIRED_CHARACTERS};

const OS2: Tag = *b"OS/2";
const CFF: Tag = *b"CFF ";
const CFF2: Tag = *b"CFF2";
const GLYF: Tag = *b"glyf";
/// The digital signature, which no longer holds once the face is rewritten.
const DSIG: Tag = *b"DSIG";
const OS2_FS_TYPE: usize = 8;
const OS2_CODE_PAGE_RANGE_1: usize = 78;
/// `ulCodePageRange1` bits: JIS/Japan (932) and Korean Wansung (949), the character sets
/// PowerPoint adds characters to a subset for.
const CODE_PAGE_JAPANESE: u32 = 1 << 17;
const CODE_PAGE_SIMPLIFIED_CHINESE: u32 = 1 << 18;
const CODE_PAGE_KOREAN: u32 = 1 << 19;
const CODE_PAGE_TRADITIONAL_CHINESE: u32 = 1 << 20;
const OS2_PANOSE: usize = 32;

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
    /// The licence `fs_type` states, read as PowerPoint 16.114 reads it (measured on the
    /// `SG Embed` faces, `testing/powerpoint-probes/embedded-fonts`): installable where no bit
    /// of `0x00FE` is set (bit 0 and the
    /// subsetting and bitmap flags aside), else editable where `0x0008` is set, else preview and
    /// print where `0x0004` is set, else restricted. fsType 6 is therefore preview and print
    /// (measured in PowerPoint 16.114 on Carlito under each of 0x0001 to 0x0200 alone and 6, 0xA
    /// and 0xC: only 2, 0x10, 0x20, 0x40 and 0x80 were refused, `embedded-fonts` `licence-*`).
    #[must_use]
    pub fn of(fs_type: u16) -> Self {
        let permission = if fs_type & 0x00FE == 0 {
            Permission::Installable
        } else if fs_type & FS_TYPE_EDITABLE != 0 {
            Permission::Editable
        } else if fs_type & FS_TYPE_PREVIEW_PRINT != 0 {
            Permission::PreviewPrint
        } else {
            Permission::Restricted
        };
        Licence {
            permission,
            no_subsetting: fs_type & FS_TYPE_NO_SUBSETTING != 0,
            bitmap_only: fs_type & FS_TYPE_BITMAP_ONLY != 0,
        }
    }

    /// Whether a face under this licence may be embedded. PowerPoint masks the bitmap flag out
    /// and embeds the outlines of such a face, so only a restricted face is refused.
    #[must_use]
    pub fn allows_outlines(self) -> bool {
        self.permission != Permission::Restricted
    }
}

/// Why a face was not embedded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmbedRefusal {
    /// The face's licence allows no embedding of its outlines.
    Licence(Licence),
    /// The face carries Apple Advanced Typography layout (`morx` or `mort`), which PowerPoint
    /// does not embed.
    AppleLayout,
    /// The face's character map has no Windows record and no Macintosh format 0 one.
    NoWindowsMap,
    /// The face has no OS/2 table, or one of no known version's length.
    NoOs2,
    /// The bytes hold no face at that index, or its tables do not read.
    Malformed,
}

impl fmt::Display for EmbedRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Licence(_) => {
                f.write_str("its licence (OS/2 fsType) is restricted: it may not be embedded")
            }
            Self::AppleLayout => f.write_str(
                "it lays out with Apple Advanced Typography (morx), which PowerPoint does not embed",
            ),
            Self::NoWindowsMap => f.write_str("its character map has no Windows encoding"),
            Self::NoOs2 => f.write_str("it has no valid OS/2 table"),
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
/// `characters` (with [`REQUIRED_CHARACTERS`], the characters of the face's family name and,
/// for a face covering the Korean or the Japanese code page, [`KOREAN_CHARACTERS`] or
/// [`JAPANESE_CHARACTERS`])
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
    eligible(&face, &tables)?;
    if !licence.allows_outlines() {
        return Err(EmbedRefusal::Licence(licence));
    }
    let names = eot::Names::of(&face).ok_or(EmbedRefusal::Malformed)?;
    let cff = tables.contains_key(&CFF) || tables.contains_key(&CFF2);
    let (sfnt_bytes, subset, whole_because) = match characters {
        None => (rewritten(version, &tables, None)?, false, None),
        Some(_) if licence.no_subsetting => (
            rewritten(version, &tables, None)?,
            false,
            Some(WholeReason::NoSubsetting),
        ),
        Some(_) if cff || !tables.contains_key(&GLYF) => (
            rewritten(version, &tables, None)?,
            false,
            Some(WholeReason::Cff),
        ),
        Some(chars) => {
            let wanted = wanted_characters(chars, &names.family, tables.get(&OS2).copied());
            let subset_tables =
                subset::subset(&face, &tables, &wanted).ok_or(EmbedRefusal::Malformed)?;
            (
                rewritten(version, &tables, Some(subset_tables))?,
                true,
                None,
            )
        }
    };
    Ok(EmbeddedPart {
        bytes: eot::container(&sfnt_bytes, &names, subset).ok_or(EmbedRefusal::Malformed)?,
        subset,
        whole_because,
    })
}

/// The characters a subset keeps: `characters`, [`REQUIRED_CHARACTERS`], the characters of
/// `family` and, for a face whose `os2` table covers the Korean or the Japanese code page,
/// [`KOREAN_CHARACTERS`] or [`JAPANESE_CHARACTERS`].
fn wanted_characters(
    characters: &BTreeSet<char>,
    family: &str,
    os2: Option<&[u8]>,
) -> BTreeSet<char> {
    let mut wanted = characters.clone();
    wanted.extend(REQUIRED_CHARACTERS.chars());
    wanted.extend(family.chars());
    let code_pages = code_pages(os2);
    if code_pages & CODE_PAGE_KOREAN != 0 {
        wanted.extend(KOREAN_CHARACTERS.chars());
    }
    if code_pages & CODE_PAGE_JAPANESE != 0 {
        wanted.extend(JAPANESE_CHARACTERS.chars());
    }
    wanted
}

/// Refuses a face PowerPoint 16.114 does not embed whatever its licence (measured on Futura,
/// Apple Chancery and PT Sans, `testing/powerpoint-probes/embedded-fonts`): one with a
/// non-empty `morx` or `mort`
/// table, one whose character map has neither a Windows (platform 3) record nor a Macintosh
/// record of format 0, and one with no OS/2 table of a known version's length.
fn eligible(face: &[u8], tables: &BTreeMap<Tag, &[u8]>) -> Result<(), EmbedRefusal> {
    if [*b"morx", *b"mort"]
        .iter()
        .any(|tag| tables.get(tag).is_some_and(|t| !t.is_empty()))
    {
        return Err(EmbedRefusal::AppleLayout);
    }
    let parsed = Face::parse(face, 0).map_err(|_| EmbedRefusal::Malformed)?;
    let windows_map = parsed.tables().cmap.is_some_and(|cmap| {
        cmap.subtables.into_iter().any(|t| {
            t.platform_id == PlatformId::Windows
                || (t.platform_id == PlatformId::Macintosh
                    && matches!(t.format, Format::ByteEncodingTable(_)))
        })
    });
    if !windows_map {
        return Err(EmbedRefusal::NoWindowsMap);
    }
    let os2_len = tables.get(&OS2).map_or(0, |t| t.len());
    // OS/2 versions 0 to 5 are 78, 86, 96, 96, 96 and 100 bytes long.
    if os2_len < 78 {
        return Err(EmbedRefusal::NoOs2);
    }
    Ok(())
}

/// The face's tables written again without the signature, with `replaced` in place of the
/// tables it names; [`EmbedRefusal::Malformed`] past the tables an sfnt directory holds.
fn rewritten(
    version: u32,
    tables: &BTreeMap<Tag, &[u8]>,
    replaced: Option<BTreeMap<Tag, Vec<u8>>>,
) -> Result<Vec<u8>, EmbedRefusal> {
    let mut out: BTreeMap<Tag, Vec<u8>> = tables
        .iter()
        .filter(|(tag, _)| **tag != DSIG)
        .map(|(tag, data)| (*tag, data.to_vec()))
        .collect();
    out.extend(replaced.unwrap_or_default());
    sfnt::write(version, &out).ok_or(EmbedRefusal::Malformed)
}

/// What `p:embeddedFont`'s `p:font` states of a face beside its typeface, as PowerPoint
/// writes it (`testing/powerpoint-probes/embedded-fonts`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontAttributes {
    /// The OS/2 PANOSE classification, twenty uppercase hex digits.
    pub panose: String,
    /// The pitch (1 fixed, 2 variable) and the family class (`FF_ROMAN` 0x10, `FF_SWISS`
    /// 0x20, `FF_MODERN` 0x30, `FF_SCRIPT` 0x40, `FF_DECORATIVE` 0x50) the PANOSE gives, as
    /// Windows derives a `LOGFONT`'s.
    pub pitch_family: u8,
    /// The Windows character set: 2 for a symbol face, 129 (Hangul), 128 (Shift JIS),
    /// 134 (GB2312) or 136 (Big5) for the first East Asian code page the face covers, else 0.
    pub charset: u8,
}

/// The [`FontAttributes`] of face `index` of the font file `data`; `None` where it does not
/// parse.
#[must_use]
pub fn font_attributes(data: &[u8], index: u32) -> Option<FontAttributes> {
    let face = face_sfnt(data, index)?;
    let (_, tables) = sfnt::tables(&face)?;
    let os2 = tables.get(&OS2).copied();
    let panose: [u8; 10] = os2
        .and_then(|os2| os2.get(OS2_PANOSE..OS2_PANOSE + 10))
        .and_then(|p| p.try_into().ok())
        .unwrap_or([0; 10]);
    let parsed = Face::parse(&face, 0).ok()?;
    let pitch = if parsed.is_monospaced() { 1 } else { 2 };
    let family = match (panose[0], panose[1]) {
        (3, _) => 0x40,
        (4, _) => 0x50,
        (2, _) if panose[3] == 9 => 0x30,
        (2, 11..=15) => 0x20,
        (2, 2..=10) => 0x10,
        _ => 0,
    };
    let symbol = parsed.tables().cmap.is_some_and(|cmap| {
        cmap.subtables
            .into_iter()
            .any(|t| t.platform_id == PlatformId::Windows && t.encoding_id == 0)
    });
    let code_pages = code_pages(os2);
    let charset = if symbol {
        2
    } else if code_pages & CODE_PAGE_KOREAN != 0 {
        129
    } else if code_pages & CODE_PAGE_JAPANESE != 0 {
        128
    } else if code_pages & CODE_PAGE_SIMPLIFIED_CHINESE != 0 {
        134
    } else if code_pages & CODE_PAGE_TRADITIONAL_CHINESE != 0 {
        136
    } else {
        0
    };
    Some(FontAttributes {
        panose: panose.iter().map(|b| format!("{b:02X}")).collect(),
        pitch_family: pitch | family,
        charset,
    })
}

/// `ulCodePageRange1` of an OS/2 table of version 1 or later; 0 for an earlier one or none.
fn code_pages(os2: Option<&[u8]>) -> u32 {
    os2.filter(|os2| {
        os2.get(..2)
            .is_some_and(|v| u16::from_be_bytes([v[0], v[1]]) >= 1)
    })
    .and_then(|os2| os2.get(OS2_CODE_PAGE_RANGE_1..OS2_CODE_PAGE_RANGE_1 + 4))
    .map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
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

    /// An OS/2 table of version 1 whose first code page range is `range`.
    fn os2(range: u32) -> Vec<u8> {
        let mut table = vec![0; 86];
        table[1] = 1;
        table[OS2_CODE_PAGE_RANGE_1..OS2_CODE_PAGE_RANGE_1 + 4]
            .copy_from_slice(&range.to_be_bytes());
        table
    }

    #[test]
    fn a_korean_or_japanese_face_keeps_powerpoints_date_characters() {
        let used = BTreeSet::from(['가']);
        let plain = wanted_characters(&used, "Face", Some(&os2(1)));
        let korean = wanted_characters(&used, "Face", Some(&os2(CODE_PAGE_KOREAN)));
        let japanese = wanted_characters(&used, "Face", Some(&os2(CODE_PAGE_JAPANESE)));
        assert!(plain.contains(&'가') && plain.contains(&'F') && plain.contains(&'~'));
        assert!(!plain.contains(&'년') && !plain.contains(&'昭'));
        assert!(KOREAN_CHARACTERS.chars().all(|c| korean.contains(&c)));
        assert!(!korean.contains(&'昭'));
        assert!(JAPANESE_CHARACTERS.chars().all(|c| japanese.contains(&c)));
        // A version 0 table states no code page range.
        let mut old = os2(CODE_PAGE_KOREAN);
        old[1] = 0;
        assert!(!wanted_characters(&used, "Face", Some(&old)).contains(&'년'));
    }

    #[test]
    fn the_least_restrictive_usage_bit_applies() {
        assert_eq!(Licence::of(0).permission, Permission::Installable);
        assert_eq!(Licence::of(0x0002).permission, Permission::Restricted);
        assert_eq!(Licence::of(0x0004).permission, Permission::PreviewPrint);
        assert_eq!(Licence::of(0x0008).permission, Permission::Editable);
        assert_eq!(Licence::of(0x000A).permission, Permission::Editable);
        assert_eq!(Licence::of(0x0006).permission, Permission::PreviewPrint);
        assert!(!Licence::of(0x0002).allows_outlines());
        assert!(Licence::of(0x0208).allows_outlines());
        assert_eq!(Licence::of(0x0006).permission, Permission::PreviewPrint);
        assert_eq!(Licence::of(0x0010).permission, Permission::Restricted);
        assert_eq!(Licence::of(0x0301).permission, Permission::Installable);
        assert!(Licence::of(0x0108).allows_outlines());
        assert!(Licence::of(0x0108).no_subsetting);
    }
}
