//! Linked (user-installed) faces and the style a link resolves to.

use super::*;

/// The names of the platform's linked faces ([`FontResolver::linked_names`]) for the
/// scripts a text holds: one list for every East Asian script, since the
/// platform's East Asian list does not depend on which of the four a
/// character belongs to, and one per complex script. A name is looked up
/// ([`FontResolver::resolve_linked`]) when a walk gets to it, so the faces of a
/// list a character does not reach are not read.
#[derive(Clone, Default)]
pub struct LinkedFaces {
    east_asian: Vec<&'static str>,
    complex: Vec<(Script, Vec<&'static str>)>,
}

impl LinkedFaces {
    /// The names `resolver` lists for a run whose face is of `style`
    /// and whose `lang` is `lang`, for every script `text` holds, each
    /// character of the script the run's split gives it
    /// ([`crate::split_run_by_script`]): under an East Asian language the
    /// quotation marks are East Asian and ask the East Asian list.
    #[must_use]
    pub fn new(
        resolver: &dyn FontResolver,
        style: GlyphLinkStyle,
        text: &str,
        lang: Option<&str>,
    ) -> Self {
        let mut linked = Self::default();
        let mut east_asian_asked = false;
        let east_asian_language = is_east_asian_language(lang);
        for ch in text.chars() {
            let script = classify_script_in(ch as u32, east_asian_language);
            if script.is_ea() && script != Script::Pua {
                if !east_asian_asked {
                    east_asian_asked = true;
                    linked.east_asian = resolver.linked_names(style, Script::SharedCjk);
                }
            } else if script.is_complex() && !linked.complex.iter().any(|(held, _)| *held == script)
            {
                linked
                    .complex
                    .push((script, resolver.linked_names(style, script)));
            }
        }
        linked
    }

    /// The faces a cluster of `script` asks.
    pub(super) fn of(&self, script: Script) -> &[&'static str] {
        if script.is_ea() && script != Script::Pua {
            return &self.east_asian;
        }
        self.complex
            .iter()
            .find(|(held, _)| *held == script)
            .map_or(&[], |(_, faces)| faces.as_slice())
    }
}

/// The letterform of `face` as its `OS/2` PANOSE states it, which picks
/// the platform's list of linked faces: a Latin text face (family kind 2)
/// whose serif style is one of the serifed kinds (2 to 10) is
/// [`GlyphLinkStyle::Serif`], and every other face, including one with no
/// PANOSE and no face at all, [`GlyphLinkStyle::Sans`]. Times New Roman,
/// Batang and MS Mincho state 2, 3 and 2; Calibri, Arial and Malgun
/// Gothic 15, 11 and 11.
#[must_use]
pub fn link_style_of(face: Option<&FontFace>) -> GlyphLinkStyle {
    let serif = face.is_some_and(|face| {
        face.face()
            .raw_face()
            .table(ttf_parser::Tag::from_bytes(b"OS/2"))
            .and_then(|os2| os2.get(32..34))
            .is_some_and(|panose| panose[0] == 2 && (2..=10).contains(&panose[1]))
    });
    if serif {
        GlyphLinkStyle::Serif
    } else {
        GlyphLinkStyle::Sans
    }
}

/// `faces` with those of `style`'s weight and slant first, each group in
/// its own order: a bold run whose face lacks a character takes it from
/// the bold face of the family that carries it, not from its regular one.
pub(super) fn by_style(faces: Vec<Arc<FontFace>>, style: FontStyle) -> Vec<Arc<FontFace>> {
    let matches = |face: &Arc<FontFace>| {
        (face.weight() >= BOLD_WEIGHT) == style.bold && face.draws_italic() == style.italic
    };
    let (mut first, rest): (Vec<_>, Vec<_>) = faces.into_iter().partition(matches);
    first.extend(rest);
    first
}
