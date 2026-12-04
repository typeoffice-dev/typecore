// OpenType / font family names are mixed-case proper nouns rather than
// code identifiers, same rationale as `mapping.rs`.
#![allow(clippy::doc_markdown)]

//! The rule that picks which of the faces ending the resolution chain draws a run.
//!
//! Every earlier step of [`crate::font_resolver`]'s chain can answer `None`: the deck carries
//! no face of the family, the theme names nothing for the run's script, and the substitution
//! table has no entry. The chain then ends in the app set's last-resort faces
//! ([`crate::app_fonts::LAST_RESORT_FAMILIES`]), so a run draws in a real face rather than as
//! blank paper. Those faces are handed in by the host, never compiled in, so the same list
//! answers natively and in WASM.
//!
//! **`.notdef` is still the floor.** A codepoint none of the faces maps, nor any face the deck
//! brought, draws the chosen face's `.notdef` box. Ethiopic is such a script. A run nothing
//! covers still gets a face, and [`crate::FontReport`] names the family substituted, so the
//! loss is stated instead of silent.
//!
//! **This is not PowerPoint's choice of face.** PowerPoint substitutes from what its machine
//! has. What is matched here is the behaviour, readable text rather than nothing, and not the
//! face.

use std::sync::Arc;

use crate::opentype::FontFace;

/// The face of `faces` that draws `text`: the first one with a glyph
/// for every character of `text` that any face in `faces` has a glyph
/// for, or the first face of the list when none qualifies.
///
/// **This is the one rule.** A chain that picks a face for drawing and a
/// measurer that picks one for measuring have to land on the same face,
/// and two implementations configured alike are not the same rule: given
/// one set of files they drift, and the drift shows up as a line drawn
/// at one width and laid out at another. So both sides call this, and
/// neither has a walk of its own.
///
/// A Hangul segment gets the CJK face, a Latin one gets Liberation Sans, and a
/// segment carrying a script no face covers still gets a face, so
/// `.notdef` is drawn rather than nothing.
///
/// **Characters no face carries are ignored in the decision**, and this
/// is the part of the rule a later reader will try to simplify away.
/// Ask the coverage question about every character instead, and a line
/// reading `Latin ሀ` has no qualifying face at all, because no face of the
/// set carries Ethiopic: the line falls to the first entry, and if the line
/// had been Hangul it would be laid out and drawn in a face that has no
/// Hangul in it. One codepoint nobody covers must not drag the rest of
/// the line off the face that draws it. `ሀ` is the case the tests use.
///
/// `None` only when `faces` is empty.
#[must_use]
pub fn face_for_text<'a>(faces: &'a [Arc<FontFace>], text: &str) -> Option<&'a Arc<FontFace>> {
    faces
        .iter()
        .find(|face| {
            text.chars().all(|ch| {
                face.glyph_index(ch).is_some()
                    || faces.iter().all(|other| other.glyph_index(ch).is_none())
            })
        })
        .or_else(|| faces.first())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_fonts::{AppFonts, DirectorySource, LAST_RESORT_FAMILIES};

    fn faces() -> Vec<Arc<FontFace>> {
        let dir = crate::env::FONTS.get().map_or_else(
            || std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
            std::path::PathBuf::from,
        );
        let set = AppFonts::new(DirectorySource::new(dir)).expect("the lock reads");
        let faces = set.last_resort_faces();
        assert!(
            set.failures().is_empty(),
            "run scripts/fetch-fonts.py: {:?}",
            set.failures()
        );
        faces
    }

    fn pick(faces: &[Arc<FontFace>], text: &str) -> String {
        face_for_text(faces, text)
            .and_then(|face| face.family_name())
            .expect("the list is not empty")
    }

    #[test]
    fn every_last_resort_face_reads_and_names_itself() {
        let faces = faces();
        assert_eq!(faces.len(), LAST_RESORT_FAMILIES.len());
        for (face, family) in faces.iter().zip(LAST_RESORT_FAMILIES) {
            assert_eq!(face.family_name().as_deref(), Some(*family));
        }
    }

    /// Which face answers for which script, from each face's `cmap`. Every CJK script lands on
    /// the one CJK face of the list, so Jpan, Hang, Hans and Hant take the same rule.
    #[test]
    fn each_script_picks_the_face_that_carries_it() {
        let faces = faces();
        for (text, family) in [
            ("Latin alphabet", "Liberation Sans"),
            ("Ελληνικά", "Liberation Sans"),
            ("עברית", "Liberation Sans"),
            ("한글", "Noto Sans CJK KR"),
            ("かな", "Noto Sans CJK KR"),
            ("漢字", "Noto Sans CJK KR"),
            ("简体", "Noto Sans CJK KR"),
            ("繁體", "Noto Sans CJK KR"),
            ("عربي", "Noto Sans Arabic"),
            ("हिन्दी", "Noto Sans Devanagari"),
            ("ไทย", "Noto Sans Thai"),
            ("\u{1D465}", "STIX Two Math"),
            ("\u{1F5F9}", "Noto Sans Symbols 2"),
        ] {
            assert_eq!(pick(&faces, text), family, "{text}");
        }
    }

    /// A character no face carries must not move the run off the face that draws the rest of
    /// it, and a run made only of such characters still gets the first face, so it draws that
    /// face's `.notdef`.
    #[test]
    fn an_uncovered_character_neither_blanks_the_run_nor_moves_it() {
        let faces = faces();
        assert!(faces.iter().all(|face| face.glyph_index('ሀ').is_none()));
        assert_eq!(pick(&faces, "ሀ"), LAST_RESORT_FAMILIES[0]);
        assert_eq!(pick(&faces, "한글 ሀ"), "Noto Sans CJK KR");
        assert_eq!(
            pick(&faces, "Latin ไ"),
            "Noto Sans Thai",
            "the first face carrying every covered character answers, Latin included"
        );
    }

    #[test]
    fn no_faces_answer_none() {
        assert!(face_for_text(&[], "anything").is_none());
    }
}
