//! [`TextMeasurer`] trait + heuristic / opentype-backed implementations.
//!
//! The trait abstracts the
//! `measure_text_width` / `get_line_height_ratio` / `get_ascender_ratio`
//! triplet so callers (e.g. [`crate::wrap_paragraph`]) stay backend-
//! agnostic.
//!
//! Two backends ship in the crate:
//!
//! - [`HeuristicTextMeasurer`] - delegates to [`crate::text_measure`]
//!   (heuristic + offline-extracted fallback metrics). Default for any
//!   environment without ttf data.
//! - [`OpentypeTextMeasurer`] - owns a [`FontResolver`] and queries it
//!   per-name. The resolver is responsible for `mapping` and CJK
//!   fallback walking; the measurer only knows `name → Arc<FontFace>`.
//!
//! ## Resolver responsibility (single source for name resolution)
//!
//! The measurer asks the resolver, and the resolver does **all** name
//! resolution: the mapping and CJK fallback walk is
//! [`crate::standard_resolver_chain`]'s alone, so no second statement of
//! the chain can drift from it. Construct with
//! [`OpentypeTextMeasurer::from_fonts`] for the standard
//! `Mapped(Cjk(Buffer))` chain, or [`OpentypeTextMeasurer::with_resolver`]
//! when you want to plug in a custom resolver (e.g.
//! [`crate::deck_resolver`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::candidates::{ChainOrder, FontChain};
use crate::cjk_fallback::CjkPlatform;
use crate::fallback::RunGlyphs;
use crate::font_resolver::{
    BufferFontResolver, CjkFallbackResolver, FontResolver, FontVariantResolver, MappedFontResolver,
};
use crate::line_metrics::drawn_faces_ascender_ratio;
use crate::mapping::FontMapping;
use crate::opentype::FontFace;
use crate::script_context::ScriptFontContext;
use crate::shaping::{KernThreshold, MissingGlyphAdvance, ShapeOptions};
use crate::text_measure;
use crate::text_model::RunProperties;
use slideglance_units::Pt;
use ttf_parser::Tag;

/// Variable-font axis tag for weight (`wght`).
const AXIS_WGHT: Tag = Tag::from_bytes(b"wght");
/// Variable-font axis tag for italic (`ital`).
const AXIS_ITAL: Tag = Tag::from_bytes(b"ital");

/// Apply style-driven variation axes (`wght`, `ital`) when the face is
/// a variable font. For static faces or default style, returns the
/// original `Arc<FontFace>` unchanged. KDD-13 implementation.
fn apply_style_variations(face: Option<Arc<FontFace>>, style: FontStyle) -> Option<Arc<FontFace>> {
    let arc = face?;
    if !arc.is_variable() || (!style.bold && !style.italic) {
        return Some(arc);
    }
    let mut owned: FontFace = (*arc).clone();
    if style.bold {
        owned.set_variation(AXIS_WGHT, 700.0);
    }
    if style.italic {
        owned.set_variation(AXIS_ITAL, 1.0);
    }
    Some(Arc::new(owned))
}

const DEFAULT_LINE_HEIGHT_RATIO: f64 = 1.2;
const DEFAULT_ASCENDER_RATIO: f64 = 1.0;

/// Combined bold + italic state passed to text measurement.
///
/// Replaces the previous `bold: bool` parameter on
/// [`TextMeasurer::measure_text_width`]. Italic is plumbed through D0;
/// italic-aware advance computation lands in D3 (KDD-13) - until then
/// implementations may treat `italic` as informational.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct FontStyle {
    /// Bold weight signal - equivalent to `<a:rPr b="1">`.
    pub bold: bool,
    /// Italic posture signal - equivalent to `<a:rPr i="1">`.
    pub italic: bool,
}

/// The box a run occupies when the run's own content, and not the
/// characters it carries, decides how much room it takes.
///
/// A run that answers one of these is drawn as a single unit: it never
/// breaks across lines, its advance is not a measurement of its text,
/// and its height is not its font size times a line-height ratio. Every
/// figure is in pixels, and the ascent and descent are both positive,
/// measured from the baseline the run sits on.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct AtomicRunBox {
    /// The advance width the run takes on its line.
    pub advance: f64,
    /// How far the run reaches above its baseline.
    pub ascent: f64,
    /// How far it reaches below.
    pub descent: f64,
}

impl AtomicRunBox {
    /// Ascent plus descent: how tall a line holding the run has to be.
    #[must_use]
    pub fn height(&self) -> f64 {
        self.ascent + self.descent
    }
}

/// Pluggable text-width / line-height / ascender measurement.
///
/// The renderer's wrap pass and baseline-offset pass use this trait to
/// stay independent of the backend.
pub trait TextMeasurer {
    /// Estimated rendered pixel width of `text` at `font_size_pt`.
    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64;

    /// Like [`Self::measure_text_width`] but accepts a pre-built CSS
    /// `font-family` chain string (KDD-15). Browser-backed measurers
    /// (canvas / wasm) use the chain verbatim so their measurement
    /// matches the rendered SVG `font-family` attribute exactly,
    /// eliminating wrap drift between measurement and render.
    ///
    /// The default implementation ignores the chain and forwards to
    /// [`Self::measure_text_width`] - native OpenType / heuristic
    /// backends do not need it because they consult font bytes
    /// directly via `font_family` / `font_family_ea`.
    ///
    /// Implementations should override this method only when the
    /// measurement backend is browser-driven (e.g. `OffscreenCanvas`).
    fn measure_text_width_with_chain(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
        font_family_chain: Option<&str>,
    ) -> f64 {
        let _ = font_family_chain;
        self.measure_text_width(text, font_size_pt, style, font_family, font_family_ea)
    }

    /// The width of `text` drawn as part of a run with `props`.
    ///
    /// A run carries more than its two family names: its symbol
    /// family, its language and its alternate language, which together
    /// decide the faces the renderer tries and in what order. A measurer
    /// paired to the renderer needs all of it; one that measures by
    /// family name alone needs the two names, which is what the default
    /// hands to [`Self::measure_text_width_with_chain`] together with
    /// `chain` for a browser-backed measurer.
    fn measure_run_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        self.measure_text_width_with_chain(
            text,
            font_size_pt,
            style,
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
            chain,
        )
    }

    /// How far each character of `text` moves the pen when the run is
    /// drawn, one entry per character in text order, summing to
    /// [`Self::measure_run_width`] less its tracking.
    ///
    /// A caret or a selection is placed by these, so they have to be the
    /// advances the drawer steps by: a kerned pair moves the second
    /// character, and a ligature's width sits on its first character
    /// with the rest at zero. The default measures each character alone,
    /// which is right for a measurer that measures by the character; a
    /// measurer that shapes answers from its shaped glyphs.
    fn measure_run_advances(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> Vec<f64> {
        per_character_advances(self, text, font_size_pt, style, props, chain)
    }

    /// What each character of `text` advances by and is drawn with when the run is
    /// drawn: [`Self::measure_run_advances`]' advances beside the glyphs and the face
    /// the drawer draws each character's cluster with, from one shaping, so a renderer
    /// draws the glyphs the line was placed by and never shapes or looks a character up
    /// again. The default names no glyph for any character, which is what a measurer
    /// that does not shape can say.
    fn measure_run_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        RunGlyphs {
            advances: self.measure_run_advances(text, font_size_pt, style, props, chain),
            glyphs: vec![None; text.chars().count()],
        }
    }

    /// How far a vertical line advances past `text` standing upright,
    /// character by character, as `vert="eaVert"` stands East Asian
    /// characters: the sum of the faces' vertical advances, in px.
    ///
    /// The default answers the horizontal width, which is what a
    /// measurer that reads no `vmtx` can say and what a text-mode render
    /// lays out against. A measurer paired to the renderer reads the
    /// advance the drawer steps by.
    fn measure_upright_advance(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        self.measure_run_width(text, font_size_pt, style, props, chain)
    }

    /// Every character of `text` standing upright in a vertical line, each
    /// in a cell of its own: its advance down the line, as
    /// [`TextMeasurer::measure_upright_advance`] sums them, and the glyph
    /// that draws it, the face's vertical form (`vert`, `vrt2`) where it has
    /// one. The drawer stands these glyphs in their cells and never shapes or
    /// looks a character up again. The default names no glyph and answers
    /// each character's upright advance.
    fn measure_upright_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        let mut buf = [0_u8; 4];
        RunGlyphs {
            advances: text
                .chars()
                .map(|ch| {
                    self.measure_upright_advance(
                        ch.encode_utf8(&mut buf),
                        font_size_pt,
                        style,
                        props,
                        chain,
                    )
                })
                .collect(),
            glyphs: vec![None; text.chars().count()],
        }
    }

    /// Natural line-height (× fontSize) for the run's primary or EA
    /// font. Defaults to `1.2` when no metrics resolve.
    fn get_line_height_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>)
    -> f64;

    /// Ascender ratio (× fontSize) for the run's primary or EA font.
    /// Defaults to `1.0` when no metrics resolve.
    fn get_ascender_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64;

    /// One cell of a stacked (`vert="wordArtVert"`) column for a run in
    /// these families, as shares of the font size ([`StackedCell`]).
    ///
    /// The default reads the cell from this measurer's line height
    /// ratio, which is the face's extent for a measurer holding no faces;
    /// a measurer holding faces answers [`stacked_cell_of`] for the face
    /// the families resolve to. A measurer that wraps another answers for
    /// the one it wraps.
    fn stacked_cell(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> StackedCell {
        let extent = self.get_line_height_ratio(font_family, font_family_ea);
        let ascent = self.get_ascender_ratio(font_family, font_family_ea);
        StackedCell::of_extent(extent, (extent - ascent).max(0.0))
    }

    /// How far one row of `kumimoji` digits steps down an upright
    /// column, as a share of the font size ([`kumimoji_row_of`]).
    ///
    /// The default reads it from this measurer's ascender ratio, which is
    /// the face's ascent for a measurer holding no faces; a measurer
    /// holding faces answers [`kumimoji_row_of`] for the face the
    /// families resolve to. A measurer that wraps another answers for
    /// the one it wraps.
    fn kumimoji_row(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        crate::line_metrics::SINGLE_LINE_PITCH_EM
            * self.get_ascender_ratio(font_family, font_family_ea)
    }

    /// How far above the baseline the middle of the em box stands for a
    /// run in these families, as a share of the font size
    /// ([`upright_centre_of`]).
    ///
    /// The default reads it from this measurer's ascender ratio, taking
    /// the face's extent as the single line's pitch; a measurer holding
    /// faces answers [`upright_centre_of`] for the face the families
    /// resolve to. A measurer that wraps another answers for the one it
    /// wraps.
    fn upright_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let line = crate::line_metrics::SINGLE_LINE_PITCH_EM;
        let ascent = self.get_ascender_ratio(font_family, font_family_ea);
        (ascent - (line - ascent)) / 2.0
    }

    /// How far above the baseline the middle of the em box an upright East
    /// Asian glyph is centred on stands for a run in these families, as a
    /// share of the font size ([`upright_glyph_centre_of`]).
    ///
    /// The column a glyph stands in is placed by [`Self::upright_centre`]
    /// and the glyph is drawn about this figure, which is the same
    /// for a face whose `hhea` table states no line gap and differs
    /// where it does. The default answers [`Self::upright_centre`]; a
    /// measurer holding faces answers for the face the families resolve
    /// to, and one that wraps another answers for the one it wraps.
    fn upright_glyph_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.upright_centre(font_family, font_family_ea)
    }

    /// Where the underline and strikethrough of a run in these families
    /// lie ([`crate::decoration`]): the figures of the face the run is
    /// measured in, or [`crate::decoration::DecorationMetrics::FALLBACK`]
    /// for a measurer that holds no faces.
    fn decoration_metrics(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> crate::decoration::DecorationMetrics {
        let _ = (font_family, font_family_ea);
        crate::decoration::DecorationMetrics::FALLBACK
    }

    /// The figures of every face a run with `props` draws `text` in: the
    /// face each script part is drawn in and each face a character it
    /// lacks falls back to, in text order, each once. A highlight reaches
    /// as far as the faces a line draws, so a Hangul, kana or Han letter
    /// drawn from a fallback face widens it as that face does (CJK
    /// equality: the four scripts are resolved alike).
    ///
    /// The default answers [`Self::decoration_metrics`] of the run's two
    /// families. The measurer paired to the renderer answers the faces
    /// path mode draws; a measurer beside a text-mode render answers the
    /// default, since the viewer picks the faces a `<text>` falls back to;
    /// one that wraps another answers for the one it wraps.
    fn drawn_decoration_metrics(
        &self,
        text: &str,
        props: &RunProperties,
    ) -> Vec<crate::decoration::DecorationMetrics> {
        let _ = text;
        vec![self.decoration_metrics(
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
        )]
    }

    /// The ascender ratio a run of `props` holding `text` sets its line
    /// with: [`Self::get_ascender_ratio`] of its families, or, where the
    /// text draws with more than one face ([`Self::drawn_decoration_metrics`],
    /// a letter its face lacks drawn from a fallback), the share the
    /// largest ascent and the largest descent among those faces give
    /// ([`drawn_faces_ascender_ratio`]). An equation's
    /// run, set by its own box, and a line break's text take the families'
    /// ratio.
    ///
    /// Measured in PowerPoint 16.113 for Mac's own PDFs: boxes of `한x` in
    /// Yu Gothic (`Jpan`), Microsoft YaHei (`Hans`) and Microsoft JhengHei
    /// (`Hant`), whose Hangul PowerPoint draws in Malgun Gothic (`Hang`),
    /// and in Malgun Gothic itself, at 12, 20, 32 and 54 pt and 80 %, 100 %
    /// and 150 % spacing. Their first lines stand where ratios of 0.9248 to
    /// 0.9350, 0.9648 to 0.9713 and 0.9722 to 0.9742 put them, where the
    /// faces' own 0.9182, 0.9620 and 0.9705 set 5 of the 36 a point high;
    /// the largest ascent and descent give 0.9392, 0.9674 and 0.9727, which
    /// set one (Yu Gothic at 54 pt and 100 %). CJK equality: the rule reads
    /// whichever faces the text draws with, whatever the script, and the
    /// probe holds a face of each of the four scripts.
    ///
    /// A measurer that answers its own ratio for a reason other than the
    /// face (a vertical column) answers that; one that wraps another
    /// answers for the one it wraps.
    fn drawn_ascender_ratio(&self, text: &str, props: &RunProperties) -> f64 {
        let own = self.get_ascender_ratio(
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
        );
        if props.math.is_some() {
            return own;
        }
        let letters: String = text
            .chars()
            .filter(|ch| !matches!(ch, '\n' | '\r' | '\u{b}'))
            .collect();
        if letters.is_empty() {
            return own;
        }
        drawn_faces_ascender_ratio(own, &self.drawn_decoration_metrics(&letters, props))
    }

    /// The box `props` occupies on its own, for a run this crate cannot
    /// measure from font metrics at all.
    ///
    /// A run standing in for an equation is the case this exists for:
    /// the characters it carries are a fallback a reader draws when it
    /// cannot draw the equation, so measuring them answers the wrong
    /// width, and the drawn height comes from the typeset box rather
    /// than from the run's font size. A run that answers a box here is
    /// treated as one unbreakable unit by the wrap and is never split.
    ///
    /// The default answers `None`, which is every run a measurer that
    /// knows only about fonts sees. A caller that can draw such a run
    /// supplies the box by wrapping the measurer it passes in, which is
    /// how the renderer reaches its equation typesetter from here
    /// without this crate depending on it.
    fn atomic_run_box(&self, props: &RunProperties, font_size_pt: f64) -> Option<AtomicRunBox> {
        let _ = (props, font_size_pt);
        None
    }

    /// Whether this measurer sizes text from ratios rather than from a
    /// face's own advances.
    ///
    /// A render that draws glyph outlines from real faces and measures
    /// by ratio lays every line out at a width the drawing does not
    /// keep: a tenth to a seventh out, in either direction depending on
    /// the script, so text overruns its box or falls short of it and
    /// nothing in the output says so. A caller that can see both halves
    /// asks this and records
    /// [`crate::FontReport::note_heuristic_measurement`].
    ///
    /// The default is `false`, which is every measurer built from
    /// faces; a measurer that wraps another answers for the one it
    /// wraps.
    fn measures_by_ratio(&self) -> bool {
        false
    }
}

/// The figures of every face `segments` draw in, in text order, each face
/// once; `None` when they draw nothing.
fn drawn_faces_metrics<'a, I>(segments: I) -> Option<Vec<crate::decoration::DecorationMetrics>>
where
    I: IntoIterator<Item = &'a crate::fallback::FacedSegment>,
{
    let mut faces: Vec<&Arc<FontFace>> = Vec::new();
    for segment in segments {
        for piece in segment.pieces_in_text_order() {
            if !faces.iter().any(|face| face.same_face(piece.face)) {
                faces.push(piece.face);
            }
        }
    }
    (!faces.is_empty()).then(|| {
        faces
            .into_iter()
            .map(|face| crate::decoration::DecorationMetrics::of_face(face))
            .collect()
    })
}

/// Each character of `text` measured alone, as a run of `props`: the
/// advances [`TextMeasurer::measure_run_advances`] answers by default.
fn per_character_advances<M: TextMeasurer + ?Sized>(
    measurer: &M,
    text: &str,
    font_size_pt: f64,
    style: FontStyle,
    props: &RunProperties,
    chain: Option<&str>,
) -> Vec<f64> {
    text.chars()
        .map(|ch| {
            let mut buf = [0_u8; 4];
            measurer.measure_run_width(ch.encode_utf8(&mut buf), font_size_pt, style, props, chain)
        })
        .collect()
}

/// Heuristic + fallback-metrics backend.
///
/// Delegates every method to [`crate::text_measure`]. Renderer chooses
/// this when no real ttf data is available.
#[derive(Debug, Default, Clone, Copy)]
pub struct HeuristicTextMeasurer;

impl TextMeasurer for HeuristicTextMeasurer {
    /// The ratios are this measurer's whole method.
    fn measures_by_ratio(&self) -> bool {
        true
    }

    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        // Italic is accepted but not yet used here - D3 will add an
        // italic advance correction. Bold is still the only signal that
        // changes the heuristic width today.
        text_measure::measure_text_width(
            text,
            font_size_pt,
            style.bold,
            font_family,
            font_family_ea,
        )
    }

    fn get_line_height_ratio(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        text_measure::get_line_height_ratio(font_family, font_family_ea)
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        text_measure::get_ascender_ratio(font_family, font_family_ea)
    }
}

/// Where a family's line height is read from.
///
/// A knob rather than a rule, so a sweep can measure the sources against
/// each other on one tree. The default is [`Self::PowerPoint`], the
/// rule measured in PowerPoint itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineHeightSource {
    /// The face the family resolves to: its `hhea` ascender plus
    /// descender over its em, with no line gap. A family no face
    /// answers for takes the metrics table ([`OpentypeTextMeasurer`])
    /// or the default ratio ([`PairedTextMeasurer`]).
    Face,
    /// The metrics table for every family, whether or not a face
    /// answers: `text_measure::get_line_height_ratio`, which is what a
    /// render with no faces at all uses.
    Table,
    /// The face's `OS/2` Windows metrics, `usWinAscent + usWinDescent`
    /// over its em, which is the extent Windows and `LibreOffice` lay a
    /// line out by; the [`Self::Face`] reading when the face carries no
    /// `OS/2` table.
    WinMetrics,
    /// PowerPoint's rule: every single-spaced line is
    /// [`crate::line_metrics::SINGLE_LINE_PITCH_EM`] of its size, whatever
    /// the face, and the baseline divides that line in the proportion
    /// of the face's ascent to its descent (`OS/2` Windows metrics, or
    /// the typographic ones where `fsSelection` bit 7 asks for them).
    /// The measurement is on the function that divides the line.
    #[default]
    PowerPoint,
}

/// A face's line height as `source` reads it, or `None` for an em of
/// zero. [`LineHeightSource::Table`] is decided before a face is asked,
/// so here it reads as [`LineHeightSource::Face`].
fn face_line_height_ratio(face: &FontFace, source: LineHeightSource) -> Option<f64> {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 {
        return None;
    }
    let from_hhea = (f64::from(face.ascender()) + f64::from(face.descender()).abs()) / upem;
    Some(match source {
        LineHeightSource::PowerPoint => crate::line_metrics::SINGLE_LINE_PITCH_EM,
        LineHeightSource::Face | LineHeightSource::Table => from_hhea,
        LineHeightSource::WinMetrics => face
            .windows_metrics()
            .map_or(from_hhea, |(ascent, descent)| {
                (f64::from(ascent) + f64::from(descent)) / upem
            }),
    })
}

/// Where a single-spaced line's baseline sits below the line's top, as
/// a share of the font size, or `None` for an em of zero.
///
/// Under [`LineHeightSource::PowerPoint`] it is the
/// [`crate::line_metrics::SINGLE_LINE_PITCH_EM`] line divided in the
/// proportion of ascent to descent: measured in PowerPoint 16.113 for
/// Mac at 100 pt, a top-anchored box with no inset puts the first
/// baseline at 94.1 pt for Calibri (win 1950/550), 97.0 pt for Arial,
/// 97.9 pt for Malgun Gothic, 103.0 pt for MS Gothic and SimSun, and
/// 91.9 pt for Aptos and Yu Gothic, each within 0.5 pt of `120 ×
/// ascent / (ascent + descent)`. Aptos sets `fsSelection` bit 7 and is
/// divided by its typographic metrics; the others by `usWinAscent` and
/// `usWinDescent`. Every other source answers the face's ascender over
/// its em.
pub(crate) fn face_ascender_ratio(face: &FontFace, source: LineHeightSource) -> Option<f64> {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 {
        return None;
    }
    let ascender = f64::from(face.ascender());
    if source != LineHeightSource::PowerPoint {
        return Some(ascender / upem);
    }
    let Some((ascent, descent)) = single_line_extent(face) else {
        return Some(ascender / upem);
    };
    Some(crate::line_metrics::SINGLE_LINE_PITCH_EM * ascent / (ascent + descent))
}

/// The ascent and descent PowerPoint divides a face's single line by, as
/// shares of the em: `usWinAscent` and `usWinDescent`, or the `hhea`
/// ascender and descender for a face that sets `fsSelection` bit 7 or
/// has no `OS/2` table ([`face_ascender_ratio`]). `None` for an em of
/// zero or an extent that is not positive.
pub(crate) fn single_line_extent(face: &FontFace) -> Option<(f64, f64)> {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 {
        return None;
    }
    let use_typo = face
        .face()
        .tables()
        .os2
        .is_some_and(|os2| os2.use_typographic_metrics());
    let (ascent, descent) = match face.windows_metrics() {
        Some((a, d)) if !use_typo => (f64::from(a), f64::from(d)),
        _ => (
            f64::from(face.ascender()),
            f64::from(face.descender()).abs(),
        ),
    };
    (ascent + descent > 0.0).then(|| (ascent / upem, descent / upem))
}

/// How far one cell of a stacked (`vert="wordArtVert"`) column steps
/// down the column, and how far its baseline stands above the cell's
/// bottom, both as shares of the font size.
///
/// The column is as wide as a cell is tall: a character stands centred
/// across it, and the next column follows by the cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StackedCell {
    /// The cell's height down the column (and the column's width).
    pub pitch: f64,
    /// The cell's bottom below its baseline.
    pub descent: f64,
}

/// A stacked cell's height over the face's extent ([`stacked_cell_of`]).
pub const STACKED_CELL_PER_EXTENT: f64 = 7.0 / 6.0;

/// The share of the em a stacked cell gives up of a line gap the
/// face's single-line extent does not already hold ([`stacked_cell_of`]).
pub const STACKED_GAP_ALLOWANCE_EM: f64 = 0.1;

impl StackedCell {
    /// The cell [`STACKED_CELL_PER_EXTENT`] times `extent` tall, its
    /// baseline `descent` above its bottom.
    #[must_use]
    pub fn of_extent(extent: f64, descent: f64) -> Self {
        Self {
            pitch: STACKED_CELL_PER_EXTENT * extent,
            descent,
        }
    }
}

/// A stacked (`wordArtVert`) cell in `face`: [`STACKED_CELL_PER_EXTENT`]
/// times the larger of the face's single-line extent
/// (`single_line_extent`) and its `hhea` extent with the line gap less
/// [`STACKED_GAP_ALLOWANCE_EM`], whatever the paragraph's line spacing;
/// the baseline stands the single-line descent above the cell's bottom.
///
/// Measured in PowerPoint 16.113 for Mac on the vertical probe deck
/// (`testing/corpus/decks/probes/vertical.pptx`, slides 5, 6, 11, 12 and
/// 14 to 18), every face at 18 and 28 pt. Faces whose `hhea` gap is zero
/// or held inside their Windows extent step 7/6 of that extent within
/// 0.3 %: Calibri 1.4233 em, Arial 1.3033, Cambria 1.37, Meiryo 1.75,
/// Malgun Gothic 1.552, Microsoft YaHei 1.538, Microsoft JhengHei 1.551,
/// Aptos (typographic metrics) 1.423, Cordia New 1.617, Consolas 1.367,
/// Candara 1.427. Faces whose `hhea` gap lies outside it step 7/6 of the
/// `hhea` extent less 0.1 em: Yu Gothic and Yu Mincho 1.757, Batang and
/// Gulim 1.224, SimSun and KaiTi 1.213 within 0.3 %; MingLiU (1.302),
/// Bauhaus 93 (1.623) and Gabriola (2.05) step 1.5 to 3 % more than the
/// rule gives. Line spacing of 80, 100, 150 and 200 % and of 30 pt left
/// the cell where it was in all five faces it was set in. The first
/// baseline of a column stands its cell less the descent below the
/// column's top, to the 0.96 pt grid PowerPoint places a baseline on.
/// CJK equality: the rule reads the face's tables, whatever the script,
/// and the probe holds Japanese, Korean, Simplified and Traditional
/// Chinese faces.
#[must_use]
pub fn stacked_cell_of(face: &FontFace) -> Option<StackedCell> {
    let (extent, descent) = stacked_extent(face)?;
    Some(StackedCell::of_extent(extent, descent))
}

/// The extent a stacked cell is 7/6 of ([`stacked_cell_of`]) and the
/// face's single-line descent, as shares of the em.
fn stacked_extent(face: &FontFace) -> Option<(f64, f64)> {
    let upem = f64::from(face.units_per_em());
    let (ascent, descent) = single_line_extent(face)?;
    let tables = face.face();
    let spaced = (f64::from(tables.ascender()) - f64::from(tables.descender())
        + f64::from(tables.line_gap()))
        / upem;
    Some((
        (ascent + descent).max(spaced - STACKED_GAP_ALLOWANCE_EM),
        descent,
    ))
}

/// How far one row of `kumimoji` digits steps down an upright
/// (`eaVert`) column in `face`, as a share of the font size: the single
/// line's pitch ([`crate::line_metrics::SINGLE_LINE_PITCH_EM`]) times the
/// part of the face's stacked extent ([`stacked_cell_of`]: the larger of
/// its single-line extent and its `hhea` extent with the line gap less
/// [`STACKED_GAP_ALLOWANCE_EM`]) above its single-line descent.
///
/// Measured in PowerPoint 16.113 for Mac on the vertical probe deck
/// (`testing/corpus/decks/probes/vertical.pptx`, slides 7 and 13), rows
/// of `12345` at 16, 24 and 36 pt: Arial 1.09 em, Microsoft YaHei 1.27,
/// Malgun Gothic 1.3125, Microsoft JhengHei 1.30, Batang and Gulim 1.08,
/// SimSun 1.07 within 1 %; Yu Gothic (1.455), whose `hhea` descent is
/// shorter than its Windows one, and MingLiU (1.10) within 2 %; Calibri
/// (1.154) and Meiryo (1.31) within 3 %.
/// CJK equality: the rule reads the face's tables, whatever the script,
/// and the probe holds Japanese, Korean, Simplified and Traditional
/// Chinese faces.
#[must_use]
pub fn kumimoji_row_of(face: &FontFace) -> Option<f64> {
    let (extent, descent) = stacked_extent(face)?;
    Some(crate::line_metrics::SINGLE_LINE_PITCH_EM * (extent - descent))
}

/// How far above the baseline the middle of `face`'s em box stands, as a
/// share of the font size: half the difference of the ascent and the
/// descent a single line is divided by (`single_line_extent`).
///
/// PowerPoint 16.113 for Mac stands the first column of a vertical East
/// Asian body `round(0.6 size) + round(centre * size)` points from the
/// box's right edge, `0.6 size` being half the column's 1.2 size. Measured
/// on `testing/corpus/decks/probes/vertical.pptx` (slides 34 to 37), one
/// box a size from 12 to 34 pt: the centre is 0.424 for Malgun Gothic
/// (Hangul), 0.342 for Yu Gothic (Japanese; its `OS/2` Windows extent, as
/// its `hhea` carries a line gap), 0.400 for Microsoft YaHei (Simplified
/// Chinese) and 0.410 for Microsoft JhengHei (Traditional Chinese), each
/// within 0.005 of this figure and every one of the 48 offsets fitted
/// exactly. CJK equality: the rule reads the face's tables, whatever the
/// script.
#[must_use]
pub fn upright_centre_of(face: &FontFace) -> Option<f64> {
    let (ascent, descent) = single_line_extent(face)?;
    Some((ascent - descent) / 2.0)
}

/// How far above the baseline the middle of the em box an upright East
/// Asian glyph is centred on stands, as a share of the font size: half the
/// sum of the `hhea` ascender and descender (a negative number), or of the
/// `OS/2` typographic ones where the `hhea` table states a line gap.
///
/// Measured on `testing/corpus/decks/probes/vertical.pptx` (slides 34 to
/// 37), 12 to 48 pt: Malgun Gothic, Microsoft YaHei and Microsoft JhengHei,
/// whose `hhea` line gap is zero, stand where their `hhea` extent puts
/// them; Yu Gothic, whose `hhea` gap is 1024 units, where its typographic
/// extent (0.380 of the size) does. CJK equality: the rule reads the
/// face's tables, whatever the script.
#[must_use]
pub fn upright_glyph_centre_of(face: &FontFace) -> Option<f64> {
    let upem = f64::from(face.units_per_em());
    if upem == 0.0 {
        return None;
    }
    let tables = face.face();
    let (ascent, descent) = match tables.tables().os2 {
        Some(os2) if tables.line_gap() != 0 => (
            f64::from(os2.typographic_ascender()),
            f64::from(os2.typographic_descender()),
        ),
        _ => (f64::from(tables.ascender()), f64::from(tables.descender())),
    };
    Some(f64::midpoint(ascent, descent) / upem)
}

/// Opentype-backed measurer. Holds a [`FontResolver`] and a per-call
/// fallback face.
///
/// All name resolution (direct lookup, mapping, CJK fallback) is the
/// resolver's concern; the measurer just asks
/// `resolver.resolve(name)` and arithmetic-uses the returned face.
/// When **no** face resolves for either the latin or EA font, the
/// measurer falls back to [`HeuristicTextMeasurer`] so callers always
/// get a usable width / ratio.
#[derive(Clone)]
pub struct OpentypeTextMeasurer {
    resolver: Arc<dyn FontVariantResolver + Send + Sync>,
    /// The faces a run falls back to when neither its latin nor its EA
    /// family resolves, in the order the **drawing** chain tries them.
    ///
    /// A measurement is paired to what the drawing chain ends in, so
    /// this is that chain's end and not whichever file the caller
    /// happened to list first. It is a list rather than one face for the
    /// same reason the chain end is: a face carrying Latin and a face
    /// carrying Hangul are different faces, and measuring both through
    /// the first is how a Hangul line is laid out at one width and drawn
    /// at another. [`crate::last_resort::face_for_text`] is what picks
    /// from it, the same function the resolver picks with.
    default_fonts: Vec<Arc<FontFace>>,
    /// Where a line height is read from; [`LineHeightSource::PowerPoint`]
    /// unless [`Self::with_line_height_source`] said otherwise.
    line_height_source: LineHeightSource,
    /// How far a character the face lacks steps;
    /// [`MissingGlyphAdvance::Face`] unless
    /// [`Self::with_missing_glyph`] said otherwise.
    missing_glyph: MissingGlyphAdvance,
    /// The other faces of a family that ships as several files, keyed by
    /// the family name in lower case; see [`Self::with_family_siblings`].
    siblings: Arc<BTreeMap<String, FamilySiblings>>,
    /// The names a face was registered under by [`Self::from_fonts`], in
    /// lower case; see [`Self::registers`].
    registered: Arc<BTreeSet<String>>,
    /// The fallback files a host fetched in place of a family only the
    /// machine has; see [`Self::with_handed_faces`].
    handed: Arc<Vec<HandedFace>>,
}

/// A fallback file a host fetched and handed to the measurer: the buffer
/// it was registered from and the family the page registers it under.
#[derive(Clone, Debug)]
pub struct HandedFace {
    /// The file's bytes, the same buffer the measurer's face reads.
    pub bytes: Arc<Vec<u8>>,
    /// The family the page registers the file under.
    pub family: String,
    /// Whether the family is a script fallback, which carries the
    /// characters of one script whatever family their run names.
    pub script_fallback: bool,
}

impl std::fmt::Debug for OpentypeTextMeasurer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpentypeTextMeasurer")
            .field("registered", &self.registered.len())
            .field("handed", &self.handed.len())
            .finish_non_exhaustive()
    }
}

/// One family's files in the two orders a run looks them up in: nearest
/// the regular weight first, and nearest the bold weight first.
#[derive(Clone, Default)]
struct FamilySiblings {
    regular: Vec<Arc<FontFace>>,
    bold: Vec<Arc<FontFace>>,
}

impl OpentypeTextMeasurer {
    /// The same measurer reading its line heights from `source`.
    #[must_use]
    pub fn with_line_height_source(mut self, source: LineHeightSource) -> Self {
        self.line_height_source = source;
        self
    }

    /// The same measurer stepping a missing character by
    /// `missing_glyph`, which is what the drawer it is paired to steps.
    #[must_use]
    pub fn with_missing_glyph(mut self, missing_glyph: MissingGlyphAdvance) -> Self {
        self.missing_glyph = missing_glyph;
        self
    }

    /// Builds the measurer with the standard
    /// `Mapped(CjkFallback(Buffer))` resolver chain wrapped around the
    /// supplied font map.
    ///
    /// `font_mapping` is the `FontMapping` to apply (pass
    /// [`crate::mapping::default_font_mapping`] for the standard PPTX
    /// → OSS mapping, or [`FontMapping::new`] for empty). `cjk_platform`
    /// selects the CJK fallback chain; the reference is
    /// [`CjkPlatform::MacOs`], where PowerPoint was measured.
    #[must_use]
    pub fn from_fonts(
        fonts: BTreeMap<String, FontFace>,
        default_fonts: Vec<Arc<FontFace>>,
        font_mapping: FontMapping,
        cjk_platform: CjkPlatform,
    ) -> Self {
        let mut buffer = BufferFontResolver::new();
        // The renderer's `resolve_face` draws a bold run with `"{family}
        // Bold"` when that name resolves. Register the same face as the
        // family's bold variant so the run is measured in the face it will
        // be drawn in. Without this the run is measured in the regular
        // weight, drawn wider than its measurement, and the run after it
        // starts on top of it - the collision shows at every boundary
        // between a bold span and the text around it.
        for name in fonts.keys() {
            if let Some(bold) = fonts.get(&format!("{name} Bold")) {
                buffer.insert_bold_variant(name.clone(), bold.clone());
            }
        }
        let registered = fonts.keys().map(|name| name.to_lowercase()).collect();
        for (name, face) in fonts {
            buffer.insert(name, face);
        }
        let cjk = CjkFallbackResolver::new(buffer, cjk_platform);
        let mapped = MappedFontResolver::new(cjk, font_mapping);
        Self {
            resolver: Arc::new(mapped),
            default_fonts,
            line_height_source: LineHeightSource::default(),
            missing_glyph: MissingGlyphAdvance::default(),
            siblings: Arc::new(BTreeMap::new()),
            registered: Arc::new(registered),
            handed: Arc::new(Vec::new()),
        }
    }

    /// Whether a face was registered under `name` itself, ignoring case,
    /// rather than reached through the chain: a file registered under a
    /// family its own `name` table does not give is found here and not by
    /// [`Self::resolved_family`], which reads the face's own names.
    #[must_use]
    pub fn registers(&self, name: &str) -> bool {
        self.registered.contains(&name.to_lowercase())
    }

    /// The faces this measurer's chain ends in, in the order it tries
    /// them ([`Self::with_default_fonts`]): what a run is measured in when
    /// none of its families resolves, and where a character no other face
    /// carries is looked for last. A host that draws what was measured
    /// installs those of them a run reached, under
    /// [`Self::family_written_for`]. The list names no script: the
    /// bundled Latin face and the bundled pan-CJK face (Hangul, Japanese,
    /// simplified and traditional Chinese alike) are answered the same way.
    #[must_use]
    pub fn chain_end(&self) -> &[Arc<FontFace>] {
        &self.default_fonts
    }

    /// The same measurer knowing which of its files were handed to it as
    /// fallback faces. [`Self::handed_family`] and
    /// [`Self::script_fallback_families`] read it.
    #[must_use]
    pub fn with_handed_faces(mut self, faces: impl IntoIterator<Item = HandedFace>) -> Self {
        self.handed = Arc::new(faces.into_iter().collect());
        self
    }

    /// The family of the handed fallback face a run whose families are
    /// `slots`, in the order a `font-family` chain lists them, is
    /// measured in; `None` when the first slot that resolves resolves to
    /// a face the host did not hand over as a fallback, or none does.
    ///
    /// This is the one statement of which face measured a run that both
    /// halves read: the measurer resolves each slot through
    /// [`Self::resolved_family`]'s resolver, and
    /// [`crate::build_font_family_candidates_with`] puts the answer first
    /// in the chain the SVG gives the run, so a page that has another
    /// face under an earlier name (Apple SD Gothic Neo for 맑은 고딕 on
    /// macOS) still paints in the face the line was measured in.
    #[must_use]
    pub fn handed_family(&self, slots: &[Option<&str>]) -> Option<String> {
        if self.handed.is_empty() {
            return None;
        }
        let face = slots
            .iter()
            .flatten()
            .find_map(|name| self.resolve_font(Some(name)))?;
        let data = face.shared_data();
        self.handed
            .iter()
            .find(|handed| Arc::ptr_eq(&handed.bytes, &data))
            .map(|handed| handed.family.clone())
    }

    /// The handed script fallback families, each once, in the order they
    /// were handed: a character the run's own face lacks is measured in
    /// the one that carries it, so a chain names them for the page too.
    #[must_use]
    pub fn script_fallback_families(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for handed in self.handed.iter().filter(|h| h.script_fallback) {
            if !out.contains(&handed.family) {
                out.push(handed.family.clone());
            }
        }
        out
    }

    /// The families of the faces this measurer takes a character of
    /// `text` from because the face its run was given lacks it (or the
    /// run's family resolves to no face at all), each once, in the order the measurer looks for such a character
    /// ([`crate::fallback::FallbackFaces`]); empty when every character
    /// is carried by the run's own face or nothing resolves.
    ///
    /// The question is the one the line was measured with
    /// ([`Self::faced_segments`] over the run's two families), so a
    /// `font-family` chain that names these right after the run's own
    /// face is drawn by a browser in the faces the line was measured in.
    /// Nothing here names a script: a Hangul, Japanese, simplified or
    /// traditional Chinese character the run's face lacks is answered
    /// alike (CJK equality).
    #[must_use]
    pub fn measured_fallback_families(
        &self,
        text: &str,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> Vec<String> {
        let Some(faces) = self.run_faces(text, style, font_family, font_family_ea) else {
            return Vec::new();
        };
        // A run whose own faces map every character it draws is shaped in
        // them alone (`faced_segment` falls back only where shaping in the
        // slot's face gives `.notdef`), so no face is taken from elsewhere
        // and the answer is known without shaping the run a second time.
        if faces.carry(text) {
            return Vec::new();
        }
        let options = ShapeOptions {
            missing_glyph: self.missing_glyph,
            ..ShapeOptions::default()
        };
        let segments = self.segments_in(&faces, text, style, options);
        let order = crate::fallback::FallbackFaces::from_faces(
            faces.own.clone(),
            // The run's East Asian face draws the clusters the linked faces
            // are asked for, so its letterform picks the lists.
            crate::fallback::LinkedFaces::new(
                &*self.resolver,
                crate::fallback::link_style_of(Some(&faces.ea)),
                text,
            ),
            self.resolver.declared_faces(),
            self.default_fonts.clone(),
            style,
        );
        let mut picked: Vec<(usize, Arc<FontFace>)> = Vec::new();
        for segment in &segments {
            // A piece the run's own face lacks, or one shaped in the face a
            // slot whose family resolves to nothing falls back to.
            for piece in segment
                .pieces_in_text_order()
                .filter(|p| p.fallback || !faces.is_own(p.face))
            {
                let data = piece.face.shared_data();
                let held = picked.iter().any(|(_, held)| {
                    held.face_index() == piece.face.face_index()
                        && Arc::ptr_eq(&held.shared_data(), &data)
                });
                if !held {
                    let rank = order.rank_of(piece.face).unwrap_or(usize::MAX);
                    picked.push((rank, Arc::clone(piece.face)));
                }
            }
        }
        picked.sort_by_key(|(rank, _)| *rank);
        let mut out: Vec<String> = Vec::new();
        for (_, face) in picked {
            if let Some(name) = self.family_written_for(&face)
                && !out.contains(&name)
            {
                out.push(name);
            }
        }
        out
    }

    /// The family a page registers `face` under: the family a host
    /// handed it as, else the first of its own family names a face was
    /// registered under here, else its preferred family name. A
    /// `font-family` chain names a fallback face by this, so a host
    /// installing the face registers it under this too.
    #[must_use]
    pub fn family_written_for(&self, face: &FontFace) -> Option<String> {
        let data = face.shared_data();
        if let Some(handed) = self.handed.iter().find(|h| Arc::ptr_eq(&h.bytes, &data)) {
            return Some(handed.family.clone());
        }
        let names = face.all_family_names();
        names
            .iter()
            .find(|name| self.registers(name))
            .cloned()
            .or_else(|| face.family_name())
            .or_else(|| names.into_iter().next())
    }

    /// The same measurer looking a character a run's face lacks up in
    /// the other files of the run's family first.
    ///
    /// A web page ships one family as several files, each carrying one
    /// `unicode-range` (Latin, Latin Extended, Cyrillic, Arabic, ...), and
    /// the browser draws each character from the file whose range holds
    /// it. The resolver answers a family with one face, so without this a
    /// Latin run could be measured in the family's Cyrillic file and every
    /// letter it lacks in some other family's face. `siblings` maps a
    /// family name to every face that reports it; a run naming the family
    /// looks a missing character up in them, the ones nearest the run's
    /// weight first, before any other face.
    #[must_use]
    pub fn with_family_siblings(mut self, siblings: BTreeMap<String, Vec<Arc<FontFace>>>) -> Self {
        let by_weight = |faces: &[Arc<FontFace>], target: i32| {
            let mut faces = faces.to_vec();
            faces.sort_by_key(|face| (i32::from(face.weight()) - target).abs());
            faces
        };
        self.siblings = Arc::new(
            siblings
                .into_iter()
                .map(|(name, faces)| {
                    let ordered = FamilySiblings {
                        regular: by_weight(&faces, 400),
                        bold: by_weight(&faces, 700),
                    };
                    (name.to_lowercase(), ordered)
                })
                .collect(),
        );
        self
    }

    /// The other faces of `family`'s files, nearest `style`'s weight
    /// first; empty for a family that ships as one file.
    fn family_siblings(&self, family: Option<&str>, style: FontStyle) -> &[Arc<FontFace>] {
        match family.and_then(|name| self.siblings.get(&name.to_lowercase())) {
            Some(faces) if style.bold => &faces.bold,
            Some(faces) => &faces.regular,
            None => &[],
        }
    }

    /// The same measurer ending its chain in `faces`: what a run whose
    /// own family the resolver does not answer for is measured in.
    ///
    /// [`font_set_measurer`](crate::font_set_measurer) builds a measurer
    /// that ends in nothing, so a family missing from its set measures
    /// by ratio. A caller that draws what it measures needs the other
    /// behaviour: the render chain ends in
    /// [`AppFonts::last_resort_faces`](crate::AppFonts::last_resort_faces)
    /// ([`LastResortResolver`](crate::LastResortResolver) wraps every
    /// renderer chain), so a measurer ending in nothing measures a
    /// missing family by ratio while the page draws it in a real face,
    /// and the boxes come out the wrong size. Passing the same faces
    /// here is what makes the two agree.
    #[must_use]
    pub fn with_default_fonts(mut self, faces: Vec<Arc<FontFace>>) -> Self {
        self.default_fonts = faces;
        self
    }

    /// Builds the measurer with a caller-supplied resolver. Use this
    /// when you want a custom chain (e.g. inserting a system-font
    /// scanner between Buffer and the pan-CJK alias resolver).
    #[must_use]
    pub fn with_resolver(
        resolver: impl FontVariantResolver + Send + Sync + 'static,
        default_fonts: Vec<Arc<FontFace>>,
    ) -> Self {
        Self {
            resolver: Arc::new(resolver),
            default_fonts,
            line_height_source: LineHeightSource::default(),
            missing_glyph: MissingGlyphAdvance::default(),
            siblings: Arc::new(BTreeMap::new()),
            registered: Arc::new(BTreeSet::new()),
            handed: Arc::new(Vec::new()),
        }
    }

    /// The family of the face `name` measures with: `name` itself when a
    /// face of that family is registered, the family of the face the
    /// resolver chain falls back to otherwise, `None` when nothing
    /// resolves and the heuristic measures.
    #[must_use]
    pub fn resolved_family(&self, name: &str) -> Option<String> {
        let face = self.resolve_font(Some(name))?;
        let names = face.all_family_names();
        if names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
            return Some(name.to_string());
        }
        face.family_name().or_else(|| names.into_iter().next())
    }

    fn resolve_font(&self, name: Option<&str>) -> Option<Arc<FontFace>> {
        let name = name?;
        if name.is_empty() {
            return None;
        }
        self.resolver.resolve(name)
    }

    /// The face a run is measured in: its own latin face, then its EA
    /// face, then the chain end.
    ///
    /// `text` is what the chain end is picked for. `None` means the
    /// caller has no text to pick on, which is the case for a ratio
    /// asked about a family rather than about a string; the first face
    /// of the list answers then, exactly as the single slot did before
    /// the list had a second entry.
    fn fallback_face<'a>(
        &'a self,
        latin: Option<&'a Arc<FontFace>>,
        ea: Option<&'a Arc<FontFace>>,
        text: Option<&str>,
    ) -> Option<&'a FontFace> {
        latin
            .map(AsRef::as_ref)
            .or(ea.map(AsRef::as_ref))
            .or_else(|| {
                match text {
                    Some(text) => crate::last_resort::face_for_text(&self.default_fonts, text),
                    None => self.default_fonts.first(),
                }
                .map(AsRef::as_ref)
            })
    }
}

/// The faces a run is measured in by [`OpentypeTextMeasurer`]: its own
/// Latin and East Asian faces where they resolve, and the face each of
/// the two slots falls back to where one does not.
struct RunFaces {
    latin: Arc<FontFace>,
    ea: Arc<FontFace>,
    /// The run's own resolved faces, the first slots a character either
    /// of the two lacks is looked for in.
    own: Vec<Arc<FontFace>>,
}

impl RunFaces {
    /// The face a character is shaped in first: the East Asian slot's for
    /// an East Asian character (`is_ea`), the Latin slot's otherwise.
    fn slot(&self, is_ea: bool) -> &Arc<FontFace> {
        if is_ea { &self.ea } else { &self.latin }
    }

    /// Whether `face` is one of the run's own faces, by file and face
    /// index whatever axes it was pinned to.
    fn is_own(&self, face: &FontFace) -> bool {
        let data = face.shared_data();
        self.own.iter().any(|own| {
            own.face_index() == face.face_index() && Arc::ptr_eq(&own.shared_data(), &data)
        })
    }

    /// Whether every character of `text` is shaped in one of the run's
    /// own faces: its slot face is the run's own and maps it to a glyph.
    /// A control character is drawn by no face and is skipped.
    fn carry(&self, text: &str) -> bool {
        text.chars().filter(|ch| !ch.is_control()).all(|ch| {
            let face = self.slot(text_measure::is_cjk_codepoint(ch as u32));
            self.is_own(face) && face.glyph_index(ch).is_some_and(|glyph| glyph.0 != 0)
        })
    }
}

impl OpentypeTextMeasurer {
    /// The faces a run naming `font_family` and `font_family_ea` is
    /// measured in, styled; `None` when nothing resolves and the chain
    /// ends in nothing, which is the heuristic's case.
    fn run_faces(
        &self,
        text: &str,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> Option<RunFaces> {
        // When a bold variant face is registered, use it directly for
        // the run; `resolve_variant` answers `None` when no variant is
        // registered and the regular face measures.
        let styled = |family: Option<&str>| {
            if style.bold {
                family
                    .and_then(|n| self.resolver.resolve_variant(n, style))
                    .or_else(|| self.resolve_font(family))
            } else {
                self.resolve_font(family)
            }
        };
        // Variable-font axis selection (KDD-13): a variable face is
        // pinned to the run's weight and slant so its advances are the
        // instance's. A static face comes back unchanged.
        let latin_face = apply_style_variations(styled(font_family), style);
        let ea_face = apply_style_variations(styled(font_family_ea), style);
        let fallback = self
            .fallback_face(latin_face.as_ref(), ea_face.as_ref(), Some(text))
            .map(|face| Arc::new(face.clone()))?;
        let latin = latin_face.clone().unwrap_or_else(|| Arc::clone(&fallback));
        let ea = ea_face.clone().unwrap_or(fallback);
        Some(RunFaces {
            latin,
            ea,
            own: latin_face
                .into_iter()
                .chain(self.family_siblings(font_family, style).iter().cloned())
                .chain(ea_face)
                .chain(self.family_siblings(font_family_ea, style).iter().cloned())
                .collect(),
        })
    }

    /// `text` as the segments it is measured in: a segment per script
    /// part and, inside a part, per stretch of East Asian or other
    /// characters, each shaped in its slot's face with a character that
    /// face lacks in the face that carries it
    /// ([`crate::fallback::faced_segment`]). `None` when no face
    /// resolves.
    ///
    /// Shaped rather than read off `hmtx`, because the drawer shapes: a
    /// kerned pair or a ligature is measured at the width it is drawn at.
    #[must_use]
    pub fn faced_segments(
        &self,
        text: &str,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
        options: ShapeOptions,
    ) -> Option<Vec<crate::fallback::FacedSegment>> {
        let faces = self.run_faces(text, style, font_family, font_family_ea)?;
        Some(self.segments_in(&faces, text, style, options))
    }

    /// [`Self::faced_segments`] in faces already resolved for the run.
    fn segments_in(
        &self,
        faces: &RunFaces,
        text: &str,
        style: FontStyle,
        options: ShapeOptions,
    ) -> Vec<crate::fallback::FacedSegment> {
        let fallbacks = || {
            crate::fallback::FallbackFaces::from_faces(
                faces.own.clone(),
                // The run's East Asian face draws the clusters the linked
                // faces are asked for, so its letterform picks the lists.
                crate::fallback::LinkedFaces::new(
                    &*self.resolver,
                    crate::fallback::link_style_of(Some(&faces.ea)),
                    text,
                ),
                self.resolver.declared_faces(),
                self.default_fonts.clone(),
                style,
            )
        };
        let mut out = Vec::new();
        for part in text_measure::split_by_script(text) {
            let mut stretch = String::new();
            let mut stretch_is_ea: Option<bool> = None;
            let mut flush = |stretch: &mut String, is_ea: bool| {
                if stretch.is_empty() {
                    return;
                }
                let face = faces.slot(is_ea);
                out.push(crate::fallback::faced_segment(
                    face, stretch, options, fallbacks,
                ));
                stretch.clear();
            };
            for ch in part.text.chars() {
                let is_ea = text_measure::is_cjk_codepoint(ch as u32);
                if stretch_is_ea.is_some_and(|held| held != is_ea) {
                    flush(&mut stretch, !is_ea);
                }
                stretch_is_ea = Some(is_ea);
                stretch.push(ch);
            }
            if let Some(is_ea) = stretch_is_ea {
                flush(&mut stretch, is_ea);
            }
        }
        out
    }

    /// The characters of `text` no face this measurer reaches carries:
    /// neither the run's own faces, nor a face the set declares, nor the
    /// chain's end. Each draws the run's face's `.notdef`. Empty when
    /// every character is carried or no face resolves at all.
    #[must_use]
    pub fn uncovered_clusters(
        &self,
        text: &str,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> Vec<String> {
        let options = ShapeOptions {
            missing_glyph: self.missing_glyph,
            ..ShapeOptions::default()
        };
        self.faced_segments(text, style, font_family, font_family_ea, options)
            .unwrap_or_default()
            .iter()
            .flat_map(|segment| segment.uncovered().map(str::to_owned).collect::<Vec<_>>())
            .collect()
    }

    /// The width of `text` shaped with `options`, or the heuristic's when
    /// no face resolves.
    fn shaped_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
        options: ShapeOptions,
    ) -> f64 {
        match self.faced_segments(text, style, font_family, font_family_ea, options) {
            Some(segments) => segments
                .iter()
                .map(|segment| segment.advance_px(font_size_pt))
                .sum(),
            // Nothing resolves: the heuristic answers, so a caller still
            // gets a usable number.
            None => HeuristicTextMeasurer.measure_text_width(
                text,
                font_size_pt,
                style,
                font_family,
                font_family_ea,
            ),
        }
    }

    /// The shaping options a run with `props` is measured with: the
    /// deck's kerning, as the drawer kerns it, and this measurer's
    /// missing-glyph advance.
    fn options_for(&self, props: &RunProperties, font_size_pt: f64) -> ShapeOptions {
        ShapeOptions::for_run_with(props, font_size_pt, KernThreshold::Deck, self.missing_glyph)
    }
}

impl TextMeasurer for OpentypeTextMeasurer {
    /// A run named by its two families alone, which carries no kerning
    /// request, so it is shaped unkerned.
    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        let options = ShapeOptions {
            missing_glyph: self.missing_glyph,
            ..ShapeOptions::default()
        };
        self.shaped_width(
            text,
            font_size_pt,
            style,
            font_family,
            font_family_ea,
            options,
        )
    }

    /// Kerned where the run asks for it, as the drawer kerns it.
    fn measure_run_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        _chain: Option<&str>,
    ) -> f64 {
        self.shaped_width(
            text,
            font_size_pt,
            style,
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
            self.options_for(props, font_size_pt),
        )
    }

    fn measure_run_advances(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> Vec<f64> {
        match self.faced_segments(
            text,
            style,
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
            self.options_for(props, font_size_pt),
        ) {
            Some(segments) => crate::fallback::character_advances(&segments, font_size_pt),
            None => per_character_advances(self, text, font_size_pt, style, props, chain),
        }
    }

    fn measure_run_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        match self.faced_segments(
            text,
            style,
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
            self.options_for(props, font_size_pt),
        ) {
            Some(segments) => RunGlyphs {
                advances: crate::fallback::character_advances(&segments, font_size_pt),
                glyphs: crate::fallback::character_glyphs(&segments, font_size_pt),
            },
            None => RunGlyphs {
                advances: per_character_advances(self, text, font_size_pt, style, props, chain),
                glyphs: vec![None; text.chars().count()],
            },
        }
    }

    fn get_line_height_ratio(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        if self.line_height_source == LineHeightSource::Table {
            return text_measure::get_line_height_ratio(font_family, font_family_ea);
        }
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        // Nothing resolves: the fallback metrics table answers, as it
        // answers the widths of the same family, so one family is
        // measured by one set of metrics.
        let Some(face) = self.fallback_face(latin.as_ref(), ea.as_ref(), None) else {
            return text_measure::get_line_height_ratio(font_family, font_family_ea);
        };
        face_line_height_ratio(face, self.line_height_source).unwrap_or(DEFAULT_LINE_HEIGHT_RATIO)
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        let Some(face) = self.fallback_face(latin.as_ref(), ea.as_ref(), None) else {
            return DEFAULT_ASCENDER_RATIO;
        };
        face_ascender_ratio(face, self.line_height_source).unwrap_or(DEFAULT_ASCENDER_RATIO)
    }

    fn stacked_cell(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> StackedCell {
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        self.fallback_face(latin.as_ref(), ea.as_ref(), None)
            .and_then(stacked_cell_of)
            .unwrap_or_else(|| {
                StackedCell::of_extent(
                    text_measure::get_line_height_ratio(font_family, font_family_ea),
                    0.0,
                )
            })
    }

    fn kumimoji_row(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        self.fallback_face(latin.as_ref(), ea.as_ref(), None)
            .and_then(kumimoji_row_of)
            .unwrap_or_else(|| {
                crate::line_metrics::SINGLE_LINE_PITCH_EM
                    * text_measure::get_ascender_ratio(font_family, font_family_ea)
            })
    }

    fn upright_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        self.fallback_face(latin.as_ref(), ea.as_ref(), None)
            .and_then(upright_centre_of)
            .unwrap_or_else(|| {
                let line = crate::line_metrics::SINGLE_LINE_PITCH_EM;
                let ascent = text_measure::get_ascender_ratio(font_family, font_family_ea);
                (ascent - (line - ascent)) / 2.0
            })
    }

    fn upright_glyph_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        self.fallback_face(latin.as_ref(), ea.as_ref(), None)
            .and_then(upright_glyph_centre_of)
            .unwrap_or_else(|| self.upright_centre(font_family, font_family_ea))
    }

    fn decoration_metrics(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> crate::decoration::DecorationMetrics {
        let latin = self.resolve_font(font_family);
        let ea = self.resolve_font(font_family_ea);
        self.fallback_face(latin.as_ref(), ea.as_ref(), None)
            .map_or(crate::decoration::DecorationMetrics::FALLBACK, |face| {
                crate::decoration::DecorationMetrics::of_face(face)
            })
    }
}

/// A measurer that sizes a run in the face the renderer will draw it in.
///
/// It holds the renderer's own resolver, the end of the chain that path
/// mode draws through, and for every segment of a run it builds the
/// same candidate list ([`crate::candidates::build_font_family_candidates`])
/// and walks it with the same function
/// ([`crate::candidates::resolve_run_face`]). The width is then the sum
/// of that face's advances, a missing glyph stepping by that face's own
/// `.notdef` advance, exactly as [`crate::text_path`] steps when it
/// draws. Nothing is measured in a face nobody draws, because no other
/// face is ever asked.
///
/// [`TextMeasurer::measure_text_width`], which names two families and
/// no run, cannot know the symbol family, the language or the theme
/// entry a run reaches, so it measures the text as one segment through
/// the same walk with a run carrying only those two names.
pub struct PairedTextMeasurer<'a> {
    resolver: &'a dyn FontResolver,
    script_fonts: &'a ScriptFontContext,
    /// What the chain is built with; the default order unless
    /// [`Self::with_chain_order`] said otherwise.
    chain: FontChain<'a>,
    /// Where a line height is read from; [`LineHeightSource::PowerPoint`]
    /// unless [`Self::with_line_height_source`] said otherwise.
    line_height_source: LineHeightSource,
}

impl<'a> PairedTextMeasurer<'a> {
    /// Pairs the measurer to `resolver`, which is the resolver the
    /// renderer draws through, and to the deck's theme script fonts.
    #[must_use]
    pub fn new(
        resolver: &'a dyn FontResolver,
        script_fonts: &'a ScriptFontContext,
        mapping: &'a FontMapping,
        cjk_platform: CjkPlatform,
    ) -> Self {
        Self {
            resolver,
            script_fonts,
            chain: FontChain::new(mapping, cjk_platform),
            line_height_source: LineHeightSource::default(),
        }
    }

    /// The same measurer walking its chain in `order`, which is the
    /// order the renderer it is paired to walks.
    #[must_use]
    pub fn with_chain_order(mut self, order: &'a ChainOrder) -> Self {
        self.chain = self.chain.with_order(order);
        self
    }

    /// The same measurer with the chain's missing-glyph advance and
    /// kerning threshold, which are the drawer's.
    #[must_use]
    pub fn with_shaping(
        mut self,
        missing_glyph: MissingGlyphAdvance,
        kern_threshold: KernThreshold,
    ) -> Self {
        self.chain = self
            .chain
            .with_missing_glyph(missing_glyph)
            .with_kern_threshold(kern_threshold);
        self
    }

    /// The same measurer reading its line heights from `source`.
    #[must_use]
    pub fn with_line_height_source(mut self, source: LineHeightSource) -> Self {
        self.line_height_source = source;
        self
    }

    /// The face the renderer draws `segment` of a run with `props` in.
    fn face_for(
        &self,
        segment: &str,
        script: text_measure::Script,
        props: &RunProperties,
        theme_fallback: Option<&str>,
    ) -> Option<Arc<FontFace>> {
        let slots = crate::candidates::script_font_slots(script, segment, props, theme_fallback);
        let candidates = crate::candidates::build_font_family_candidates_with(
            &slots,
            self.chain,
            self.script_fonts,
        );
        crate::candidates::resolve_run_face(
            self.resolver,
            props,
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
            theme_fallback,
            &candidates,
            segment,
        )
        .0
    }

    /// Every script part of `text` as the segment it is drawn as, beside
    /// its character count: the face the renderer draws the part in,
    /// with a cluster that face lacks in the face that carries it, through
    /// the call the drawer makes. `None` for a part the resolver finds no
    /// face for, which draws nothing.
    fn faced_parts(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
    ) -> Vec<(usize, Option<crate::fallback::FacedSegment>)> {
        // The renderer decides the theme entry once per run, from the
        // whole run's text, and the faces once per script segment.
        let theme_fallback = self.script_fonts.fallback_for_run(
            text,
            props.lang.as_deref(),
            props.alt_lang.as_deref(),
        );
        let styled = RunProperties {
            bold: Some(style.bold || props.bold.unwrap_or(false)),
            italic: Some(style.italic || props.italic.unwrap_or(false)),
            ..props.clone()
        };
        let options = ShapeOptions::for_run_with(
            props,
            font_size_pt,
            self.chain.kern_threshold,
            self.chain.missing_glyph,
        );
        text_measure::split_by_script(text)
            .into_iter()
            .map(|part| {
                // The face comes back styled already: a bold or italic
                // face where one is supplied, a variable face with its
                // axes pinned, the same answer the drawer takes.
                let segment = self
                    .face_for(&part.text, part.script, &styled, theme_fallback)
                    .map(|face| {
                        crate::fallback::faced_run_segment(
                            self.resolver,
                            &face,
                            &styled,
                            part.script,
                            &part.text,
                            self.script_fonts,
                            theme_fallback,
                            options,
                        )
                    });
                (part.text.chars().count(), segment)
            })
            .collect()
    }

    /// A run naming only `font_family` and `font_family_ea`, for the
    /// trait methods that carry no run.
    fn run_of(font_family: Option<&str>, font_family_ea: Option<&str>) -> RunProperties {
        RunProperties {
            font_family: font_family.map(str::to_owned),
            font_family_ea: font_family_ea.map(str::to_owned),
            ..RunProperties::default()
        }
    }

    /// The face a run's first segment draws in, for the line metrics.
    fn first_face(&self, props: &RunProperties, text: &str) -> Option<Arc<FontFace>> {
        let theme_fallback = self.script_fonts.fallback_for_run(
            text,
            props.lang.as_deref(),
            props.alt_lang.as_deref(),
        );
        let part = text_measure::split_by_script(text).into_iter().next();
        let script = part
            .as_ref()
            .map_or(text_measure::Script::Latin, |p| p.script);
        self.face_for(text, script, props, theme_fallback)
    }
}

impl TextMeasurer for PairedTextMeasurer<'_> {
    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        let props = RunProperties {
            bold: Some(style.bold),
            italic: Some(style.italic),
            ..Self::run_of(font_family, font_family_ea)
        };
        self.measure_run_width(text, font_size_pt, style, &props, None)
    }

    fn measure_run_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        _chain: Option<&str>,
    ) -> f64 {
        self.faced_parts(text, font_size_pt, style, props)
            .iter()
            .filter_map(|(_, segment)| segment.as_ref())
            .map(|segment| segment.advance_px(font_size_pt))
            .sum()
    }

    fn measure_run_advances(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        _chain: Option<&str>,
    ) -> Vec<f64> {
        let mut out = Vec::new();
        for (characters, segment) in self.faced_parts(text, font_size_pt, style, props) {
            match segment {
                Some(segment) => out.extend(crate::fallback::character_advances(
                    std::slice::from_ref(&segment),
                    font_size_pt,
                )),
                // A part nothing draws advances nothing.
                None => out.extend(std::iter::repeat_n(0.0, characters)),
            }
        }
        out
    }

    fn measure_run_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        _chain: Option<&str>,
    ) -> RunGlyphs {
        let mut out = RunGlyphs::default();
        for (characters, segment) in self.faced_parts(text, font_size_pt, style, props) {
            match segment {
                Some(segment) => {
                    let segments = std::slice::from_ref(&segment);
                    out.advances
                        .extend(crate::fallback::character_advances(segments, font_size_pt));
                    out.glyphs
                        .extend(crate::fallback::character_glyphs(segments, font_size_pt));
                }
                // A part nothing draws advances nothing and has no glyph.
                None => {
                    out.advances.extend(std::iter::repeat_n(0.0, characters));
                    out.glyphs.extend(std::iter::repeat_n(None, characters));
                }
            }
        }
        out
    }

    fn measure_upright_advance(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        _chain: Option<&str>,
    ) -> f64 {
        let theme_fallback = self.script_fonts.fallback_for_run(
            text,
            props.lang.as_deref(),
            props.alt_lang.as_deref(),
        );
        let styled = RunProperties {
            bold: Some(style.bold || props.bold.unwrap_or(false)),
            italic: Some(style.italic || props.italic.unwrap_or(false)),
            ..props.clone()
        };
        let mut total = 0.0;
        for part in text_measure::split_by_script(text) {
            let Some(face) = self.face_for(&part.text, part.script, &styled, theme_fallback) else {
                continue;
            };
            // Character by character, as the drawer stands them: each
            // is its own cell, and no form spans two. A character the
            // face lacks stands in the face that carries it.
            for ch in part.text.chars() {
                let mut buf = [0_u8; 4];
                total += crate::fallback::faced_run_segment(
                    self.resolver,
                    &face,
                    &styled,
                    part.script,
                    ch.encode_utf8(&mut buf),
                    self.script_fonts,
                    theme_fallback,
                    ShapeOptions::upright(),
                )
                .upright_advance_px(font_size_pt);
            }
        }
        total
    }

    fn measure_upright_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        _chain: Option<&str>,
    ) -> RunGlyphs {
        let theme_fallback = self.script_fonts.fallback_for_run(
            text,
            props.lang.as_deref(),
            props.alt_lang.as_deref(),
        );
        let styled = RunProperties {
            bold: Some(style.bold || props.bold.unwrap_or(false)),
            italic: Some(style.italic || props.italic.unwrap_or(false)),
            ..props.clone()
        };
        let mut out = RunGlyphs::default();
        for part in text_measure::split_by_script(text) {
            let face = self.face_for(&part.text, part.script, &styled, theme_fallback);
            for ch in part.text.chars() {
                let Some(face) = face.as_ref() else {
                    out.advances.push(0.0);
                    out.glyphs.push(None);
                    continue;
                };
                // Each character its own cell, shaped upright in the face
                // that carries it, as the upright advance is measured.
                let mut buf = [0_u8; 4];
                let segment = crate::fallback::faced_run_segment(
                    self.resolver,
                    face,
                    &styled,
                    part.script,
                    ch.encode_utf8(&mut buf),
                    self.script_fonts,
                    theme_fallback,
                    ShapeOptions::upright(),
                );
                out.advances.push(segment.upright_advance_px(font_size_pt));
                out.glyphs.push(
                    crate::fallback::character_glyphs(std::slice::from_ref(&segment), font_size_pt)
                        .into_iter()
                        .next()
                        .flatten(),
                );
            }
        }
        out
    }

    fn get_line_height_ratio(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        if self.line_height_source == LineHeightSource::Table {
            return text_measure::get_line_height_ratio(font_family, font_family_ea);
        }
        let props = Self::run_of(font_family, font_family_ea);
        let Some(face) = self.first_face(&props, "") else {
            return DEFAULT_LINE_HEIGHT_RATIO;
        };
        face_line_height_ratio(&face, self.line_height_source).unwrap_or(DEFAULT_LINE_HEIGHT_RATIO)
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let props = Self::run_of(font_family, font_family_ea);
        let Some(face) = self.first_face(&props, "") else {
            return DEFAULT_ASCENDER_RATIO;
        };
        face_ascender_ratio(&face, self.line_height_source).unwrap_or(DEFAULT_ASCENDER_RATIO)
    }

    fn stacked_cell(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> StackedCell {
        let props = Self::run_of(font_family, font_family_ea);
        self.first_face(&props, "")
            .and_then(|face| stacked_cell_of(&face))
            .unwrap_or_else(|| StackedCell::of_extent(DEFAULT_LINE_HEIGHT_RATIO, 0.0))
    }

    fn kumimoji_row(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let props = Self::run_of(font_family, font_family_ea);
        self.first_face(&props, "")
            .and_then(|face| kumimoji_row_of(&face))
            .unwrap_or(crate::line_metrics::SINGLE_LINE_PITCH_EM * DEFAULT_ASCENDER_RATIO)
    }

    fn upright_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let props = Self::run_of(font_family, font_family_ea);
        self.first_face(&props, "")
            .and_then(|face| upright_centre_of(&face))
            .unwrap_or_else(|| {
                let line = crate::line_metrics::SINGLE_LINE_PITCH_EM;
                (DEFAULT_ASCENDER_RATIO - (line - DEFAULT_ASCENDER_RATIO)) / 2.0
            })
    }

    fn upright_glyph_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        let props = Self::run_of(font_family, font_family_ea);
        self.first_face(&props, "")
            .and_then(|face| upright_glyph_centre_of(&face))
            .unwrap_or_else(|| self.upright_centre(font_family, font_family_ea))
    }

    fn decoration_metrics(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> crate::decoration::DecorationMetrics {
        let props = Self::run_of(font_family, font_family_ea);
        self.first_face(&props, "")
            .map_or(crate::decoration::DecorationMetrics::FALLBACK, |face| {
                crate::decoration::DecorationMetrics::of_face(&face)
            })
    }

    fn drawn_decoration_metrics(
        &self,
        text: &str,
        props: &RunProperties,
    ) -> Vec<crate::decoration::DecorationMetrics> {
        // The face choice does not depend on the size; any size shapes.
        let size_pt = props.font_size.map_or(18.0, Pt::raw);
        let style = FontStyle::default();
        let parts = self.faced_parts(text, size_pt, style, props);
        drawn_faces_metrics(parts.iter().filter_map(|(_, segment)| segment.as_ref()))
            .unwrap_or_else(|| {
                vec![self.decoration_metrics(
                    props.font_family.as_deref(),
                    props.font_family_ea.as_deref(),
                )]
            })
    }
}

/// A piece of a `kumimoji` run in an upright body: a run of ASCII digits,
/// which stand upright two to a row, or other text, which turns with the
/// line as in any vertical body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KumimojiPiece<'a> {
    /// ASCII digits, paired from the first.
    Digits(&'a str),
    /// Anything else, turned with the line.
    Turned(&'a str),
}

/// `text` cut into its digit runs and the text between them.
///
/// PowerPoint draws a `kumimoji="1"` run in an `eaVert` body with its
/// digits upright and set across the column two to a row, paired from
/// the start of each digit run (`1`, `12`, `12|3`, `12|34|5`), and its
/// Latin letters turned as ordinary Latin; the same in Japanese, Korean
/// and both Chinese faces (T2's `kerning` probe, slides 5 and 6).
#[must_use]
pub fn kumimoji_pieces(text: &str) -> Vec<KumimojiPiece<'_>> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut digits = None;
    for (at, ch) in text.char_indices() {
        let is_digit = ch.is_ascii_digit();
        if digits != Some(is_digit) {
            if at > start {
                out.push(piece(&text[start..at], digits == Some(true)));
            }
            start = at;
            digits = Some(is_digit);
        }
    }
    if start < text.len() {
        out.push(piece(&text[start..], digits == Some(true)));
    }
    out
}

fn piece(text: &str, digits: bool) -> KumimojiPiece<'_> {
    if digits {
        KumimojiPiece::Digits(text)
    } else {
        KumimojiPiece::Turned(text)
    }
}

/// How many rows a run of `digits` takes, two digits to a row.
#[must_use]
pub fn kumimoji_rows(digits: &str) -> f64 {
    digits.chars().count().div_ceil(2) as f64
}

/// How far one row of upright digits steps down the column, in px: the
/// face's row ([`TextMeasurer::kumimoji_row`]) at the run's size.
#[must_use]
pub fn kumimoji_row_px(
    measurer: &dyn TextMeasurer,
    font_size_pt: f64,
    props: &RunProperties,
) -> f64 {
    font_size_pt
        * (96.0 / 72.0)
        * measurer.kumimoji_row(
            props
                .font_family_ea
                .as_deref()
                .or(props.font_family.as_deref()),
            props.font_family_ea.as_deref(),
        )
}

/// A measurer for a body whose East Asian characters stand upright
/// (`vert="eaVert"`): an East Asian part of a run is as long as its
/// characters' vertical advances, and every other part keeps its width,
/// because the drawer turns those parts with the line and steps them by
/// their widths. Everything else is the inner measurer's answer.
///
/// The wrap and the alignment ask this for a line's length so the line
/// they lay out is the line the drawer draws; a measurer stepping a
/// Hangul column by the syllables' widths lays it out 8 % shorter than
/// it is drawn, and the last syllable of every full line lands past the
/// box.
pub struct UprightMeasurer<'a> {
    inner: &'a dyn TextMeasurer,
}

/// The pitch of a vertical body's columns, as a factor of the font
/// size: a single-spaced line's, whatever the face.
///
/// A face's own vertical metrics (`vhea`, one em for a CJK face) are
/// not what PowerPoint draws: it pitches a vertical column as it pitches
/// a horizontal line. Measured in PowerPoint 16 for Mac on the corpus's
/// vertical-vert and vertical-vert270 decks, Malgun Gothic, Yu Gothic,
/// Microsoft YaHei and Microsoft JhengHei alike (CJK equality): an 18 pt
/// column follows a 24 pt one by 22 pt and the next 18 pt one by 22 pt,
/// the steps the horizontal line boxes take.
pub const VERTICAL_COLUMN_PITCH: f64 = 1.2;

/// A measurer for a body standing its text up (`vert`, `vert270`,
/// `eaVert`): the line height it answers is the column pitch
/// [`VERTICAL_COLUMN_PITCH`], and its ascender ratio and widths are the
/// inner measurer's, so the first column's baseline lies where the
/// first baseline of the same text laid out horizontally would.
///
/// Measured in PowerPoint 16 for Mac on the corpus's vertical-vert deck:
/// 24 pt titles in Malgun Gothic, Yu Gothic, Microsoft YaHei and
/// Microsoft JhengHei put their baselines 24, 22, 23 and 23 pt inside
/// the inset, what a horizontal line's Windows-metrics ascender ratio
/// gives on whole points; an em box set against the column's edge put
/// them 4 to 7 pt nearer that edge. The horizontal rule holds for all
/// four CJK scripts alike (CJK equality).
pub struct ColumnMeasurer<'a> {
    inner: &'a dyn TextMeasurer,
}

impl<'a> ColumnMeasurer<'a> {
    /// Lay `inner`'s lines out as the columns of a vertical body.
    #[must_use]
    pub fn new(inner: &'a dyn TextMeasurer) -> Self {
        Self { inner }
    }
}

impl TextMeasurer for ColumnMeasurer<'_> {
    fn measures_by_ratio(&self) -> bool {
        self.inner.measures_by_ratio()
    }

    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        self.inner
            .measure_text_width(text, font_size_pt, style, font_family, font_family_ea)
    }

    fn measure_run_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        self.inner
            .measure_run_width(text, font_size_pt, style, props, chain)
    }

    fn measure_run_advances(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> Vec<f64> {
        self.inner
            .measure_run_advances(text, font_size_pt, style, props, chain)
    }

    fn measure_run_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        self.inner
            .measure_run_glyphs(text, font_size_pt, style, props, chain)
    }

    fn measure_upright_advance(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        self.inner
            .measure_upright_advance(text, font_size_pt, style, props, chain)
    }

    fn measure_upright_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        self.inner
            .measure_upright_glyphs(text, font_size_pt, style, props, chain)
    }

    fn get_line_height_ratio(
        &self,
        _font_family: Option<&str>,
        _font_family_ea: Option<&str>,
    ) -> f64 {
        VERTICAL_COLUMN_PITCH
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.get_ascender_ratio(font_family, font_family_ea)
    }

    fn stacked_cell(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> StackedCell {
        self.inner.stacked_cell(font_family, font_family_ea)
    }

    fn kumimoji_row(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.kumimoji_row(font_family, font_family_ea)
    }

    fn upright_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.upright_centre(font_family, font_family_ea)
    }

    fn upright_glyph_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.upright_glyph_centre(font_family, font_family_ea)
    }

    fn drawn_ascender_ratio(&self, text: &str, props: &RunProperties) -> f64 {
        self.inner.drawn_ascender_ratio(text, props)
    }

    fn decoration_metrics(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> crate::decoration::DecorationMetrics {
        self.inner.decoration_metrics(font_family, font_family_ea)
    }

    fn drawn_decoration_metrics(
        &self,
        text: &str,
        props: &RunProperties,
    ) -> Vec<crate::decoration::DecorationMetrics> {
        self.inner.drawn_decoration_metrics(text, props)
    }

    fn atomic_run_box(&self, props: &RunProperties, font_size_pt: f64) -> Option<AtomicRunBox> {
        self.inner.atomic_run_box(props, font_size_pt)
    }
}

impl<'a> UprightMeasurer<'a> {
    /// Stand the East Asian parts of what `inner` measures upright.
    #[must_use]
    pub fn new(inner: &'a dyn TextMeasurer) -> Self {
        Self { inner }
    }

    /// The glyphs of a `kumimoji` run's digits, two to a row: each row's
    /// length down the column on its first digit and nothing on its second,
    /// and each digit's glyphs as the row sets them across, unturned
    /// (`kumimoji` off).
    fn kumimoji_glyphs(
        &self,
        digits: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
    ) -> RunGlyphs {
        let flat = RunProperties {
            kumimoji: None,
            ..props.clone()
        };
        let row = kumimoji_row_px(self.inner, font_size_pt, props);
        let chars: Vec<char> = digits.chars().collect();
        let mut out = RunGlyphs::default();
        for pair in chars.chunks(2) {
            let text: String = pair.iter().collect();
            let across = self
                .inner
                .measure_run_glyphs(&text, font_size_pt, style, &flat, None);
            for (index, glyphs) in across.glyphs.into_iter().enumerate() {
                out.advances.push(if index == 0 { row } else { 0.0 });
                out.glyphs.push(glyphs);
            }
        }
        out
    }
}

impl TextMeasurer for UprightMeasurer<'_> {
    fn measures_by_ratio(&self) -> bool {
        self.inner.measures_by_ratio()
    }

    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        let props = RunProperties {
            font_family: font_family.map(str::to_owned),
            font_family_ea: font_family_ea.map(str::to_owned),
            ..RunProperties::default()
        };
        self.measure_run_width(text, font_size_pt, style, &props, None)
    }

    fn measure_run_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        text_measure::split_by_script(text)
            .iter()
            .map(|part| {
                if part.script.is_ea() {
                    self.inner.measure_upright_advance(
                        &part.text,
                        font_size_pt,
                        style,
                        props,
                        chain,
                    )
                } else if props.kumimoji == Some(true) {
                    kumimoji_pieces(&part.text)
                        .iter()
                        .map(|piece| match piece {
                            KumimojiPiece::Digits(digits) => {
                                kumimoji_rows(digits)
                                    * kumimoji_row_px(self.inner, font_size_pt, props)
                            }
                            KumimojiPiece::Turned(text) => self.inner.measure_run_width(
                                text,
                                font_size_pt,
                                style,
                                props,
                                chain,
                            ),
                        })
                        .sum()
                } else {
                    self.inner
                        .measure_run_width(&part.text, font_size_pt, style, props, chain)
                }
            })
            .sum()
    }

    fn measure_run_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        // Part by part, as `measure_run_width` measures them: an East Asian
        // part stands upright, a `kumimoji` run's digits two to a row, every
        // other part turned with the line.
        let mut out = RunGlyphs::default();
        let mut extend = |glyphs: RunGlyphs| {
            out.advances.extend(glyphs.advances);
            out.glyphs.extend(glyphs.glyphs);
        };
        for part in text_measure::split_by_script(text) {
            if part.script.is_ea() {
                extend(self.inner.measure_upright_glyphs(
                    &part.text,
                    font_size_pt,
                    style,
                    props,
                    chain,
                ));
            } else if props.kumimoji == Some(true) {
                for piece in kumimoji_pieces(&part.text) {
                    match piece {
                        KumimojiPiece::Digits(digits) => {
                            extend(self.kumimoji_glyphs(digits, font_size_pt, style, props));
                        }
                        KumimojiPiece::Turned(turned) => extend(self.inner.measure_run_glyphs(
                            turned,
                            font_size_pt,
                            style,
                            props,
                            chain,
                        )),
                    }
                }
            } else {
                extend(self.inner.measure_run_glyphs(
                    &part.text,
                    font_size_pt,
                    style,
                    props,
                    chain,
                ));
            }
        }
        out
    }

    fn measure_upright_advance(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> f64 {
        self.inner
            .measure_upright_advance(text, font_size_pt, style, props, chain)
    }

    fn measure_upright_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        self.inner
            .measure_upright_glyphs(text, font_size_pt, style, props, chain)
    }

    fn get_line_height_ratio(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        self.inner
            .get_line_height_ratio(font_family, font_family_ea)
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.get_ascender_ratio(font_family, font_family_ea)
    }

    fn stacked_cell(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> StackedCell {
        self.inner.stacked_cell(font_family, font_family_ea)
    }

    fn kumimoji_row(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.kumimoji_row(font_family, font_family_ea)
    }

    fn upright_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.upright_centre(font_family, font_family_ea)
    }

    fn upright_glyph_centre(&self, font_family: Option<&str>, font_family_ea: Option<&str>) -> f64 {
        self.inner.upright_glyph_centre(font_family, font_family_ea)
    }

    fn decoration_metrics(
        &self,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> crate::decoration::DecorationMetrics {
        self.inner.decoration_metrics(font_family, font_family_ea)
    }

    fn drawn_decoration_metrics(
        &self,
        text: &str,
        props: &RunProperties,
    ) -> Vec<crate::decoration::DecorationMetrics> {
        self.inner.drawn_decoration_metrics(text, props)
    }

    fn drawn_ascender_ratio(&self, text: &str, props: &RunProperties) -> f64 {
        self.inner.drawn_ascender_ratio(text, props)
    }

    fn atomic_run_box(&self, props: &RunProperties, font_size_pt: f64) -> Option<AtomicRunBox> {
        self.inner.atomic_run_box(props, font_size_pt)
    }
}

#[cfg(test)]
mod tests {
    const PX_PER_PT: f64 = 96.0 / 72.0;

    #[test]
    fn only_the_ratio_measurer_says_it_measures_by_ratio() {
        // What a caller reads to tell a page drawn from faces and
        // measured by ratio from one measured in the faces it draws.
        assert!(HeuristicTextMeasurer.measures_by_ratio());
        assert!(!empty_opentype().measures_by_ratio());
    }
    use super::*;
    use crate::shaping::snap_advance_px;

    /// A measurer given a chain end measures a family it does not hold
    /// in that face; without one it falls to the ratio.
    ///
    /// This is what lets a build measure what it will draw: every
    /// renderer chain ends in the bundled faces, so a caller that
    /// measures and then draws sets the same faces here.
    #[test]
    fn a_chain_end_measures_a_family_the_resolver_does_not_hold() {
        let faces = crate::test_fonts::last_resort_faces();
        let width = |measurer: &OpentypeTextMeasurer| {
            measurer.measure_text_width(
                "Reference.",
                28.0,
                FontStyle::default(),
                Some("Nothing Like This Exists"),
                None,
            )
        };
        let by_ratio = width(&empty_opentype());
        let by_face = width(&empty_opentype().with_default_fonts(faces));
        assert!(by_ratio > 0.0 && by_face > 0.0);
        assert!(
            (by_ratio - by_face).abs() > 0.01,
            "the chain end is what measured it: ratio {by_ratio}, face {by_face}"
        );
    }

    fn empty_opentype() -> OpentypeTextMeasurer {
        OpentypeTextMeasurer::from_fonts(
            BTreeMap::new(),
            Vec::new(),
            FontMapping::new(),
            CjkPlatform::Linux,
        )
    }

    /// A family no face resolves for takes its line height from the
    /// fallback metrics table, as its widths already do: a measurer
    /// holding no Arial face answered the generic ratio for Arial's line
    /// height and Arial's own metrics for Arial's widths, so one
    /// measurement of one family carried two metrics.
    /// The knob at its default answers PowerPoint's single line, 1.2 of
    /// the size whatever the face, and divides it at the baseline in the
    /// proportion of the face's Windows ascent to its descent (DejaVu:
    /// 1901 and 483, so 1.2 x 1901 / 2384). `WinMetrics` reads the face's
    /// `OS/2` Windows extent, which on the bundled DejaVu (no line gap)
    /// is its `hhea` extent too, so `Face` reads the same there; `Table`
    /// reads the metrics table for the same family with the same face
    /// registered.
    #[test]
    fn the_line_height_source_defaults_to_powerpoints_line_and_table_reads_the_table() {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("the bundled face");
        let face = FontFace::from_bytes(bytes, 0).expect("parses");
        let mut fonts = BTreeMap::new();
        fonts.insert(String::from("Arial"), face.clone());
        let build = || {
            OpentypeTextMeasurer::from_fonts(
                fonts.clone(),
                vec![Arc::new(face.clone())],
                FontMapping::new(),
                CjkPlatform::Other,
            )
        };
        let plain = build().get_line_height_ratio(Some("Arial"), None);
        let explicit = build()
            .with_line_height_source(LineHeightSource::WinMetrics)
            .get_line_height_ratio(Some("Arial"), None);
        let from_hhea = build()
            .with_line_height_source(LineHeightSource::Face)
            .get_line_height_ratio(Some("Arial"), None);
        let table = build()
            .with_line_height_source(LineHeightSource::Table)
            .get_line_height_ratio(Some("Arial"), None);
        let upem = f64::from(face.units_per_em());
        let from_face = (f64::from(face.ascender()) + f64::from(face.descender()).abs()) / upem;
        assert!(
            (plain - crate::line_metrics::SINGLE_LINE_PITCH_EM).abs() < f64::EPSILON,
            "{plain} is PowerPoint's single line"
        );
        let ascender = build().get_ascender_ratio(Some("Arial"), None);
        assert!(
            (ascender - 1.2 * 1901.0 / 2384.0).abs() < 1e-9,
            "{ascender} divides the 1.2 line in DejaVu's win proportion"
        );
        assert!(
            (explicit - from_face).abs() < f64::EPSILON,
            "{explicit} is DejaVu's win extent, which is its hhea extent"
        );
        assert!(
            (explicit - from_hhea).abs() < f64::EPSILON,
            "Face reads the same on a face with no line gap"
        );
        let from_table = text_measure::get_line_height_ratio(Some("Arial"), None);
        assert!(
            (table - from_table).abs() < f64::EPSILON,
            "{table} is the table's"
        );
        assert!(
            (table - plain).abs() > 1e-6,
            "the two sources differ for Arial"
        );
    }

    /// `WinMetrics` reads `OS/2` `usWinAscent + usWinDescent`; on a face
    /// with no line gap that is the `hhea` sum and the two sources agree,
    /// and on Carlito, whose `hhea` sum is 2048 and win sum 2500 of a
    /// 2048 em, they differ. The bundled DejaVu carries the first case;
    /// the second is read from LibreOffice's bundled Carlito and Arial
    /// where this machine has them, and says so where it does not.
    #[test]
    fn win_metrics_read_the_os2_extent_and_equal_the_face_where_there_is_no_line_gap() {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .expect("the bundled face");
        let face = FontFace::from_bytes(bytes, 0).expect("parses");
        let (win_ascent, win_descent) = face.windows_metrics().expect("DejaVu has OS/2");
        assert_eq!((win_ascent, win_descent), (1901, 483));
        let from_face = face_line_height_ratio(&face, LineHeightSource::Face).expect("an em");
        let from_win = face_line_height_ratio(&face, LineHeightSource::WinMetrics).expect("an em");
        assert!(
            (from_face - from_win).abs() < f64::EPSILON,
            "DejaVu has no line gap"
        );

        // Local faces: a reading of this machine, not of the code. Where
        // a path is absent the check is not made and the line below says
        // so; read that before calling a failure here a regression.
        let local = [
            (
                "/Applications/LibreOffice.app/Contents/Resources/fonts/truetype/Carlito-Regular.ttf",
                1.0,
                2500.0 / 2048.0,
            ),
            (
                "/System/Library/Fonts/Supplemental/Arial.ttf",
                2288.0 / 2048.0,
                2288.0 / 2048.0,
            ),
        ];
        for (path, face_ratio, win_ratio) in local {
            let Ok(bytes) = std::fs::read(path) else {
                eprintln!("not checked: {path} is not on this machine");
                continue;
            };
            let face = FontFace::from_bytes(bytes, 0).expect("parses");
            let read_face = face_line_height_ratio(&face, LineHeightSource::Face).expect("an em");
            let read_win =
                face_line_height_ratio(&face, LineHeightSource::WinMetrics).expect("an em");
            assert!(
                (read_win - win_ratio).abs() < 1e-9,
                "{path}: WinMetrics read {read_win}, expected the win extent {win_ratio}"
            );
            assert!(
                (read_face - face_ratio).abs() < 1e-9,
                "{path}: Face read {read_face}, expected {face_ratio} (a fact about this file)"
            );
            assert!(
                (read_win - win_ratio).abs() < 1e-9,
                "{path}: WinMetrics read {read_win}, expected {win_ratio} (a fact about this file)"
            );
        }
    }

    #[test]
    fn opentype_measurer_with_no_face_takes_the_tables_line_height() {
        let measurer = empty_opentype();
        assert_eq!(
            measurer.get_line_height_ratio(Some("Arial"), None),
            text_measure::get_line_height_ratio(Some("Arial"), None)
        );
        assert_ne!(
            measurer.get_line_height_ratio(Some("Arial"), None),
            DEFAULT_LINE_HEIGHT_RATIO
        );
        // A family the table does not know keeps the generic ratio.
        assert_eq!(
            measurer.get_line_height_ratio(Some("No Such Face"), None),
            DEFAULT_LINE_HEIGHT_RATIO
        );
    }

    // -- HeuristicTextMeasurer parity with text_measure module ---------------

    #[test]
    fn heuristic_measurer_matches_module_ascii() {
        let measurer = HeuristicTextMeasurer;
        let trait_width =
            measurer.measure_text_width("Hello", 18.0, FontStyle::default(), None, None);
        let module_width = text_measure::measure_text_width("Hello", 18.0, false, None, None);
        assert_eq!(trait_width, module_width);
    }

    #[test]
    fn font_style_default_is_neither_bold_nor_italic() {
        let s = FontStyle::default();
        assert!(!s.bold);
        assert!(!s.italic);
    }

    #[test]
    fn font_style_struct_carries_bold_and_italic() {
        let bold_only = FontStyle {
            bold: true,
            italic: false,
        };
        assert!(bold_only.bold);
        assert!(!bold_only.italic);
        let italic_only = FontStyle {
            bold: false,
            italic: true,
        };
        assert!(!italic_only.bold);
        assert!(italic_only.italic);
    }

    #[test]
    fn heuristic_measurer_uses_font_style_bold() {
        let m = HeuristicTextMeasurer;
        let plain = m.measure_text_width("Hello", 12.0, FontStyle::default(), None, None);
        let bold = m.measure_text_width(
            "Hello",
            12.0,
            FontStyle {
                bold: true,
                italic: false,
            },
            None,
            None,
        );
        assert!(bold > plain, "bold={bold} should exceed plain={plain}");
    }

    #[test]
    fn apply_style_variations_returns_none_for_none_input() {
        let result = apply_style_variations(
            None,
            FontStyle {
                bold: true,
                italic: true,
            },
        );
        assert!(result.is_none());
    }

    #[test]
    fn heuristic_measurer_line_height_default() {
        let measurer = HeuristicTextMeasurer;
        let lh = measurer.get_line_height_ratio(None, None);
        assert_eq!(lh, DEFAULT_LINE_HEIGHT_RATIO);
    }

    #[test]
    fn heuristic_measurer_ascender_default() {
        let measurer = HeuristicTextMeasurer;
        let asc = measurer.get_ascender_ratio(None, None);
        assert_eq!(asc, DEFAULT_ASCENDER_RATIO);
    }

    #[test]
    fn heuristic_measurer_uses_calibri_metrics() {
        let measurer = HeuristicTextMeasurer;
        let lh = measurer.get_line_height_ratio(Some("Calibri"), None);
        let expected = (1950.0 + 550.0) / 2048.0;
        assert!((lh - expected).abs() < 1e-9);
    }

    // -- OpentypeTextMeasurer with no fonts → falls back to heuristic --------

    #[test]
    fn empty_opentype_falls_back_to_heuristic_width() {
        let measurer = empty_opentype();
        let opentype_width =
            measurer.measure_text_width("Hello", 18.0, FontStyle::default(), None, None);
        let heuristic_width = HeuristicTextMeasurer.measure_text_width(
            "Hello",
            18.0,
            FontStyle::default(),
            None,
            None,
        );
        assert_eq!(opentype_width, heuristic_width);
    }

    #[test]
    fn empty_opentype_returns_default_line_height() {
        let measurer = empty_opentype();
        assert_eq!(
            measurer.get_line_height_ratio(None, None),
            DEFAULT_LINE_HEIGHT_RATIO
        );
    }

    #[test]
    fn empty_opentype_returns_default_ascender() {
        let measurer = empty_opentype();
        assert_eq!(
            measurer.get_ascender_ratio(None, None),
            DEFAULT_ASCENDER_RATIO
        );
    }

    // -- resolver delegation: empty input / empty resolver returns None ------

    #[test]
    fn resolve_font_none_for_empty_input() {
        let measurer = empty_opentype();
        assert!(measurer.resolve_font(None).is_none());
        assert!(measurer.resolve_font(Some("")).is_none());
    }

    #[test]
    fn resolve_font_none_when_resolver_has_no_face() {
        // Buffer has no fonts → MappedResolver tries Calibri, mapping
        // gives Carlito, Buffer still misses → None.
        let measurer = empty_opentype();
        assert!(measurer.resolve_font(Some("Calibri")).is_none());
    }

    // -- with_resolver lets callers inject custom chains --------------------

    #[test]
    fn with_resolver_accepts_custom_chain() {
        // Use a no-op resolver (BufferFontResolver with no fonts) to
        // verify the constructor compiles and the type-check works.
        let resolver = BufferFontResolver::new();
        let measurer = OpentypeTextMeasurer::with_resolver(resolver, Vec::new());
        assert!(measurer.resolve_font(Some("Anything")).is_none());
    }

    /// A run mixing Latin and Hangul is measured character by character
    /// in the face each character is drawn with: the Latin family for
    /// the Latin letters and the East Asian family for the syllables,
    /// however the characters alternate. The two faces answer one
    /// another's characters with other widths (`DejaVu` Sans has no Hangul
    /// at all), so a character measured in the other face moves the sum.
    #[test]
    fn a_mixed_run_measures_each_character_in_its_own_face() {
        let read =
            |name: &str| FontFace::from_bytes(crate::test_fonts::read(name).unwrap(), 0).unwrap();
        let latin = read("DejaVuSans.ttf");
        let hangul = read("NotoSansCJKkr-Regular.otf");
        let mut buffer = BufferFontResolver::new();
        buffer.insert("Latin Face", latin.clone());
        buffer.insert("Hangul Face", hangul.clone());
        let measurer = OpentypeTextMeasurer::with_resolver(buffer, Vec::new());
        let text = "A가b나c다D";
        let measured = measurer.measure_text_width(
            text,
            20.0,
            FontStyle::default(),
            Some("Latin Face"),
            Some("Hangul Face"),
        );
        let expected: f64 = text
            .chars()
            .map(|c| {
                let face = if text_measure::is_cjk_codepoint(c as u32) {
                    &hangul
                } else {
                    &latin
                };
                snap_advance_px(
                    f64::from(face.char_hor_advance(c).unwrap()) * 20.0 * PX_PER_PT
                        / f64::from(face.units_per_em()),
                )
            })
            .sum();
        assert!(
            (measured - expected).abs() < 0.01,
            "measured {measured}, each character in its own face sums to {expected}"
        );
    }

    /// A paired measurer's width is the sum of the drawn face's own
    /// advances, and nothing else: the face the resolver answers with,
    /// wrapped as the renderer wraps it, measured character by
    /// character.
    #[test]
    fn a_paired_measurer_sums_the_drawn_faces_advances() {
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testing/fixtures/fonts/DejaVuSans.ttf"
        ))
        .unwrap();
        let face = FontFace::from_bytes(bytes, 0).unwrap();
        let mut buffer = BufferFontResolver::new();
        buffer.insert("Calibri Light", face.clone());
        let chain = crate::font_resolver::standard_resolver_chain(
            buffer,
            FontMapping::new(),
            CjkPlatform::Other,
        );
        let report = Arc::new(crate::font_report::FontReport::new());
        let end = crate::font_resolver::LastResortResolver::new(chain, Vec::new(), report);
        let script_fonts = ScriptFontContext::empty();
        let mapping = FontMapping::new();
        let measurer = PairedTextMeasurer::new(&end, &script_fonts, &mapping, CjkPlatform::Other);
        let props = RunProperties {
            font_family: Some("Calibri Light".to_string()),
            ..RunProperties::default()
        };
        let text = "Dark Background";
        let measured = measurer.measure_run_width(text, 40.0, FontStyle::default(), &props, None);
        let upem = f64::from(face.units_per_em());
        let expected: f64 = text
            .chars()
            .map(|c| {
                snap_advance_px(
                    f64::from(face.char_hor_advance(c).unwrap()) * 40.0 * PX_PER_PT / upem,
                )
            })
            .sum();
        assert!(
            (measured - expected).abs() < 0.01,
            "measured {measured}, the face's own advances sum to {expected}"
        );
    }

    /// A vertical body's columns: the pitch is [`VERTICAL_COLUMN_PITCH`]
    /// whatever the face's line height, and the first baseline is where a
    /// horizontal line puts it, the face's own single-line ascender ratio.
    /// On Noto Sans CJK KR that is 0.961 of the size (Windows ascent 1.16
    /// of a 1.448 extent, of a 1.2 line); an em box set against the
    /// column's edge would put it at 0.936.
    #[test]
    fn a_column_measurer_pitches_by_the_column_and_sets_the_line_s_baseline() {
        let bytes =
            crate::test_fonts::read("NotoSansCJKkr-Regular.otf").expect("the bundled CJK face");
        let face = FontFace::from_bytes(bytes, 0).expect("parses");
        let mut fonts = BTreeMap::new();
        fonts.insert(String::from("Malgun Gothic"), face.clone());
        let inner = OpentypeTextMeasurer::from_fonts(
            fonts,
            vec![Arc::new(face)],
            FontMapping::new(),
            CjkPlatform::Other,
        );
        let columns = ColumnMeasurer::new(&inner);
        assert!(
            (columns.get_line_height_ratio(Some("Malgun Gothic"), None) - VERTICAL_COLUMN_PITCH)
                .abs()
                < 1e-9
        );
        let baseline = columns.get_ascender_ratio(Some("Malgun Gothic"), None);
        let line = inner.get_ascender_ratio(Some("Malgun Gothic"), None);
        assert!(
            (baseline - line).abs() < 1e-9,
            "the horizontal line's baseline: {baseline} against {line}"
        );
        assert!(
            (baseline - 1.2 * 1.16 / 1.448).abs() < 1e-3,
            "the single line split by the Windows ascent: {baseline}"
        );
        // Widths are the inner measurer's.
        let width = |m: &dyn TextMeasurer| {
            m.measure_text_width(
                "\u{D55C}",
                18.0,
                FontStyle::default(),
                Some("Malgun Gothic"),
                None,
            )
        };
        assert!((width(&columns) - width(&inner)).abs() < 1e-9);
    }
}

#[cfg(test)]
mod kumimoji_tests {
    use super::{KumimojiPiece, kumimoji_pieces, kumimoji_rows};

    /// Digit runs are cut from the letters around them and paired from
    /// their own first digit, as PowerPoint pairs `1`, `12`, `12|3`,
    /// `12|34|5` and `12|34|56`.
    #[test]
    fn digit_runs_are_cut_out_and_paired_from_their_first_digit() {
        assert_eq!(
            kumimoji_pieces("AB12x345"),
            [
                KumimojiPiece::Turned("AB"),
                KumimojiPiece::Digits("12"),
                KumimojiPiece::Turned("x"),
                KumimojiPiece::Digits("345"),
            ]
        );
        assert_eq!(
            kumimoji_pieces("한1"),
            [KumimojiPiece::Turned("한"), KumimojiPiece::Digits("1")]
        );
        assert!(kumimoji_pieces("").is_empty());
        for (digits, rows) in [
            ("1", 1.0),
            ("12", 1.0),
            ("123", 2.0),
            ("12345", 3.0),
            ("123456", 3.0),
        ] {
            assert_eq!(kumimoji_rows(digits), rows, "{digits}");
        }
    }
}
