// OpenType / font family names are mixed-case proper nouns rather than
// code identifiers, same rationale as `mapping.rs`.
#![allow(clippy::doc_markdown)]

//! Per-glyph fallback: a character the face chosen for its run does not
//! carry is drawn and measured in the first loaded face that does.
//!
//! The chain in [`crate::candidates`] chooses one face for a segment of
//! a run by name. A face can answer to its name and still lack some of
//! the segment's characters: a check mark in a Korean text face, a kanji
//! in a face cut for Hangul, a Hangul syllable in a Latin face that
//! answered the East Asian slot. PowerPoint draws such a character in
//! another face the machine has (Windows font linking), and so does
//! this crate, from the faces the deck brought and the faces the chain
//! ends in, rather than the chosen face's `.notdef` box.
//!
//! **One function splits, and every consumer reads its answer.**
//! [`faced_segment`] takes the segment and the face chosen for it and
//! answers a [`FacedSegment`]: the text cut into pieces, each with the
//! face that draws it and the glyphs that face shapes for it. The
//! measurer sums the pieces' advances, the drawer outlines each piece in
//! its face, the text layer (and the PDF built from it) records one run
//! per piece. None of them walks the faces a second way, which is what
//! keeps a line laid out at the width it is drawn at.
//!
//! **Where nothing carries a character, `.notdef` is still the floor.**
//! Such a character stays with the chosen face and draws that face's
//! `.notdef` at its own advance, exactly as before; [`FacedSegment::uncovered`]
//! names it so a caller can report it.
//!
//! **A segment the chosen face carries whole is not touched.** It is
//! shaped once, as it always was, and comes back as one piece holding
//! those glyphs, so every drawing whose faces carry their text is the
//! drawing it was, byte for byte.

use std::ops::Range;
use std::sync::Arc;

use crate::text_model::RunProperties;
use ttf_parser::Face;
use unicode_segmentation::UnicodeSegmentation;

use crate::cjk_fallback::GlyphLinkStyle;
use crate::font_resolver::{ChosenFaces, FontResolver};
use crate::opentype::FontFace;
use crate::script_context::{CJK_SCRIPT_CODES, ScriptFontContext};
use crate::shaping::{
    ShapeOptions, ShapedGlyph, direction_of, glyph_advance_px, shape, shape_with_context,
};
use crate::text_measure::{Script, classify_script, classify_script_in, is_east_asian_language};
use crate::text_measurer::FontStyle;

mod faced;
mod glyphs;
mod linked;
mod segment;

pub use faced::*;
pub use glyphs::*;
pub use linked::*;
pub use segment::*;

/// The faces a cluster the chosen face lacks is looked for in, in the
/// order they are asked.
///
/// The order, each face once at its first place:
///
/// 1. the run's other slots for the segment's script, in the order
///    [`crate::candidates::script_font_slots`] gives them (a symbol in a
///    Latin segment tries the run's East Asian face);
///
///    then the faces the platform links for the cluster's script
///    ([`LinkedFaces`]), the list for the letterform of the run's first
///    slot ([`link_style_of`]);
/// 2. the faces the deck and its kit declared
///    ([`FontResolver::declared_faces`]), those of the run's own weight
///    and slant first, each group in declaration order;
/// 3. the faces the chain ends in ([`FontResolver::chain_end_faces`]);
/// 4. the theme's script entries, the cluster's own script first (a
///    Hangul syllable asks `Hang`, a kana `Jpan`, an Arabic letter
///    `Arab`), then the entry the run's language names, which is what
///    decides Han, then the four East Asian entries in
///    [`CJK_SCRIPT_CODES`] order. No East Asian script is placed ahead
///    of another by this: the fixed order only breaks the tie between
///    entries the text says nothing about.
///
/// Measured in PowerPoint for Mac (decks exported to PDF, each
/// character's embedded font read back): a check mark in an Arial run
/// whose East Asian face was Menlo, Arial Unicode MS or D2Coding was
/// drawn in that face, which is step 1. The theme's entries were never
/// asked ahead of the machine's faces: kanji, kana and Hangul in a run
/// whose East Asian face was Arial were drawn in Malgun Gothic under a
/// theme naming Hiragino Mincho ProN, AppleMyungjo, Hiragino Sans GB and
/// Heiti TC for the four scripts, whatever the run's language; and a
/// Hangul syllable in a Japanese run drawn in the `Jpan` entry, which
/// lacks it, came from Batang rather than from the `Hang` entry that
/// carries it. The declared faces and the chain's end stand in for the
/// machine's faces, so they come first.
///
/// Deliberate divergence: PowerPoint never drew `.notdef` for any of
/// those characters, so the theme's entries stay at the end of the list
/// rather than leaving it. Where no declared face and no face of the
/// chain's end carries a character, a theme entry that does draws it
/// instead of the chosen face's `.notdef` box.
///
/// The deck's own faces come before the chain's end because they are
/// the author's word and the bundled faces are nobody's.
///
/// The platform's linked faces come before the deck's own: PowerPoint
/// drew a Hangul syllable in a Calibri run in Malgun Gothic and a kana
/// in a Times New Roman run in Batang while the machine held other faces
/// carrying both ([`crate::cjk_fallback::get_glyph_link_fonts`] names
/// the slides), so the faces it asks are its own list and not whatever
/// else is installed. A host's declared faces stand for the machine's,
/// which is why the list goes ahead of them, and it goes ahead of a face
/// the deck embeds as well: in a Calibri run beside a run in a face the
/// deck embedded and PowerPoint loaded, which carries every one of them,
/// `한글 かな 漢字` were drawn in Malgun Gothic and `汉` in Microsoft
/// JhengHei (probe deck `font-substitution.pptx` slide 4, corpus
/// `decks/probes`). Only the scripts the platform's list was measured for
/// ask it.
#[derive(Clone, Default)]
pub struct FallbackFaces {
    slots: Vec<Arc<FontFace>>,
    /// The theme's entries by ISO 15924 code, the four East Asian codes
    /// in [`CJK_SCRIPT_CODES`] order and then any complex-script code
    /// the segment needs.
    theme: Vec<(&'static str, Arc<FontFace>)>,
    /// The theme entry the run's language names.
    run_theme: Option<Arc<FontFace>>,
    /// The platform's linked faces, by the script of the cluster asking.
    linked: LinkedFaces,
    declared: Vec<Arc<FontFace>>,
    chain_end: Vec<Arc<FontFace>>,
    style: FontStyle,
    /// The face [`MATH_FACE`] resolves to, which a math symbol the run's own
    /// face lacks is looked for in first ([`math_first`]).
    math: Option<Arc<FontFace>>,
    /// Whether the run's language is Korean, Japanese or Chinese, by
    /// `lang` or `altLang`.
    east_asian_lang: bool,
    /// Whether the run's `lang` alone is Korean, Japanese or Chinese,
    /// which gives its quotation marks the East Asian script
    /// ([`crate::split_run_by_script`]); `altLang` does not.
    east_asian_quotes: bool,
}

/// The face PowerPoint draws a math symbol in when the run's face lacks it.
pub const MATH_FACE: &str = "Cambria Math";

/// Whether `ch`, which the run's own face lacks, is looked for in [`MATH_FACE`]
/// before the run's other faces: a letterlike symbol or a mathematical operator
/// whatever the run's language, and an enclosed alphanumeric in a run whose
/// language is not East Asian, which takes its East Asian face first.
///
/// Measured in PowerPoint 16.113.4 for Mac (`testing/powerpoint-probes/ppt-findings`,
/// `glyph-*`): in Arial and Times New Roman runs `①`, `⑳`, `∀` and `℃` were drawn in
/// Cambria Math in English, and `∀` and `℃` in Korean too though Malgun Gothic, the run's
/// East Asian face, holds them; `①` in a Korean run was drawn in Malgun Gothic, `⑳`,
/// which it lacks, in Cambria Math; `⑴` and `※`, which Cambria Math lacks, came from
/// the glyph links. The auto-number `circleNumDbPlain` follows the rule in its first
/// run's face.
#[must_use]
pub fn math_first(ch: char, east_asian_lang: bool) -> bool {
    match ch {
        '\u{2100}'..='\u{214F}' | '\u{2200}'..='\u{22FF}' => true,
        '\u{2460}'..='\u{24FF}' => !east_asian_lang,
        _ => false,
    }
}

/// What [`FallbackFaces::for_run`] reads of a segment's text: whether
/// every character is in the Symbol range, and each character's script as
/// the run's language splits it and as it stands alone. Two segments of
/// one run whose keys are equal fall back to the same faces.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct FallbackTextKey {
    symbol: bool,
    scripts: Vec<(Script, Script)>,
}

impl FallbackFaces {
    /// The [`FallbackTextKey`] of `segment` in a run with `props`.
    #[must_use]
    pub fn text_key(props: &RunProperties, segment: &str) -> FallbackTextKey {
        let east_asian = is_east_asian_language(props.lang.as_deref());
        let mut scripts: Vec<(Script, Script)> = Vec::new();
        for ch in segment.chars() {
            let pair = (
                classify_script_in(ch as u32, east_asian),
                classify_script(ch as u32),
            );
            if !scripts.contains(&pair) {
                scripts.push(pair);
            }
        }
        FallbackTextKey {
            symbol: segment
                .chars()
                .all(|c| crate::text_measure::is_sym_pua_codepoint(c as u32)),
            scripts,
        }
    }

    /// The faces a segment of `script` in a run with `props` falls back
    /// to, looked up through `resolver`: the same resolver the segment's
    /// own face came from, so a measurer and a drawer holding one
    /// resolver ask one list.
    ///
    /// `theme_fallback` is the theme entry
    /// [`ScriptFontContext::fallback_for_run`] names for the whole run,
    /// which a caller already holds for the chain.
    ///
    /// Lookups go through [`FontResolver::resolve_answered`], which
    /// records nothing: a fallback asked for one character is not a
    /// substitution of the family the run named.
    #[must_use]
    pub fn for_run(
        resolver: &dyn FontResolver,
        props: &RunProperties,
        script: Script,
        segment: &str,
        script_fonts: &ScriptFontContext,
        theme_fallback: Option<&str>,
    ) -> Self {
        let style = FontStyle {
            bold: props.bold.unwrap_or(false),
            italic: props.italic.unwrap_or(false),
        };
        let resolve = |name: &str| -> Option<Arc<FontFace>> {
            if name.is_empty() {
                return None;
            }
            crate::variants::resolve_styled(resolver, name, style)
                .or_else(|| resolver.resolve_answered(name).map(|answer| answer.face))
        };
        // The theme entry is left out of the slots: the theme step below
        // puts a cluster's own script ahead of the run's entry, which a
        // slot list naming the run's entry first would undo.
        let slots: Vec<Arc<FontFace>> =
            crate::candidates::script_font_slots(script, segment, props, None)
                .into_iter()
                .flatten()
                .filter_map(resolve)
                .collect();
        let linked = LinkedFaces::new(
            resolver,
            link_style_of(slots.first().map(AsRef::as_ref)),
            segment,
            props.lang.as_deref(),
        );
        let mut codes: Vec<&'static str> = CJK_SCRIPT_CODES.to_vec();
        for part_script in segment.chars().map(|ch| classify_script(ch as u32)) {
            if let Some(code) = part_script.code().filter(|_| part_script.is_complex())
                && !codes.contains(&code)
            {
                codes.push(code);
            }
        }
        let theme = codes
            .into_iter()
            .filter_map(|code| {
                let name = script_fonts.fallback_font(code)?;
                resolve(name).map(|face| (code, face))
            })
            .collect();
        let run_theme = theme_fallback.and_then(resolve);
        Self {
            slots,
            theme,
            run_theme,
            linked,
            declared: by_style(resolver.declared_faces(), style),
            chain_end: resolver.chain_end_faces(),
            style,
            // The family PowerPoint looks a math symbol up in, whatever the run names: asked
            // as a chosen one, so no face installed on the machine answers it.
            math: {
                let chosen = ChosenFaces::all(resolver);
                crate::variants::resolve_styled(&chosen, MATH_FACE, style)
                    .or_else(|| chosen.resolve_answered(MATH_FACE).map(|answer| answer.face))
            },
            east_asian_lang: crate::kinsoku::east_asian_language(
                props.lang.as_deref(),
                props.alt_lang.as_deref(),
            )
            .is_some(),
            east_asian_quotes: is_east_asian_language(props.lang.as_deref()),
        }
    }

    /// A list with no theme and no math face: `slots`, `linked`, `declared`
    /// then `chain_end`, for a measurer that knows a run by its family names
    /// and its `lang` alone.
    ///
    /// `slots` are the run's own faces, the Latin one and the East Asian
    /// one, in that order; `linked` is [`LinkedFaces::new`] for the text
    /// and `lang`.
    #[must_use]
    pub fn from_faces(
        slots: Vec<Arc<FontFace>>,
        linked: LinkedFaces,
        declared: Vec<Arc<FontFace>>,
        chain_end: Vec<Arc<FontFace>>,
        style: FontStyle,
        lang: Option<&str>,
    ) -> Self {
        Self {
            slots,
            theme: Vec::new(),
            run_theme: None,
            linked,
            declared: by_style(declared, style),
            chain_end,
            style,
            math: None,
            east_asian_lang: false,
            east_asian_quotes: is_east_asian_language(lang),
        }
    }

    /// The first face of the list that carries every character of
    /// `cluster` that draws anything, pinned to the run's weight and
    /// slant; `None` when none does.
    ///
    /// The same choice [`faced_segment`] makes for a cluster, for a
    /// measurer that walks a run a character at a time rather than by
    /// segment.
    #[must_use]
    pub fn face_carrying(&self, cluster: &str) -> Option<Arc<FontFace>> {
        self.candidates_for(cluster)
            .into_iter()
            .find(|face| carries(&face.face(), cluster))
            .map(|face| crate::variants::pin_axes(Arc::clone(face), self.style))
    }

    /// Where `face` stands in the order a character the run's own face
    /// lacks is looked for, by file and face index whatever axes it was
    /// pinned to; `None` for a face the list does not hold.
    #[must_use]
    pub fn rank_of(&self, face: &FontFace) -> Option<usize> {
        let data = face.shared_data();
        self.candidates_for("").into_iter().position(|held| {
            held.face_index() == face.face_index() && Arc::ptr_eq(&held.shared_data(), &data)
        })
    }

    /// The faces `cluster` is looked for in, in order, each once. The
    /// cluster's script is the one the run's split gives it, so a
    /// quotation mark of a run in an East Asian language asks the East
    /// Asian linked faces.
    fn candidates_for(&self, cluster: &str) -> Vec<&Arc<FontFace>> {
        let cluster_script = cluster
            .chars()
            .find(|ch| !is_default_ignorable(*ch))
            .map(|ch| classify_script_in(ch as u32, self.east_asian_quotes));
        let linked: &[Arc<FontFace>] = cluster_script.map_or(&[], |script| self.linked.of(script));
        let own_code = cluster_script
            .filter(|script| {
                matches!(script, Script::Korean | Script::Japanese) || script.is_complex()
            })
            .and_then(Script::code);
        let own = own_code.and_then(|code| {
            self.theme
                .iter()
                .find(|(held, _)| *held == code)
                .map(|(_, face)| face)
        });
        let routed = cluster
            .chars()
            .find(|ch| !is_default_ignorable(*ch))
            .is_some_and(|ch| math_first(ch, self.east_asian_lang));
        let math = self.math.as_ref().filter(|_| routed);
        let (own_face, other_slots) = match self.slots.split_first() {
            Some((first, rest)) => (Some(first), rest),
            None => (None, &[][..]),
        };
        let mut out: Vec<&Arc<FontFace>> = Vec::new();
        let ordered = own_face
            .into_iter()
            .chain(math)
            .chain(other_slots.iter())
            .chain(linked.iter())
            .chain(self.declared.iter())
            .chain(self.chain_end.iter())
            .chain(own)
            .chain(self.run_theme.as_ref())
            .chain(
                self.theme
                    .iter()
                    .filter(|(code, _)| CJK_SCRIPT_CODES.contains(code))
                    .map(|(_, face)| face),
            );
        for face in ordered {
            if !out.iter().any(|held| held.same_face(face)) {
                out.push(face);
            }
        }
        out
    }
}
