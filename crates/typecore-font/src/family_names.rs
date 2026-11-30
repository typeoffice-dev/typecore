//! Every name a family answers to, and whether it is a symbol font.
//!
//! A deck names a family the way the authoring app showed it, which may
//! be the family's English name, its name in the reader's language
//! (Korean, Japanese, Simplified or Traditional Chinese alike), or a
//! legacy name that carries a weight. A picker that knows only one name
//! per family calls a family missing that the machine has under another,
//! so a family is described here by all of them.
//!
//! Whether a face is a symbol font is read from the face itself, never
//! from its name: the `OS/2` code page range and the `cmap` say so.

use ttf_parser::{Face, PlatformId, Tag};

use crate::name_table::name_record_text;
use crate::opentype::preferred_family_name;

/// One family as a picker lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FamilyNames {
    /// The name a person picks it by: the preferred family (`name` id 16)
    /// over the family (id 1), in English where the table has it.
    pub name: String,
    /// Every other family name it carries (ids 1 and 16 in every
    /// language and on every platform): its names in other languages and
    /// its legacy names, each once, in the order met, never `name`.
    pub aliases: Vec<String>,
    /// Whether every face of it is a symbol font ([`face_is_symbol`]).
    pub symbol: bool,
}

impl FamilyNames {
    /// Every name of the family, `name` first.
    pub fn all_names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.name.as_str()).chain(self.aliases.iter().map(String::as_str))
    }

    /// Whether `name` is one of the family's names, compared without
    /// regard to case.
    #[must_use]
    pub fn answers_to(&self, name: &str) -> bool {
        let wanted = name.to_lowercase();
        self.all_names().any(|own| own.to_lowercase() == wanted)
    }

    /// Takes in another face of the same family: its names join the
    /// aliases, and the family stays a symbol family only when the new
    /// face is one too, so one ornament face does not make a text
    /// family (Hoefler Text) a symbol family.
    pub fn absorb(&mut self, other: FamilyNames) {
        for name in std::iter::once(other.name).chain(other.aliases) {
            self.push_alias(name);
        }
        self.symbol = self.symbol && other.symbol;
    }

    fn push_alias(&mut self, name: String) {
        if name != self.name && !self.aliases.contains(&name) {
            self.aliases.push(name);
        }
    }
}

/// The family of face `index` of `data` with every name it carries;
/// `None` where the face does not read or names no family.
#[must_use]
pub fn face_family_names(data: &[u8], index: u32) -> Option<FamilyNames> {
    let face = Face::parse(data, index).ok()?;
    let name = preferred_family_name(&face)?;
    let mut family = FamilyNames {
        name,
        aliases: Vec::new(),
        symbol: is_symbol(&face),
    };
    let names = face.names();
    for i in 0..names.len() {
        let Some(record) = names.get(i) else { continue };
        if record.name_id != 1 && record.name_id != 16 {
            continue;
        }
        let Some(text) = name_record_text(&record) else {
            continue;
        };
        let text = text.trim();
        if !text.is_empty() {
            family.push_alias(text.to_owned());
        }
    }
    Some(family)
}

/// The families of every face of `data` (a single face or a
/// collection), grouped ([`picked_families`]); bytes that do not read
/// answer nothing.
#[must_use]
pub fn file_family_names(data: &[u8]) -> Vec<FamilyNames> {
    let face_count = ttf_parser::fonts_in_collection(data).unwrap_or(1);
    picked_families((0..face_count).filter_map(|index| face_family_names(data, index)))
}

/// Groups one entry per face into one entry per family, keyed on the
/// display name without regard to case, in the order first met; an
/// entry whose name starts with a dot is a platform's private face
/// (`.SF NS` on macOS), which no document can name, and is left out.
#[must_use]
pub fn picked_families(faces: impl IntoIterator<Item = FamilyNames>) -> Vec<FamilyNames> {
    let mut out: Vec<FamilyNames> = Vec::new();
    for face in faces {
        if face.name.is_empty() || face.name.starts_with('.') {
            continue;
        }
        let key = face.name.to_lowercase();
        match out
            .iter_mut()
            .find(|known| known.name.to_lowercase() == key)
        {
            Some(known) => known.absorb(face),
            None => out.push(face),
        }
    }
    out
}

/// Whether the first face of `data` is a symbol font: its `OS/2`
/// `ulCodePageRange1` sets bit 31 (the symbol character set), or its
/// `cmap` has a Microsoft Symbol (platform 3, encoding 0) subtable.
/// Bytes that do not read answer `false`.
#[must_use]
pub fn face_is_symbol(data: &[u8]) -> bool {
    Face::parse(data, 0).is_ok_and(|face| is_symbol(&face))
}

/// The `OS/2` offset of `ulCodePageRange1`, present from version 1.
const CODE_PAGE_RANGE_1: usize = 78;
/// The symbol character set bit of `ulCodePageRange1`.
const SYMBOL_CODE_PAGE: u32 = 1 << 31;

fn is_symbol(face: &Face<'_>) -> bool {
    let code_page = face
        .raw_face()
        .table(Tag::from_bytes(b"OS/2"))
        .and_then(|os2| os2.get(CODE_PAGE_RANGE_1..CODE_PAGE_RANGE_1 + 4))
        .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
        .map_or(0, u32::from_be_bytes);
    if code_page & SYMBOL_CODE_PAGE != 0 {
        return true;
    }
    face.tables().cmap.is_some_and(|cmap| {
        cmap.subtables
            .into_iter()
            .any(|sub| sub.platform_id == PlatformId::Windows && sub.encoding_id == 0)
    })
}

#[cfg(test)]
mod tests {
    use super::{FamilyNames, picked_families};

    fn face(name: &str, alias: &str, symbol: bool) -> FamilyNames {
        FamilyNames {
            name: name.to_owned(),
            aliases: vec![alias.to_owned()],
            symbol,
        }
    }

    #[test]
    fn a_family_is_symbol_only_when_every_face_is() {
        let text = picked_families([
            face("Hoefler Text", "Hoefler Text Ornaments", true),
            face("Hoefler Text", "Hoefler Text Black", false),
        ]);
        assert_eq!(text.len(), 1);
        assert!(!text[0].symbol);
        assert_eq!(
            text[0].aliases,
            vec![
                "Hoefler Text Ornaments".to_owned(),
                "Hoefler Text Black".to_owned()
            ]
        );
        let ornaments = picked_families([face("Sym", "Sym A", true), face("sym", "Sym B", true)]);
        assert_eq!(ornaments.len(), 1);
        assert!(ornaments[0].symbol);
    }

    #[test]
    fn a_private_face_is_left_out() {
        assert!(picked_families([face(".SF NS", "x", false)]).is_empty());
    }
}
