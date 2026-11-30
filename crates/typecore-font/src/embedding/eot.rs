//! The Embedded OpenType container of version 0x00020002 (W3C member submission "Embedded
//! OpenType (EOT) File Format", 2008), as PowerPoint writes it around an embedded face: the
//! header copies the face's OS/2 and `head` fields and its names, and states no root string,
//! no signature and no EUDC font.

use ttf_parser::{Face, PlatformId, name_id};

use crate::sfnt::{self, Tag};

const VERSION: u32 = 0x0002_0002;
const MAGIC: u16 = 0x504C;
/// `TTEMBED_SUBSET`: the font data is a subset.
const FLAG_SUBSET: u32 = 0x0000_0001;
/// The header's character set: PowerPoint writes `ANSI_CHARSET` whatever the face.
const CHARSET: u8 = 0;
/// The header's italic flag as PowerPoint writes it for an italic face.
const ITALIC: u8 = 0xFF;

const OS2: Tag = *b"OS/2";
const HEAD: Tag = *b"head";

/// The names the header carries.
pub(super) struct Names {
    pub family: String,
    pub style: String,
    pub version: String,
    pub full: String,
}

impl Names {
    /// The face's names from its name table, the Windows English record first.
    pub(super) fn of(face: &[u8]) -> Option<Self> {
        let parsed = Face::parse(face, 0).ok()?;
        let name = |id: u16| -> String {
            let mut found: Option<String> = None;
            for record in parsed.names() {
                if record.name_id != id {
                    continue;
                }
                let Some(text) = record.to_string() else {
                    continue;
                };
                // The Windows US English record is the one Windows reads.
                if record.platform_id == PlatformId::Windows && record.language_id == 0x0409 {
                    return text;
                }
                found.get_or_insert(text);
            }
            found.unwrap_or_default()
        };
        Some(Names {
            family: name(name_id::FAMILY),
            style: name(name_id::SUBFAMILY),
            version: name(name_id::VERSION),
            full: name(name_id::FULL_NAME),
        })
    }
}

/// `face` (an sfnt) in an Embedded OpenType container, flagged as a subset where `subset`.
pub(super) fn container(face: &[u8], names: &Names, subset: bool) -> Option<Vec<u8>> {
    let (_, tables) = sfnt::tables(face)?;
    let os2 = tables.get(&OS2).copied().unwrap_or(&[]);
    let head = tables.get(&HEAD)?;
    let field = |data: &[u8], at: usize, len: usize| -> Vec<u8> {
        data.get(at..at + len)
            .map_or_else(|| vec![0; len], <[u8]>::to_vec)
    };
    let be16 = |data: &[u8], at: usize| -> u16 {
        data.get(at..at + 2)
            .map_or(0, |b| u16::from_be_bytes([b[0], b[1]]))
    };
    let be32 = |data: &[u8], at: usize| -> u32 {
        data.get(at..at + 4)
            .map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    };

    let mut out = Vec::with_capacity(face.len() + 256);
    out.extend_from_slice(&[0; 4]); // EOTSize, filled at the end
    out.extend_from_slice(&(face.len() as u32).to_le_bytes());
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(if subset { FLAG_SUBSET } else { 0 }).to_le_bytes());
    out.extend_from_slice(&field(os2, 32, 10)); // PANOSE
    out.push(CHARSET);
    let italic = be16(os2, 62) & 0x0001 != 0;
    out.push(if italic { ITALIC } else { 0 });
    out.extend_from_slice(&u32::from(be16(os2, 4)).to_le_bytes()); // usWeightClass
    out.extend_from_slice(&be16(os2, 8).to_le_bytes()); // fsType
    out.extend_from_slice(&MAGIC.to_le_bytes());
    for at in [42, 46, 50, 54] {
        out.extend_from_slice(&be32(os2, at).to_le_bytes()); // ulUnicodeRange1-4
    }
    // ulCodePageRange1-2, present from OS/2 version 1.
    let code_pages = if be16(os2, 0) >= 1 {
        [be32(os2, 78), be32(os2, 82)]
    } else {
        [0, 0]
    };
    for v in code_pages {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&be32(head, sfnt::HEAD_CHECKSUM_ADJUSTMENT).to_le_bytes());
    out.extend_from_slice(&[0; 16]); // Reserved1-4
    out.extend_from_slice(&[0; 2]); // Padding1
    for (i, name) in [&names.family, &names.style, &names.version, &names.full]
        .into_iter()
        .enumerate()
    {
        if i > 0 {
            out.extend_from_slice(&[0; 2]); // Padding2-4
        }
        let utf16: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        out.extend_from_slice(&(utf16.len() as u16).to_le_bytes());
        out.extend_from_slice(&utf16);
    }
    out.extend_from_slice(&[0; 2]); // Padding5
    out.extend_from_slice(&0u16.to_le_bytes()); // RootStringSize
    out.extend_from_slice(&0u32.to_le_bytes()); // RootStringCheckSum
    out.extend_from_slice(&0u32.to_le_bytes()); // EUDCCodePage
    out.extend_from_slice(&[0; 2]); // Padding6
    out.extend_from_slice(&0u16.to_le_bytes()); // SignatureSize
    out.extend_from_slice(&0u32.to_le_bytes()); // EUDCFlags
    out.extend_from_slice(&0u32.to_le_bytes()); // EUDCFontSize
    out.extend_from_slice(face);
    let size = out.len() as u32;
    out[..4].copy_from_slice(&size.to_le_bytes());
    Some(out)
}
