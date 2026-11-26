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

use std::collections::HashMap;
use std::ops::Range;
use std::ptr;
use std::sync::{Arc, Mutex, PoisonError};

use crate::text_model::RunProperties;
use ttf_parser::Face;
use unicode_segmentation::UnicodeSegmentation;

use crate::app_fonts::WaitingFace;
use crate::cjk_fallback::GlyphLinkStyle;
use crate::drawn_fonts::DrawingFonts;
use crate::font_resolver::{ChosenFaces, FontResolver};
use crate::lazy::Probe;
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
    /// The run's own faces, the Latin one and the East Asian one, in that order.
    slots: Vec<Slot>,
    /// The theme's entries by ISO 15924 code, the four East Asian codes
    /// in [`CJK_SCRIPT_CODES`] order and then any complex-script code
    /// the segment needs, each with the family the theme names.
    theme: Vec<(&'static str, String)>,
    /// The theme entry the run's language names.
    run_theme: Option<String>,
    /// The platform's linked faces, by the script of the cluster asking.
    linked: LinkedFaces,
    declared: Vec<Arc<FontFace>>,
    chain_end: ChainEnd,
    style: FontStyle,
    /// Whether [`MATH_FACE`] is asked for a math symbol the run's own face lacks
    /// ([`math_first`]).
    math: bool,
    /// Whether the run's language is Korean, Japanese or Chinese, by
    /// `lang` or `altLang`.
    east_asian_lang: bool,
    /// Whether the run's `lang` alone is Korean, Japanese or Chinese,
    /// which gives its quotation marks the East Asian script
    /// ([`crate::split_run_by_script`]); `altLang` does not.
    east_asian_quotes: bool,
    /// What [`Self::find`] answered for each cluster through one resolver, shared by the
    /// list's copies: a measurer keeps one list for a run's families and asks it for the
    /// same clusters line after line.
    found: Arc<Mutex<FoundClusters>>,
}

/// The clusters a [`FallbackFaces`] list found a face for, or found no face carries, through
/// the resolver it was asked with first (by address). A cluster that waits for a face is not
/// kept: the wait is noted in the drawing each time it is asked, and the face may arrive.
#[derive(Default)]
struct FoundClusters {
    resolver: Option<usize>,
    /// Each cluster's answer, with what the walk recorded in the drawing under way
    /// ([`DrawingFonts`]), which an answer read again records again: a measurement that reads
    /// it records what it would have recorded walking the list itself.
    clusters: HashMap<String, (Found, Option<Arc<DrawingFonts>>)>,
}

/// How many clusters a [`FallbackFaces`] list keeps; past it the list starts again.
const FOUND_CLUSTERS: usize = 4096;

/// One of a run's own faces: a family looked up through the resolver when the walk gets to
/// it, or a face already read.
#[derive(Clone)]
enum Slot {
    Family(String),
    Face(Arc<FontFace>),
}

/// Where the faces the chain ends in come from.
#[derive(Clone, Default)]
enum ChainEnd {
    /// The resolver's own list ([`FontResolver::chain_end`]), asked entry by entry.
    #[default]
    Resolver,
    /// Faces the caller read.
    Ready(Vec<Arc<FontFace>>),
}

/// How a walk over a [`FallbackFaces`] list for one cluster ended.
#[derive(Clone)]
pub enum Found {
    /// The first face of the list that carries the cluster.
    Face(Arc<FontFace>),
    /// A face whose file has not arrived, ahead of any face that carries the cluster: the
    /// cluster waits for it.
    Waiting(WaitingFace),
    /// No face of the list carries the cluster.
    Nowhere,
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
    /// to: the families the lists name, and the list's order. Nothing is
    /// looked up here but the face of the run's first slot, whose letterform
    /// picks the platform's list; every other face is looked up through the
    /// resolver a walk is given ([`Self::find`]) when the walk gets to it.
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
        // The theme entry is left out of the slots: the theme step below
        // puts a cluster's own script ahead of the run's entry, which a
        // slot list naming the run's entry first would undo.
        let slots: Vec<Slot> = crate::candidates::script_font_slots(script, segment, props, None)
            .into_iter()
            .flatten()
            .filter(|name| !name.is_empty())
            .map(|name| Slot::Family(name.to_owned()))
            .collect();
        let first = slots.iter().find_map(|slot| match slot {
            Slot::Family(name) => match probe_family(resolver, name, style) {
                Probe::Face(face) => Some(face),
                Probe::Waiting(_) | Probe::Absent => None,
            },
            Slot::Face(face) => Some(Arc::clone(face)),
        });
        let linked = LinkedFaces::new(
            resolver,
            link_style_of(first.as_deref()),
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
                (!name.is_empty()).then(|| (code, name.to_owned()))
            })
            .collect();
        let run_theme = theme_fallback
            .filter(|name| !name.is_empty())
            .map(str::to_owned);
        Self {
            slots,
            theme,
            run_theme,
            linked,
            declared: by_style(resolver.declared_faces(), style),
            chain_end: ChainEnd::Resolver,
            style,
            // The family PowerPoint looks a math symbol up in, whatever the run names.
            math: true,
            east_asian_lang: crate::kinsoku::east_asian_language(
                props.lang.as_deref(),
                props.alt_lang.as_deref(),
            )
            .is_some(),
            east_asian_quotes: is_east_asian_language(props.lang.as_deref()),
            found: Arc::default(),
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
            slots: slots.into_iter().map(Slot::Face).collect(),
            theme: Vec::new(),
            run_theme: None,
            linked,
            declared: by_style(declared, style),
            chain_end: ChainEnd::Ready(chain_end),
            style,
            math: false,
            east_asian_lang: false,
            east_asian_quotes: is_east_asian_language(lang),
            found: Arc::default(),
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
    pub fn face_carrying(
        &self,
        resolver: &dyn FontResolver,
        cluster: &str,
    ) -> Option<Arc<FontFace>> {
        match self.find(resolver, cluster) {
            Found::Face(face) => Some(crate::variants::pin_axes(face, self.style)),
            Found::Waiting(_) | Found::Nowhere => None,
        }
    }

    /// Where `face` stands in the order a character the run's own face
    /// lacks is looked for, by file and face index whatever axes it was
    /// pinned to; `None` for a face the list does not hold. The list is
    /// asked up to `face`.
    #[must_use]
    pub fn rank_of(&self, resolver: &dyn FontResolver, face: &FontFace) -> Option<usize> {
        let data = face.shared_data();
        let mut rank = 0;
        let mut found = None;
        self.walk(resolver, "", &mut |held| {
            if held.face_index() == face.face_index() && Arc::ptr_eq(&held.shared_data(), &data) {
                found = Some(rank);
                return true;
            }
            rank += 1;
            false
        });
        found
    }

    /// The first face of the list that carries every character of
    /// `cluster` that draws anything, the faces asked in the order
    /// [`FallbackFaces`] states and none after the one that carries it. A face
    /// whose file has not arrived ends the walk ([`Found::Waiting`]) and the
    /// cluster waits for it in the drawing under way.
    #[must_use]
    pub fn find(&self, resolver: &dyn FontResolver, cluster: &str) -> Found {
        let address = ptr::from_ref(resolver).cast::<()>() as usize;
        let held = |found: &FoundClusters| found.resolver.is_none_or(|r| r == address);
        {
            let found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
            if held(&found)
                && let Some((known, fonts)) = found.clusters.get(cluster)
            {
                let (known, fonts) = (known.clone(), fonts.clone());
                drop(found);
                if let Some(fonts) = fonts {
                    fonts.record_again();
                }
                return known;
            }
        }
        let (answer, fonts) = DrawingFonts::recording(|| self.walk_for(resolver, cluster));
        if !matches!(answer, Found::Waiting(_)) {
            let mut found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
            if held(&found) {
                if found.clusters.len() >= FOUND_CLUSTERS {
                    found.clusters.clear();
                }
                found.resolver = Some(address);
                let fonts = (!fonts.is_empty()).then(|| Arc::new(fonts));
                found
                    .clusters
                    .insert(cluster.to_owned(), (answer.clone(), fonts));
            }
        }
        answer
    }

    /// [`Self::find`] answered by walking the list.
    fn walk_for(&self, resolver: &dyn FontResolver, cluster: &str) -> Found {
        let mut hit = None;
        let waiting = self.walk(resolver, cluster, &mut |face| {
            if carries(&face.face(), cluster) {
                hit = Some(Arc::clone(face));
                return true;
            }
            false
        });
        match (hit, waiting) {
            (Some(face), _) => Found::Face(face),
            (None, Some(waiting)) => {
                let _walk = crate::drawn_fonts::Walk::start();
                crate::drawn_fonts::note_waiting(&waiting);
                Found::Waiting(waiting)
            }
            (None, None) => Found::Nowhere,
        }
    }

    /// Asks the list's faces for `cluster` in order, each face once at its first place, until
    /// `visit` answers true. The file a face is in that has not arrived ends the walk, and is
    /// returned.
    fn walk(
        &self,
        resolver: &dyn FontResolver,
        cluster: &str,
        visit: &mut dyn FnMut(&Arc<FontFace>) -> bool,
    ) -> Option<WaitingFace> {
        let mut seen: Vec<Arc<FontFace>> = Vec::new();
        // One step of the walk: what a lookup gave, and whether the walk is over.
        let mut step = |probe: Probe| -> Option<Option<WaitingFace>> {
            match probe {
                Probe::Face(face) => {
                    if seen.iter().any(|held| held.same_face(&face)) {
                        return None;
                    }
                    let done = visit(&face);
                    seen.push(face);
                    done.then_some(None)
                }
                Probe::Waiting(waiting) => Some(Some(waiting)),
                Probe::Absent => None,
            }
        };
        let family = |name: &str| probe_family(resolver, name, self.style);
        let slot = |slot: &Slot| match slot {
            Slot::Family(name) => family(name),
            Slot::Face(face) => Probe::Face(Arc::clone(face)),
        };
        let cluster_script = cluster
            .chars()
            .find(|ch| !is_default_ignorable(*ch))
            .map(|ch| classify_script_in(ch as u32, self.east_asian_quotes));
        let own_code = cluster_script
            .filter(|script| {
                matches!(script, Script::Korean | Script::Japanese) || script.is_complex()
            })
            .and_then(Script::code);
        let routed = cluster
            .chars()
            .find(|ch| !is_default_ignorable(*ch))
            .is_some_and(|ch| math_first(ch, self.east_asian_lang));

        // The run's own face is the first slot that gives a face; the others follow it and the
        // math face.
        let mut rest = 0;
        for (index, held) in self.slots.iter().enumerate() {
            let probe = slot(held);
            let gave = matches!(probe, Probe::Face(_));
            if let Some(end) = step(probe) {
                return end;
            }
            if gave {
                rest = index + 1;
                break;
            }
            rest = index + 1;
        }
        if self.math && routed {
            let chosen = ChosenFaces::all(resolver);
            let probe = Probe::of(|| {
                crate::variants::resolve_styled(&chosen, MATH_FACE, self.style)
                    .or_else(|| chosen.resolve_answered(MATH_FACE).map(|answer| answer.face))
            });
            if let Some(end) = step(probe) {
                return end;
            }
        }
        for held in &self.slots[rest..] {
            if let Some(end) = step(slot(held)) {
                return end;
            }
        }
        if let Some(script) = cluster_script {
            for name in self.linked.of(script) {
                if let Some(end) = step(Probe::of(|| resolver.resolve_linked(name))) {
                    return end;
                }
            }
        }
        for face in &self.declared {
            if let Some(end) = step(Probe::Face(Arc::clone(face))) {
                return end;
            }
        }
        match &self.chain_end {
            ChainEnd::Ready(faces) => {
                for face in faces {
                    if let Some(end) = step(Probe::Face(Arc::clone(face))) {
                        return end;
                    }
                }
            }
            ChainEnd::Resolver => {
                if let Some(list) = resolver.chain_end() {
                    let chars: Vec<char> = cluster
                        .chars()
                        .filter(|ch| !is_default_ignorable(*ch))
                        .collect();
                    let mut skipped = Vec::new();
                    let mut gave_a_face = false;
                    for index in 0..list.len() {
                        if !chars.iter().all(|&ch| list.may_carry(index, ch)) {
                            skipped.push(index);
                            continue;
                        }
                        let probe = list.probe(index);
                        gave_a_face |= matches!(probe, Probe::Face(_));
                        if let Some(end) = step(probe) {
                            return end;
                        }
                    }
                    // No entry gives a face: the faces standing in for the list follow.
                    if !gave_a_face
                        && skipped
                            .iter()
                            .all(|&index| matches!(list.probe(index), Probe::Absent))
                    {
                        for face in list.rescue() {
                            if let Some(end) = step(Probe::Face(face)) {
                                return end;
                            }
                        }
                    }
                }
            }
        }
        if let Some(code) = own_code
            && let Some((_, name)) = self.theme.iter().find(|(held, _)| *held == code)
            && let Some(end) = step(family(name))
        {
            return end;
        }
        if let Some(name) = &self.run_theme
            && let Some(end) = step(family(name))
        {
            return end;
        }
        for (_, name) in self
            .theme
            .iter()
            .filter(|(code, _)| CJK_SCRIPT_CODES.contains(code))
        {
            if let Some(end) = step(family(name)) {
                return end;
            }
        }
        None
    }
}

/// `name` looked up through `resolver` in `style`, as a fallback is: the styled face of the
/// family where it has one, else the family's face; the file the lookup asked for that has not
/// arrived when it gave none.
fn probe_family(resolver: &dyn FontResolver, name: &str, style: FontStyle) -> Probe {
    if name.is_empty() {
        return Probe::Absent;
    }
    Probe::of(|| {
        crate::variants::resolve_styled(resolver, name, style)
            .or_else(|| resolver.resolve_answered(name).map(|answer| answer.face))
    })
}
