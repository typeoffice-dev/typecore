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
use crate::font_resolver::FontResolver;
use crate::opentype::FontFace;
use crate::script_context::{CJK_SCRIPT_CODES, ScriptFontContext};
use crate::shaping::{
    ShapeOptions, ShapedGlyph, direction_of, glyph_advance_px, shape, shape_with_context,
};
use crate::text_measure::{Script, classify_script};
use crate::text_measurer::FontStyle;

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
}

impl FallbackFaces {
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
        }
    }

    /// A list with no theme: `slots`, `linked`, `declared` then
    /// `chain_end`, for a measurer that knows a run by its family names
    /// alone.
    ///
    /// `slots` are the run's own faces, the Latin one and the East Asian
    /// one, in that order; `linked` is [`LinkedFaces::new`] for the text.
    #[must_use]
    pub fn from_faces(
        slots: Vec<Arc<FontFace>>,
        linked: LinkedFaces,
        declared: Vec<Arc<FontFace>>,
        chain_end: Vec<Arc<FontFace>>,
        style: FontStyle,
    ) -> Self {
        Self {
            slots,
            theme: Vec::new(),
            run_theme: None,
            linked,
            declared: by_style(declared, style),
            chain_end,
            style,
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

    /// The faces `cluster` is looked for in, in order, each once.
    fn candidates_for(&self, cluster: &str) -> Vec<&Arc<FontFace>> {
        let cluster_script = cluster
            .chars()
            .find(|ch| !is_default_ignorable(*ch))
            .map(|ch| classify_script(ch as u32));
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
        let mut out: Vec<&Arc<FontFace>> = Vec::new();
        let ordered = self
            .slots
            .iter()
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

/// The platform's linked faces ([`FontResolver::linked_faces`]) for the
/// scripts a text holds: one list for every East Asian script, since the
/// platform's East Asian list does not depend on which of the four a
/// character belongs to, and one per complex script.
#[derive(Clone, Default)]
pub struct LinkedFaces {
    east_asian: Vec<Arc<FontFace>>,
    complex: Vec<(Script, Vec<Arc<FontFace>>)>,
}

impl LinkedFaces {
    /// The lists `resolver` answers for a run whose face is of `style`,
    /// for every script `text` holds.
    #[must_use]
    pub fn new(resolver: &dyn FontResolver, style: GlyphLinkStyle, text: &str) -> Self {
        let mut linked = Self::default();
        let mut east_asian_asked = false;
        for ch in text.chars() {
            let script = classify_script(ch as u32);
            if script.is_ea() && script != Script::Pua {
                if !east_asian_asked {
                    east_asian_asked = true;
                    linked.east_asian = resolver.linked_faces(style, Script::SharedCjk);
                }
            } else if script.is_complex() && !linked.complex.iter().any(|(held, _)| *held == script)
            {
                linked
                    .complex
                    .push((script, resolver.linked_faces(style, script)));
            }
        }
        linked
    }

    /// The faces a cluster of `script` asks.
    fn of(&self, script: Script) -> &[Arc<FontFace>] {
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
fn by_style(faces: Vec<Arc<FontFace>>, style: FontStyle) -> Vec<Arc<FontFace>> {
    let matches = |face: &Arc<FontFace>| {
        (face.weight() >= BOLD_WEIGHT) == style.bold && face.draws_italic() == style.italic
    };
    let (mut first, rest): (Vec<_>, Vec<_>) = faces.into_iter().partition(matches);
    first.extend(rest);
    first
}

/// The weight from which a face counts as bold for [`by_style`], the
/// cut the font-set registration uses.
const BOLD_WEIGHT: u16 = 600;

/// One piece of a [`FacedSegment`]: a run of whole clusters drawn from
/// one face.
#[derive(Clone, Debug)]
struct FacedPiece {
    face: Arc<FontFace>,
    range: Range<usize>,
    glyphs: Vec<ShapedGlyph>,
    fallback: bool,
}

/// A piece of a [`FacedSegment`] as a consumer reads it.
#[derive(Clone, Copy, Debug)]
pub struct PieceView<'a> {
    /// The piece's text, cut from the segment's own text.
    pub text: &'a str,
    /// Where the piece starts in the segment's text, in bytes.
    pub offset: usize,
    /// The face that draws the piece.
    pub face: &'a Arc<FontFace>,
    /// The piece's glyphs as that face shapes them, in drawing order;
    /// each `cluster` is a byte index into [`Self::text`].
    pub glyphs: &'a [ShapedGlyph],
    /// Whether the face is not the one the segment was chosen to draw
    /// in: a face that carried what the chosen one did not.
    pub fallback: bool,
}

impl PieceView<'_> {
    /// The piece's advance in px at `font_size_pt`: its glyphs' advances
    /// in its own face's units.
    #[must_use]
    pub fn advance_px(&self, font_size_pt: f64) -> f64 {
        advance_px(self.face, self.glyphs, font_size_pt)
    }
}

/// A segment of a run and the faces that draw it, piece by piece.
///
/// Built only by [`faced_segment`], which holds what makes it valid:
/// the pieces are contiguous, cover the text, start and end on grapheme
/// cluster boundaries, adjacent pieces differ in face, and every piece
/// is shaped once with the options the segment was asked for.
///
/// **Why the text travels inside it and the ranges do not come out.** A
/// consumer handed a face and a range beside a string can apply the
/// range to another string, the text before its tabs were expanded or
/// the model's text rather than the drawn one, and then draws the wrong
/// characters in somebody's slide with nothing raised. So the pieces are
/// read through [`PieceView`], whose text is already cut.
///
/// **Why there is no face of the segment.** A consumer that takes one
/// face for the whole segment measures it one way and draws it another:
/// the width with the fallback face's advances and the outlines as the
/// chosen face's boxes, or the reverse. Walking the pieces is the only
/// way to reach a face.
#[derive(Clone, Debug)]
pub struct FacedSegment {
    text: String,
    pieces: Vec<FacedPiece>,
    right_to_left: bool,
    /// Clusters no face carried, as byte ranges into `text`.
    uncovered: Vec<Range<usize>>,
}

impl FacedSegment {
    /// The segment's text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The pieces in drawing order: left to right on the page, which for
    /// a right-to-left segment is the last piece of the text first.
    pub fn pieces(&self) -> impl Iterator<Item = PieceView<'_>> {
        let mut ordered: Vec<PieceView<'_>> = self.pieces_in_text_order().collect();
        if self.right_to_left {
            ordered.reverse();
        }
        ordered.into_iter()
    }

    /// The pieces in the order of the text, first character first.
    pub fn pieces_in_text_order(&self) -> impl Iterator<Item = PieceView<'_>> {
        self.pieces.iter().map(|piece| PieceView {
            text: &self.text[piece.range.clone()],
            offset: piece.range.start,
            face: &piece.face,
            glyphs: &piece.glyphs,
            fallback: piece.fallback,
        })
    }

    /// The segment's advance in px at `font_size_pt`: every piece's
    /// glyphs in its own face.
    #[must_use]
    pub fn advance_px(&self, font_size_pt: f64) -> f64 {
        self.pieces
            .iter()
            .map(|piece| advance_px(&piece.face, &piece.glyphs, font_size_pt))
            .sum()
    }

    /// How far a vertical line steps past the segment standing upright,
    /// in px at `font_size_pt`: every piece's vertical advances in its
    /// own face. Meaningful for a segment shaped with
    /// [`ShapeOptions::upright`].
    #[must_use]
    pub fn upright_advance_px(&self, font_size_pt: f64) -> f64 {
        self.pieces
            .iter()
            .map(|piece| {
                let upem = f64::from(piece.face.units_per_em());
                if upem == 0.0 {
                    return 0.0;
                }
                let scale = font_size_pt * (96.0 / 72.0) / upem;
                let units: i64 = piece
                    .glyphs
                    .iter()
                    .map(|glyph| i64::from(glyph.y_advance))
                    .sum();
                units as f64 * scale
            })
            .sum()
    }

    /// Whether one face draws the whole segment.
    #[must_use]
    pub fn is_single_face(&self) -> bool {
        self.pieces.len() <= 1
    }

    /// The clusters no face in the list carried, which draw the chosen
    /// face's `.notdef`.
    pub fn uncovered(&self) -> impl Iterator<Item = &str> {
        self.uncovered.iter().map(|range| &self.text[range.clone()])
    }
}

/// Each character's advance across `segments`, in text order, in px at
/// `font_size_pt`: a shaped cluster's width shared evenly among the
/// graphemes it covers, on each grapheme's first character, and zero on
/// a grapheme's other characters. A kerned pair moves the second
/// character, a ligature of two letters puts half its width on each,
/// and a combining mark advances nothing. The advances sum to the
/// segments' width.
#[must_use]
pub fn character_advances(segments: &[FacedSegment], font_size_pt: f64) -> Vec<f64> {
    let mut out = Vec::new();
    for segment in segments {
        for piece in segment.pieces_in_text_order() {
            let upem = f64::from(piece.face.units_per_em());
            let scale = if upem == 0.0 {
                0.0
            } else {
                font_size_pt * (96.0 / 72.0) / upem
            };
            // A shaped cluster's width in px, keyed by where it starts.
            let mut starts: Vec<(usize, f64)> = Vec::new();
            for glyph in piece.glyphs {
                let at = glyph.cluster as usize;
                let advance = glyph_advance_px(glyph, scale);
                match starts.iter_mut().find(|(start, _)| *start == at) {
                    Some((_, px)) => *px += advance,
                    None => starts.push((at, advance)),
                }
            }
            starts.sort_by_key(|(start, _)| *start);
            // Every character belongs to a cluster, the first from the
            // piece's start, so the advances count the piece's
            // characters whatever the shaper reported.
            if starts.first().is_none_or(|(start, _)| *start != 0) && !piece.text.is_empty() {
                starts.insert(0, (0, 0.0));
            }
            for (index, (start, px)) in starts.iter().enumerate() {
                let end = starts
                    .get(index + 1)
                    .map_or(piece.text.len(), |(next, _)| *next);
                let cluster = piece.text.get(*start..end).unwrap_or_default();
                // A ligature is one cluster over several graphemes, and
                // its width is shared out among them evenly, which is
                // where a caret between its letters is placed; a mark is
                // inside its base's grapheme and advances nothing.
                let graphemes = cluster.graphemes(true).count().max(1);
                let share = *px / graphemes as f64;
                for grapheme in cluster.graphemes(true) {
                    for (index, _) in grapheme.char_indices() {
                        out.push(if index == 0 { share } else { 0.0 });
                    }
                }
            }
        }
    }
    out
}

/// The glyphs a character is drawn with: the face that shapes it and the glyphs of
/// the cluster it starts.
#[derive(Clone, Debug)]
pub struct CharacterGlyphs {
    /// The face that draws the character: the run's, or the face of a fallback chain
    /// that carried what the run's face did not.
    pub face: Arc<FontFace>,
    /// The glyphs of the cluster the character starts, in drawing order; empty for a
    /// character inside a cluster (a ligature's second letter, a combining mark), whose
    /// glyphs the cluster's first character carries.
    pub glyphs: Vec<ClusterGlyph>,
}

impl PartialEq for CharacterGlyphs {
    fn eq(&self, other: &Self) -> bool {
        self.face.same_face(&other.face) && self.glyphs == other.glyphs
    }
}

/// One shaped glyph of a cluster.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClusterGlyph {
    /// The glyph's id in [`CharacterGlyphs::face`], as the shaper chose it.
    pub id: u16,
    /// Where the glyph is drawn, in px from where the cluster's first character
    /// starts: the advances of the cluster's glyphs before it and its own offset.
    pub x: f64,
    /// The glyph's shift off the baseline, in px, downwards positive.
    pub y: f64,
    /// The glyph's own advance, in px.
    pub advance: f64,
}

/// What a run is drawn with, character by character, in text order: each character's
/// advance (as [`character_advances`] gives it) and its glyphs (`None` for a character
/// nothing draws). The two are one answer so a caret and a glyph are placed from the
/// same shaping.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunGlyphs {
    /// Each character's advance in px.
    pub advances: Vec<f64>,
    /// Each character's glyphs.
    pub glyphs: Vec<Option<CharacterGlyphs>>,
}

/// Each character's glyphs across `segments`, in text order, at `font_size_pt`: a
/// cluster's glyphs on its first character, the face that shaped them on every
/// character of it. A character no piece holds draws nothing and answers `None`.
#[must_use]
pub fn character_glyphs(
    segments: &[FacedSegment],
    font_size_pt: f64,
) -> Vec<Option<CharacterGlyphs>> {
    let mut out = Vec::new();
    for segment in segments {
        let text = segment.text();
        // The character index of every byte a character starts at.
        let mut char_at = vec![usize::MAX; text.len() + 1];
        let mut count = 0;
        for (index, (byte, _)) in text.char_indices().enumerate() {
            char_at[byte] = index;
            count = index + 1;
        }
        char_at[text.len()] = count;
        let mut chars: Vec<Option<CharacterGlyphs>> = vec![None; count];
        for piece in segment.pieces_in_text_order() {
            let upem = f64::from(piece.face.units_per_em());
            let scale = if upem == 0.0 {
                0.0
            } else {
                font_size_pt * (96.0 / 72.0) / upem
            };
            // Every character of the piece is drawn by its face; the glyphs go on the
            // character each cluster starts at.
            let start = char_at.get(piece.offset).copied().unwrap_or(usize::MAX);
            let end = char_at
                .get(piece.offset + piece.text.len())
                .copied()
                .unwrap_or(usize::MAX);
            for slot in chars.get_mut(start..end).into_iter().flatten() {
                *slot = Some(CharacterGlyphs {
                    face: Arc::clone(piece.face),
                    glyphs: Vec::new(),
                });
            }
            let mut pen: Vec<(usize, f64)> = Vec::new();
            for glyph in piece.glyphs {
                let byte = piece.offset + glyph.cluster as usize;
                let Some(&index) = char_at.get(byte).filter(|&&i| i != usize::MAX) else {
                    continue;
                };
                let advance = glyph_advance_px(glyph, scale);
                let at = match pen.iter_mut().find(|(i, _)| *i == index) {
                    Some((_, x)) => {
                        let at = *x;
                        *x += advance;
                        at
                    }
                    None => {
                        pen.push((index, advance));
                        0.0
                    }
                };
                if let Some(Some(drawn)) = chars.get_mut(index) {
                    drawn.glyphs.push(ClusterGlyph {
                        id: glyph.glyph.0,
                        x: at + f64::from(glyph.x_offset) * scale,
                        y: -f64::from(glyph.y_offset) * scale,
                        advance,
                    });
                }
            }
        }
        out.extend(chars);
    }
    out
}

/// `glyphs` of `face` as px at `font_size_pt`.
fn advance_px(face: &FontFace, glyphs: &[ShapedGlyph], font_size_pt: f64) -> f64 {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 {
        return 0.0;
    }
    let scale = font_size_pt * (96.0 / 72.0) / upem;
    glyphs
        .iter()
        .map(|glyph| glyph_advance_px(glyph, scale))
        .sum()
}

/// Whether `ch` is drawn as nothing wherever it appears, so a face
/// lacking it lacks nothing: the joiners, the variation selectors, the
/// other default-ignorable code points, and the C0 and C1 controls.
pub(crate) fn is_default_ignorable(ch: char) -> bool {
    let cp = ch as u32;
    ch.is_control()
        || matches!(
            cp,
            0x00AD
                | 0x034F
                | 0x061C
                | 0x115F..=0x1160
                | 0x17B4..=0x17B5
                | 0x180B..=0x180F
                | 0x200B..=0x200F
                | 0x202A..=0x202E
                | 0x2060..=0x206F
                | 0x3164
                | 0xFE00..=0xFE0F
                | 0xFEFF
                | 0xFFA0
                | 0xFFF0..=0xFFF8
                | 0x1BCA0..=0x1BCA3
                | 0x1D173..=0x1D17A
                | 0xE0000..=0xE0FFF
        )
}

/// Whether `face` has a glyph for every character of `cluster` that
/// draws anything.
fn carries(face: &Face<'_>, cluster: &str) -> bool {
    cluster
        .chars()
        .filter(|ch| !is_default_ignorable(*ch))
        .all(|ch| face.glyph_index(ch).is_some())
}

/// `text` cut into the faces that carry it: [`FacedSegment`] for a
/// segment `primary` was chosen to draw.
///
/// `text` is shaped in `primary` first. When no glyph comes back as
/// `.notdef` that is the answer, one piece, and `fallbacks` is never
/// called, so a segment its face carries costs what it cost before.
/// Otherwise every grapheme cluster `primary` lacks is given the first
/// face of `fallbacks` that carries it ([`FallbackFaces`] states the
/// order), neighbouring clusters of one face are joined, and each piece
/// is shaped in its face with the rest of the segment as context. A
/// cluster no face carries stays with `primary`.
///
/// A variable fallback face is pinned to the run's weight and slant
/// ([`crate::variants::pin_axes`]), as the chosen face is.
#[must_use]
pub fn faced_segment(
    primary: &Arc<FontFace>,
    text: &str,
    options: ShapeOptions,
    fallbacks: impl FnOnce() -> FallbackFaces,
) -> FacedSegment {
    let right_to_left = !options.upright && direction_of(text) == rustybuzz::Direction::RightToLeft;
    let glyphs = shape(primary, text, options);
    let whole = |glyphs: Vec<ShapedGlyph>, uncovered: Vec<Range<usize>>| FacedSegment {
        text: text.to_owned(),
        pieces: if text.is_empty() {
            Vec::new()
        } else {
            vec![FacedPiece {
                face: Arc::clone(primary),
                range: 0..text.len(),
                glyphs,
                fallback: false,
            }]
        },
        right_to_left,
        uncovered,
    };
    if glyphs.iter().all(|glyph| glyph.glyph.0 != 0) {
        return whole(glyphs, Vec::new());
    }
    let fallbacks = fallbacks();
    let (runs, uncovered) = runs_of_faces(primary, &fallbacks, text);
    if runs.len() == 1 && runs[0].1.is_none() {
        return whole(glyphs, uncovered);
    }
    let pieces = runs
        .into_iter()
        .map(|(range, face)| {
            let fallback = face.is_some();
            let face = face.map_or_else(
                || Arc::clone(primary),
                |face| crate::variants::pin_axes(face, fallbacks.style),
            );
            let glyphs = shape_with_context(&face, text, range.clone(), options);
            FacedPiece {
                face,
                range,
                glyphs,
                fallback,
            }
        })
        .collect();
    FacedSegment {
        text: text.to_owned(),
        pieces,
        right_to_left,
        uncovered,
    }
}

/// The face that draws each cluster of `text`, neighbours of one face
/// joined: `None` for `primary`. Beside it, the clusters no face carried.
fn runs_of_faces(
    primary: &FontFace,
    fallbacks: &FallbackFaces,
    text: &str,
) -> (Vec<FaceRun>, Vec<Range<usize>>) {
    let primary_parsed = primary.face();
    let clusters: Vec<(Range<usize>, &str, bool)> = text
        .grapheme_indices(true)
        .map(|(start, cluster)| {
            (
                start..start + cluster.len(),
                cluster,
                carries(&primary_parsed, cluster),
            )
        })
        .collect();
    // Every face a lacking cluster may ask, each parsed once for the
    // segment: a parse walks the face's tables, and `glyph_index` on the
    // face itself would parse again for every character.
    let mut candidate_faces: Vec<Arc<FontFace>> = Vec::new();
    for (_, cluster, carried) in &clusters {
        if *carried {
            continue;
        }
        for face in fallbacks.candidates_for(cluster) {
            if !candidate_faces.iter().any(|held| held.same_face(face)) {
                candidate_faces.push(Arc::clone(face));
            }
        }
    }
    let parsed: Vec<Face<'_>> = candidate_faces.iter().map(|face| face.face()).collect();
    // For each cluster, the face that draws it: `None` for `primary`.
    let mut assigned: Vec<FaceRun> = Vec::new();
    let mut uncovered: Vec<Range<usize>> = Vec::new();
    for (range, cluster, carried) in clusters {
        if carried {
            assigned.push((range, None));
            continue;
        }
        let chosen = fallbacks.candidates_for(cluster).into_iter().find(|face| {
            candidate_faces
                .iter()
                .position(|held| held.same_face(face))
                .and_then(|index| parsed.get(index))
                .is_some_and(|parsed| carries(parsed, cluster))
        });
        if let Some(face) = chosen {
            assigned.push((range, Some(Arc::clone(face))));
        } else {
            uncovered.push(range.clone());
            assigned.push((range, None));
        }
    }
    // Neighbouring clusters of one face become one piece.
    let mut runs: Vec<FaceRun> = Vec::new();
    for (range, face) in assigned {
        let same = runs.last().is_some_and(|(_, last)| match (last, &face) {
            (None, None) => true,
            (Some(a), Some(b)) => a.same_face(b),
            _ => false,
        });
        if same {
            if let Some((last, _)) = runs.last_mut() {
                last.end = range.end;
            }
        } else {
            runs.push((range, face));
        }
    }
    (runs, uncovered)
}

/// A stretch of a segment and the fallback face drawing it, `None` for
/// the face the segment was chosen to draw in.
type FaceRun = (Range<usize>, Option<Arc<FontFace>>);

/// [`faced_segment`] for a segment of a run the chain chose `primary`
/// for, with the run's fallback list built through `resolver` only if a
/// cluster needs it: the call the renderer's drawer and the measurer
/// paired to it both make, so they answer from one list.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn faced_run_segment(
    resolver: &dyn FontResolver,
    primary: &Arc<FontFace>,
    props: &RunProperties,
    script: Script,
    text: &str,
    script_fonts: &ScriptFontContext,
    theme_fallback: Option<&str>,
    options: ShapeOptions,
) -> FacedSegment {
    faced_segment(primary, text, options, || {
        FallbackFaces::for_run(resolver, props, script, text, script_fonts, theme_fallback)
    })
}
