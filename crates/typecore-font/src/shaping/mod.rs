//! Shaping: the glyphs a face draws for a string, with their advances
//! and offsets, from the face's own `GSUB` and `GPOS` tables.
//!
//! A character is not a glyph. Arabic letters take one of four forms by
//! their neighbours, an Indic syllable reorders its vowel sign in front
//! of its consonant, two Latin letters become one ligature, and a pair
//! kerns. Reading the `cmap` character by character draws none of that,
//! which is what the renderer did: every Arabic letter isolated, every
//! Devanagari sign after its consonant. Everything that measures or
//! draws a run comes through [`shape`] instead, so a line is sized and
//! drawn from one glyph sequence.
//!
//! The direction comes from the text's own script: an Arabic or Hebrew
//! segment shapes right to left and its glyphs come back in visual
//! order. Which order the *segments* of a mixed line take is bidi, in
//! [`crate::bidi`]; this module never sees more than one segment.

use rustybuzz::{Direction, Feature, GlyphBuffer, UnicodeBuffer, script};
use ttf_parser::{GlyphId, Tag};

use crate::text_model::RunProperties;

use crate::opentype::FontFace;
use crate::shaper::PlanKey;

mod advance;
mod vertical;

pub use advance::*;
pub use vertical::VerticalForms;
pub(crate) use vertical::turned_glyph;

/// One glyph of a shaped string, in font units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShapedGlyph {
    /// The glyph, `0` for a character the face does not carry.
    pub glyph: GlyphId,
    /// The byte index into the shaped string of the character this
    /// glyph starts, or shares with the glyphs of the same cluster.
    pub cluster: u32,
    /// How far the pen moves after this glyph.
    pub x_advance: i32,
    /// Where the glyph is drawn relative to the pen, horizontally: a
    /// mark placed over its base, a kerned pair pulled together.
    pub x_offset: i32,
    /// The same, vertically, positive upward.
    pub y_offset: i32,
    /// How far the pen moves down a vertical line after this glyph,
    /// positive downward; `0` for a glyph shaped in a horizontal line.
    pub y_advance: i32,
    /// The part of `x_advance` the shaper's positioning added to the
    /// glyph's own `hmtx` advance: a kerned pair's adjustment, in font
    /// units. `0` where the advance is the glyph's own, is zero, or was
    /// replaced, and on a vertical line.
    pub kerning: i32,
}

/// How far a character the face carries no glyph for steps.
///
/// A knob rather than a rule, so a sweep can measure the two against
/// each other on one tree; the default is what drawing and measuring
/// did before the knob existed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MissingGlyphAdvance {
    /// The face's own `.notdef` advance, glyph 0's `hmtx` entry, which
    /// is the width of the box drawn in the character's place;
    /// [`crate::text_path::MISSING_GLYPH_ADVANCE_EM`] of the em when the
    /// face states none.
    #[default]
    Face,
    /// [`crate::text_path::MISSING_GLYPH_ADVANCE_EM`] of the em for every
    /// face, whether or not it states an advance for glyph 0.
    Constant,
}

/// When a run asks for kerning; whether it is kerned then depends on the
/// face as well ([`FontFace::kerns`]).
///
/// A knob rather than a rule; the default is the deck's own word.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum KernThreshold {
    /// At or above the size `<a:rPr @kern>` names, never for a run
    /// without the attribute and never at `kern="0"`, which is what
    /// `PowerPoint` does: on the kerning probes a run stating `kern="0"`
    /// was set unkerned at 10, 14 and 24 pt alike. A run whose chain
    /// names no threshold takes the one its presentation's styles give it
    /// when it is parsed.
    #[default]
    Deck,
    /// At or above this size in points, whatever the run says.
    AtOrAbove(f64),
    /// Never.
    Never,
}

impl KernThreshold {
    /// Whether a run with `props` at `font_size_pt` asks for kerning.
    #[must_use]
    pub fn applies(self, props: &RunProperties, font_size_pt: f64) -> bool {
        match self {
            Self::Deck => props.kern.is_some_and(|threshold| {
                let points = threshold.to_points().raw();
                points > 0.0 && font_size_pt >= points
            }),
            Self::AtOrAbove(points) => font_size_pt >= points,
            Self::Never => false,
        }
    }
}

/// What a caller decides about a run before it is shaped.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShapeOptions {
    /// Whether the run asks for kerning. PowerPoint kerns a run only at
    /// or above the size `<a:rPr @kern>` names, and a run without the
    /// attribute is never kerned; a run that asks is then kerned only in
    /// a face whose kerning PowerPoint reads ([`FontFace::kerns`]), which
    /// [`shape`] asks of the face.
    pub kern: bool,
    /// Whether the text stands upright in a vertical line
    /// (`vert="eaVert"`). The vertical forms `vertical_forms` names
    /// substitute (a bracket turned, a full stop moved to the top right
    /// corner), and each glyph advances by its `vmtx` entry down the
    /// line rather than by its width along a horizontal one.
    pub upright: bool,
    /// Which vertical forms an upright character takes.
    pub vertical_forms: VerticalForms,
    /// How far a character the face lacks steps.
    pub missing_glyph: MissingGlyphAdvance,
}

impl ShapeOptions {
    /// The options a run with `props` shapes with at `font_size_pt`:
    /// kerning at or above the size `<a:rPr @kern>` names, never
    /// without the attribute.
    #[must_use]
    pub fn for_run(props: &RunProperties, font_size_pt: f64) -> Self {
        Self::for_run_with(
            props,
            font_size_pt,
            KernThreshold::Deck,
            MissingGlyphAdvance::Face,
        )
    }

    /// [`Self::for_run`] with the kerning decided by `kern` and the
    /// missing glyph stepped by `missing_glyph`.
    #[must_use]
    pub fn for_run_with(
        props: &RunProperties,
        font_size_pt: f64,
        kern: KernThreshold,
        missing_glyph: MissingGlyphAdvance,
    ) -> Self {
        Self {
            kern: kern.applies(props, font_size_pt),
            upright: false,
            vertical_forms: VerticalForms::PowerPoint,
            missing_glyph,
        }
    }

    /// The options a character standing upright in a vertical line
    /// shapes with: no kerning, because each character is its own
    /// cell, and the vertical forms PowerPoint reads from the face.
    #[must_use]
    pub const fn upright() -> Self {
        Self::upright_with(VerticalForms::PowerPoint)
    }

    /// [`Self::upright`] with the vertical forms `forms` names.
    #[must_use]
    pub const fn upright_with(forms: VerticalForms) -> Self {
        Self {
            kern: false,
            upright: true,
            vertical_forms: forms,
            missing_glyph: MissingGlyphAdvance::Face,
        }
    }
}

/// The glyphs `face` draws for `text`, in the order they are drawn.
///
/// `text` is one segment of one script, which is what the renderer and
/// the measurer both hand over; the direction and script are read from
/// it. Ligatures, contextual forms, mark placement and reordering come
/// from the face's tables; kerning does when `options.kern` asks for it
/// and the face's kerning is read ([`FontFace::kerns`]). A
/// character the face lacks comes back as glyph `0` with that glyph's
/// own advance, which is the width [`FontFace::missing_glyph_advance`]
/// answers, so the `.notdef` drawn for it is stepped over exactly.
#[must_use]
pub fn shape(face: &FontFace, text: &str, options: ShapeOptions) -> Vec<ShapedGlyph> {
    shape_with_context(face, text, 0..text.len(), options)
}

/// [`shape`] over `text[range]`, the text on either side of the range
/// read as context and not shaped.
///
/// A segment drawn from two faces is shaped a piece at a time, one per
/// face ([`crate::fallback`]), and a piece still has neighbours: an
/// Arabic letter joins the letter before it, an Indic sign reorders
/// around its consonant. The context lets the face's tables see them,
/// so a piece takes the forms it takes inside the whole segment. The
/// direction is read from the whole of `text`, since a piece of
/// neutral characters inside a right-to-left segment says nothing of
/// its own. Clusters are byte indices into the piece, `range.start`
/// being `0`.
///
/// A range that is not on character boundaries of `text` shapes
/// nothing.
#[must_use]
pub fn shape_with_context(
    face: &FontFace,
    text: &str,
    range: std::ops::Range<usize>,
    options: ShapeOptions,
) -> Vec<ShapedGlyph> {
    // The face's shaper is made once and kept with it (`crate::shaper`):
    // making one per string was nearly all of what shaping cost.
    let Some(shaper) = face.shaper() else {
        return Vec::new();
    };
    shaped_by(face, text, range, options, |features, mut buffer| {
        // `rustybuzz::shape` is a plan made from the buffer's guessed
        // properties and the features, then `shape_with_plan`; the plan
        // is kept per key. The guess never sets the unknown script, so a
        // buffer reading as unknown is one whose script was left unset.
        buffer.guess_segment_properties();
        let key = PlanKey::new(
            buffer.direction(),
            Some(buffer.script()).filter(|s| *s != script::UNKNOWN),
            buffer.language(),
            features,
        );
        let plan = face.shape_plan(shaper, key, features);
        rustybuzz::shape_with_plan(shaper, &plan, buffer)
    })
}

/// Whether [`shape`] lays `text` out right to left: its glyphs then come
/// in visual order, the last character's first. The direction is the one
/// the shaper reads from the text's own script, an Arabic or a Hebrew
/// segment running right to left.
#[must_use]
pub fn shapes_right_to_left(text: &str) -> bool {
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    buffer.direction() == Direction::RightToLeft
}

/// [`shape_with_context`] with the buffer and the features it makes
/// shaped by `shape`, which is handed both and answers the glyphs.
fn shaped_by(
    face: &FontFace,
    text: &str,
    range: std::ops::Range<usize>,
    options: ShapeOptions,
    shape: impl FnOnce(&[Feature], UnicodeBuffer) -> GlyphBuffer,
) -> Vec<ShapedGlyph> {
    let (Some(before), Some(piece), Some(after)) = (
        text.get(..range.start),
        text.get(range.clone()),
        text.get(range.end..),
    ) else {
        return Vec::new();
    };
    if piece.is_empty() {
        return Vec::new();
    }
    let mut buffer = UnicodeBuffer::new();
    // A whole segment has no context and sets none, so it shapes
    // exactly as it always has.
    if !before.is_empty() {
        buffer.set_pre_context(before);
    }
    buffer.push_str(piece);
    if !after.is_empty() {
        buffer.set_post_context(after);
    }
    buffer.guess_segment_properties();
    if piece.len() != text.len() && !options.upright {
        buffer.set_direction(direction_of(text));
    }
    if options.upright {
        // Set after the guess, which reads the direction off the script
        // and would put a Hangul column back on a horizontal line.
        buffer.set_direction(Direction::TopToBottom);
    }
    // Kerning is turned off over the text's own byte range and never as
    // a global feature. rustybuzz's `kern`-table driver reverses a
    // right-to-left buffer before a subtable, skips the subtable when no
    // kerning was requested, and skips the reverse-back with it
    // (`hb/kerning.rs`, 0.20.1), so a global `kern=0` on a face with a
    // legacy `kern` table and no `GPOS` kerning for the script handed
    // back an Arabic run in logical order and it drew mirrored. A bounded
    // feature keeps the request and turns the pairs off glyph by glyph.
    // The run asks for kerning; the face decides whether PowerPoint reads
    // it ([`FontFace::kerns`]).
    let mut features = if options.kern && face.kerns() {
        Vec::new()
    } else {
        vec![Feature::new(Tag::from_bytes(b"kern"), 0, 0..piece.len())]
    };
    if optional_ligatures_off(buffer.script()) {
        features.push(Feature::new(Tag::from_bytes(b"liga"), 0, 0..piece.len()));
        features.push(Feature::new(Tag::from_bytes(b"clig"), 0, 0..piece.len()));
    }
    // The shaper reads `vert` by the specification; any other reading
    // shapes each character as it lies and substitutes its form after.
    let own_forms = options.upright && options.vertical_forms != VerticalForms::Specification;
    if own_forms {
        features.push(Feature::new(Tag::from_bytes(b"vert"), 0, 0..piece.len()));
        features.push(Feature::new(Tag::from_bytes(b"vrt2"), 0, 0..piece.len()));
    }
    let shaped = shape(&features, buffer);
    let infos = shaped.glyph_infos();
    let positions = shaped.glyph_positions();
    // The face's own `.notdef` advance is what the shaper already gave
    // glyph 0, so `Face` leaves the advance as shaped; `Constant`
    // replaces it with the fixed share of the em.
    // The glyphs' own advances, read where the shaped ones may differ
    // from them, so a kerned pair's adjustment is told from the advance.
    let own_advances = face.shaper().filter(|_| !options.upright);
    let constant_missing = match options.missing_glyph {
        MissingGlyphAdvance::Face => None,
        MissingGlyphAdvance::Constant => Some(
            (f64::from(face.units_per_em()) * crate::text_path::MISSING_GLYPH_ADVANCE_EM).round()
                as i32,
        ),
    };
    infos
        .iter()
        .zip(positions)
        .enumerate()
        .map(|(at, (info, pos))| {
            let mut glyph = GlyphId(u16::try_from(info.glyph_id).unwrap_or(0));
            let x_advance = match (glyph, constant_missing, options.upright) {
                (GlyphId(0), Some(constant), false) => constant,
                _ => pos.x_advance,
            };
            let kerning = match own_advances {
                Some(tables) if x_advance == pos.x_advance && x_advance != 0 => tables
                    .glyph_hor_advance(glyph)
                    .map_or(0, |own| x_advance - i32::from(own)),
                _ => 0,
            };
            // HarfBuzz reports the pen's move down a vertical line as a
            // negative y advance; here down is positive.
            let shaped_y_advance = -pos.y_advance;
            let alone = infos
                .get(at.wrapping_sub(1))
                .is_none_or(|i| i.cluster != info.cluster)
                && infos.get(at + 1).is_none_or(|i| i.cluster != info.cluster);
            if own_forms && alone && glyph != GlyphId(0) {
                let start = usize::try_from(info.cluster).unwrap_or(usize::MAX);
                if let Some(ch) = piece.get(start..).and_then(|rest| rest.chars().next()) {
                    glyph = vertical::upright_glyph(face, ch, glyph, options.vertical_forms);
                }
            }
            let y_advance = if options.upright && alone {
                nominal_cell(face, piece, info.cluster, glyph)
                    .or_else(|| typographic_cell(face))
                    .unwrap_or(shaped_y_advance)
            } else {
                shaped_y_advance
            };
            ShapedGlyph {
                glyph,
                cluster: info.cluster,
                x_advance,
                x_offset: pos.x_offset,
                y_offset: pos.y_offset,
                y_advance,
                kerning,
            }
        })
        .collect()
}

/// How far an upright character's cell steps down a vertical line when
/// the face's `vert` feature drew it as another glyph: the `vmtx`
/// advance of the character's own glyph, not of the vertical form.
///
/// Measured in PowerPoint 16.113 for Mac (the vertical probe, slide 8):
/// Malgun Gothic gives `「` 1.0625 em down the column and its vertical
/// form 0.5 em, `、` 1.0625 and 0.273, `。` 1.0625 and 0.195, and
/// PowerPoint steps every one of them by 1.0625 em, the step of the
/// ideographs beside them, while drawing the vertical form. Yu Gothic,
/// Microsoft YaHei, Microsoft JhengHei, Batang and Gulim give both
/// glyphs the same advance, so the rule reads the same in all four
/// scripts (CJK equality: Jpan, Hang, Hans and Hant faces in the probe).
///
/// `None` keeps the shaped advance: a cluster of more than one
/// character, a glyph the shaper did not substitute, or a face with no
/// vertical metrics for the character's glyph.
fn nominal_cell(face: &FontFace, piece: &str, cluster: u32, drawn: GlyphId) -> Option<i32> {
    let start = usize::try_from(cluster).ok()?;
    let ch = piece.get(start..)?.chars().next()?;
    let nominal = face.glyph_index(ch)?;
    if nominal == drawn {
        return None;
    }
    face.face().glyph_ver_advance(nominal).map(i32::from)
}

/// How far an upright character's cell steps down a vertical line in a
/// face with no `vmtx` table: its typographic ascender less its
/// typographic descender (`OS/2`), not the `hhea` extent the shaper falls
/// back to.
///
/// Measured in PowerPoint 16.114 for Mac (`testing/powerpoint-probes/vertical-text`,
/// `cells` and `slots`): `“` and `’` standing in an `eaVert` body under
/// `en-US`, drawn from the Latin face, stepped 0.937 em in Arial and Arial
/// Unicode MS (typographic 0.938, `hhea` 1.117 and 1.340), 1.006 in Calibri
/// (1.000, 1.221), 0.903 and 0.920 in Times New Roman (0.909, 1.107) and
/// 0.971 and 0.989 in Verdana (0.971, 1.215), each to the PDF's 0.24 pt.
///
/// `None` for a face with a `vmtx` table or no `OS/2` table.
fn typographic_cell(face: &FontFace) -> Option<i32> {
    let tables = face.face();
    if tables.tables().vmtx.is_some() {
        return None;
    }
    let ascender = tables.typographic_ascender()?;
    let descender = tables.typographic_descender()?;
    Some(i32::from(ascender) - i32::from(descender))
}

/// The direction `text` shapes in, read from its script: right to left
/// for Arabic, Hebrew and the other right-to-left scripts, left to
/// right otherwise.
#[must_use]
pub fn direction_of(text: &str) -> Direction {
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    buffer.direction()
}

#[cfg(test)]
mod tests;
