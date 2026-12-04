//! The symbol faces Office ships (Wingdings, Wingdings 2, Wingdings 3, Webdings and Symbol), whose
//! characters stand at Latin codes (0x20 to 0xFF, or 0xF020 to 0xF0FF in the private use range a
//! file may write them at) and draw pictures that have nothing to do with the letters there: a
//! Wingdings `u` is a diamond. A deck names these faces for bullets and for runs of symbols, and
//! where no face answers for one the letters must not be drawn. [`symbol_equivalents`] gives the
//! Unicode characters such a character stands for, so a caller draws one of them in the faces it
//! has instead.

mod tables;

/// The characters a character `c` of the symbol face `family` stands for, the nearest first;
/// `None` when `family` is no symbol face or `c` stands at no code of one. An empty list means the
/// face draws nothing Unicode encodes at that code.
#[must_use]
pub fn symbol_equivalents(family: &str, c: char) -> Option<&'static [char]> {
    let table = symbol_table(family)?;
    let code = symbol_code(c)?;
    table.get(usize::from(code - 0x20)).copied()
}

/// Whether `family` is a symbol face whose characters [`symbol_equivalents`] maps.
#[must_use]
pub fn is_symbol_face(family: &str) -> bool {
    symbol_table(family).is_some()
}

/// The table of the symbol face `family`, its name compared without case.
fn symbol_table(family: &str) -> Option<&'static [&'static [char]; 224]> {
    let family = family.trim();
    [
        ("Wingdings", &tables::WINGDINGS),
        ("Wingdings 2", &tables::WINGDINGS_2),
        ("Wingdings 3", &tables::WINGDINGS_3),
        ("Webdings", &tables::WEBDINGS),
        ("Symbol", &tables::SYMBOL),
    ]
    .into_iter()
    .find(|(name, _)| name.eq_ignore_ascii_case(family))
    .map(|(_, table)| table)
}

/// The code a symbol face's character stands at: its own code from 0x20 to 0xFF, or the code
/// under 0xF000 of a character written in the private use range.
fn symbol_code(c: char) -> Option<u8> {
    let code = u32::from(c);
    let code = if (0xF020..=0xF0FF).contains(&code) {
        code - 0xF000
    } else {
        code
    };
    u8::try_from(code).ok().filter(|code| *code >= 0x20)
}

#[cfg(test)]
mod tests {
    use super::{is_symbol_face, symbol_equivalents};

    /// The bullets PowerPoint's galleries write stand for the shapes they draw, in the letter
    /// and in the private use form alike.
    #[test]
    fn the_gallery_bullets_stand_for_their_shapes() {
        let first =
            |family: &str, c: char| symbol_equivalents(family, c).and_then(|e| e.first().copied());
        assert_eq!(first("Wingdings", 'u'), Some('\u{25C6}'));
        assert_eq!(first("Wingdings", '\u{F075}'), Some('\u{25C6}'));
        assert_eq!(first("wingdings", 'v'), Some('\u{2756}'));
        assert_eq!(first("Wingdings", '\u{A7}'), Some('\u{25AA}'));
        assert_eq!(first("Wingdings", 'l'), Some('\u{26AB}'));
        assert_eq!(first("Wingdings", '\u{FC}'), Some('\u{2713}'));
        assert_eq!(first("Symbol", '\u{B7}'), Some('\u{2022}'));
        // The arrow has an equivalent a common face is likelier to hold after its own.
        assert_eq!(
            symbol_equivalents("Wingdings", '\u{D8}'),
            Some(&['\u{2B9A}', '\u{27A2}'][..])
        );
    }

    /// A face that is no symbol face, and a character above the symbol codes, map nothing.
    #[test]
    fn other_faces_and_characters_map_nothing() {
        assert_eq!(symbol_equivalents("Arial", 'u'), None);
        assert_eq!(symbol_equivalents("Wingdings", '\u{25C6}'), None);
        assert_eq!(symbol_equivalents("Wingdings", '\u{1F}'), None);
        assert_eq!(symbol_equivalents("Wingdings", ' '), Some(&[' '][..]));
        assert!(is_symbol_face(" Webdings "));
        assert!(!is_symbol_face("Wingdings 4"));
    }
}
