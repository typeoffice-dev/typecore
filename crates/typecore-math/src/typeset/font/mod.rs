//! The face the typesetter draws with, and where one comes from.
//!
//! The typesetter lays an equation out against a face's OpenType `MATH`
//! table and takes its outlines from the same face, so the face decides
//! every coordinate of the result: the same equation set with the same
//! face comes out the same on every machine, and set with another face
//! it comes out differently. A caller hands the bytes in, from the
//! deck's own embedded fonts or from the fonts the host supplied, and
//! [`choose_math_font`] says which of a set of candidates to use; when
//! it has none, [`MathFontSource::bundled`] is STIX Two Math, carried in
//! the crate so that a deck whose equations name no face the machine
//! has still sets them, the same way on every machine. The bytes are
//! the `source/STIXTwoMath.input.ttf` of the STIX Fonts 2.14 release,
//! which carries the full `MATH`, `GSUB` and `GPOS` tables; it is
//! unhinted, and hinting has no effect on the outlines this module
//! extracts. The licence sits beside the file at
//! `fonts/LICENSE-STIXTwoMath.txt`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use formulary::MathFont;
use ttf_parser::cmap::Subtable;
use ttf_parser::{Face, GlyphId, OutlineBuilder};

use crate::MathError;

/// The most Unicode cmap subtables [`MathFace::characters_of`] reads.
const MAX_UNICODE_SUBTABLES: usize = 8;

/// The families a caller should prefer among the faces it has, in
/// order: the math companions of the faces a deck usually names. A face
/// of any other family that carries a `MATH` table still typesets; it
/// is chosen after these.
pub const PREFERRED_FAMILIES: [&str; 6] = [
    "Cambria Math",
    "STIX Two Math",
    "Latin Modern Math",
    "XITS Math",
    "Asana Math",
    "Noto Sans Math",
];

/// STIX Two Math, the face [`MathFontSource::bundled`] answers with.
const STIX_TWO_MATH: &[u8] = include_bytes!("../../../fonts/STIXTwoMath.ttf");

/// The family name of the bundled face, as its `name` table spells it.
pub const BUNDLED_FAMILY: &str = "STIX Two Math";

/// The bytes of a face that carries a `MATH` table, shared so a document
/// and every slide context drawn from it hold one copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MathFontSource {
    /// The whole font file; a collection's face is picked by `index`.
    pub data: Arc<Vec<u8>>,
    /// The face inside the file, 0 for a single-face file.
    pub index: u32,
    /// The family the face's `name` table spells, for a report.
    pub family: String,
}

impl MathFontSource {
    /// A source over `data`, accepted only when the face carries a
    /// `MATH` table with constants; `None` otherwise, so a caller can
    /// scan candidates with this.
    #[must_use]
    pub fn probe(data: Arc<Vec<u8>>, index: u32) -> Option<Self> {
        if !MathFace::probe(&data, index) {
            return None;
        }
        let family = family_of(&data, index).unwrap_or_default();
        Some(Self {
            data,
            index,
            family,
        })
    }

    /// The face carried in the crate, STIX Two Math: the last step of a
    /// document's lookup, taken when neither the deck nor the host
    /// offers a face with a `MATH` table. Built once per process and
    /// shared, so the bytes are copied into a buffer one time.
    #[must_use]
    pub fn bundled() -> Self {
        static BUNDLED: OnceLock<MathFontSource> = OnceLock::new();
        BUNDLED
            .get_or_init(|| Self {
                data: Arc::new(STIX_TWO_MATH.to_vec()),
                index: 0,
                family: BUNDLED_FAMILY.to_owned(),
            })
            .clone()
    }

    /// The parsed face, borrowing these bytes.
    ///
    /// # Errors
    ///
    /// [`MathError::Font`] when the bytes do not parse as a math font,
    /// which a source built through [`MathFontSource::probe`] rules out
    /// for the `MATH` table and leaves possible for a file malformed
    /// elsewhere.
    pub fn face(&self) -> Result<MathFace<'_>, MathError> {
        MathFace::shared(&self.data, self.index)
    }
}

/// Which of `candidates` to typeset with: the first whose family is the
/// earliest of [`PREFERRED_FAMILIES`], else the first candidate at all.
/// `None` when there are none.
///
/// A caller passes the faces it can reach in the order it trusts them,
/// the deck's own embedded fonts before the host's, so a tie between two
/// faces of one family goes to the deck's.
#[must_use]
pub fn choose_math_font(candidates: &[MathFontSource]) -> Option<MathFontSource> {
    for family in PREFERRED_FAMILIES {
        if let Some(found) = candidates
            .iter()
            .find(|c| c.family.eq_ignore_ascii_case(family))
        {
            return Some(found.clone());
        }
    }
    candidates.first().cloned()
}

/// The family name a face's `name` table spells: the typographic family
/// when there is one, else the family, from the first record of either
/// that decodes.
fn family_of(data: &[u8], index: u32) -> Option<String> {
    let face = Face::parse(data, index).ok()?;
    let names = face.names();
    for id in [
        ttf_parser::name_id::TYPOGRAPHIC_FAMILY,
        ttf_parser::name_id::FAMILY,
    ] {
        if let Some(name) = names
            .into_iter()
            .filter(|n| n.name_id == id)
            .find_map(|n| n.to_string())
        {
            return Some(name);
        }
    }
    None
}

/// A face parsed twice over one buffer: once for `formulary`, which
/// reads the `MATH` table to lay a formula out, and once for
/// `ttf-parser`, which turns the glyph ids that fall out of the layout
/// into outlines.
///
/// Both views borrow the caller's bytes, so a `MathFace` holds no
/// allocation of its own beyond the two parsed tables and lives as long
/// as the bytes do.
pub struct MathFace<'a> {
    layout: MathFont<'a>,
    outlines: Face<'a>,
    data: &'a [u8],
    index: u32,
}

impl<'a> MathFace<'a> {
    /// Parse the face at `index` of `data`.
    ///
    /// # Errors
    ///
    /// [`MathError::Font`] when the bytes do not parse as a font, or
    /// parse as one with no `MATH` table: such a face cannot lay an
    /// equation out, and drawing one with it anyway would place every
    /// fraction and script by guesswork.
    pub fn new(data: &'a [u8], index: u32) -> Result<Self, MathError> {
        let layout = MathFont::new(data, index).map_err(|e| MathError::Font(e.to_string()))?;
        Self::with_layout(layout, data, index)
    }

    /// [`MathFace::new`] over bytes shared with the caller: the shaper holds
    /// another handle on `data` rather than a copy of it.
    ///
    /// # Errors
    ///
    /// The errors of [`MathFace::new`].
    pub fn shared(data: &'a Arc<Vec<u8>>, index: u32) -> Result<Self, MathError> {
        let layout = MathFont::new_shared(data, Arc::clone(data) as _, index)
            .map_err(|e| MathError::Font(e.to_string()))?;
        Self::with_layout(layout, data, index)
    }

    fn with_layout(layout: MathFont<'a>, data: &'a [u8], index: u32) -> Result<Self, MathError> {
        let outlines = Face::parse(data, index).map_err(|e| MathError::Font(e.to_string()))?;
        Ok(Self {
            layout,
            outlines,
            data,
            index,
        })
    }

    /// The font file this face was parsed from and the face's index in
    /// it, for a consumer that needs the same face through another
    /// reader: a PDF text layer embeds it to stand invisible text over
    /// the outlines drawn with it.
    #[must_use]
    pub fn source(&self) -> (&'a [u8], u32) {
        (self.data, self.index)
    }

    /// The character each of `glyphs` is the cmap's glyph for, where it
    /// is one. A glyph the cmap names for several characters reads as
    /// the lowest of them; a variant or an assembly piece, which no
    /// character maps to, has no entry.
    ///
    /// Only Unicode subtables are read, at most eight of them and one
    /// pass over each, so the cost is the cmap's coverage however many
    /// glyphs are asked about.
    #[must_use]
    pub fn characters_of(&self, glyphs: &BTreeSet<u16>) -> BTreeMap<u16, char> {
        let mut found: BTreeMap<u16, char> = BTreeMap::new();
        let Some(cmap) = self.outlines.tables().cmap else {
            return found;
        };
        // A cmap may list any number of encoding records; a font maps its
        // characters in a few Unicode subtables, so no more are read. Each
        // one is walked once per code point it covers, at most U+10FFFF
        // of them.
        for subtable in cmap
            .subtables
            .into_iter()
            .filter(Subtable::is_unicode)
            .take(MAX_UNICODE_SUBTABLES)
        {
            subtable.codepoints(|code| {
                let Some(id) = subtable.glyph_index(code) else {
                    return;
                };
                if !glyphs.contains(&id.0) {
                    return;
                }
                let Some(c) = char::from_u32(code) else {
                    return;
                };
                found
                    .entry(id.0)
                    .and_modify(|held| *held = (*held).min(c))
                    .or_insert(c);
            });
        }
        found
    }

    /// Whether `data` at `index` carries a `MATH` table with constants,
    /// read off the table directory alone, so a list of faces can be
    /// scanned without parsing each.
    #[must_use]
    pub fn probe(data: &[u8], index: u32) -> bool {
        MathFont::probe(data, index)
    }

    /// The view `formulary` lays out against.
    pub(crate) fn layout(&self) -> &MathFont<'a> {
        &self.layout
    }

    /// Design units per em of the face, the divisor that turns an outline
    /// coordinate into a multiple of the glyph's drawn size. This is what
    /// [`crate::typeset::Glyph::transform`] wants, and a [`crate::typeset::Typeset`]
    /// already carries it.
    #[must_use]
    pub fn units_per_em(&self) -> f64 {
        f64::from(self.layout.units_per_em())
    }

    /// The face's `MATH` `AxisHeight`, as a fraction of the em: the height
    /// above the baseline that fraction bars and centred tables sit on.
    /// `MathFace::new` refused a face with no `MATH` constants, so the
    /// fallback of zero is never taken for a face this crate holds.
    pub(crate) fn axis_height_em(&self) -> f64 {
        let axis = self
            .outlines
            .tables()
            .math
            .and_then(|math| math.constants)
            .map_or(0, |constants| constants.axis_height().value);
        f64::from(axis) / self.units_per_em()
    }

    /// The face's `MATH` `SpaceAfterScript` and `RadicalExtraAscender`, as
    /// fractions of the em, zero for a face without `MATH` constants.
    pub(crate) fn script_space_and_radical_ascender_em(&self) -> (f64, f64) {
        let (space, ascender) = self
            .outlines
            .tables()
            .math
            .and_then(|math| math.constants)
            .map_or((0, 0), |c| {
                (
                    c.space_after_script().value,
                    c.radical_extra_ascender().value,
                )
            });
        let upem = self.units_per_em();
        (f64::from(space) / upem, f64::from(ascender) / upem)
    }

    /// The face's `MATH` `RadicalDisplayStyleVerticalGap`, as a fraction
    /// of the em, zero for a face without `MATH` constants.
    pub(crate) fn radical_display_gap_em(&self) -> f64 {
        let gap = self
            .outlines
            .tables()
            .math
            .and_then(|math| math.constants)
            .map_or(0, |c| c.radical_display_style_vertical_gap().value);
        f64::from(gap) / self.units_per_em()
    }

    /// The face's `MATH` `RadicalRuleThickness`, as a fraction of the em,
    /// zero for a face without `MATH` constants.
    pub(crate) fn radical_rule_thickness_em(&self) -> f64 {
        let thickness = self
            .outlines
            .tables()
            .math
            .and_then(|math| math.constants)
            .map_or(0, |c| c.radical_rule_thickness().value);
        f64::from(thickness) / self.units_per_em()
    }

    /// The `MATH` constants that place a display n-ary operator's limits
    /// and scripts, in em, or `None` for a face without `MATH` constants.
    pub(crate) fn nary_constants(&self) -> Option<NaryConstants> {
        let c = self.outlines.tables().math?.constants?;
        let upem = self.units_per_em();
        let em = |value: i16| f64::from(value) / upem;
        Some(NaryConstants {
            axis: em(c.axis_height().value),
            display_operator_min_height: f64::from(c.display_operator_min_height()) / upem,
            upper_limit_gap_min: em(c.upper_limit_gap_min().value),
            upper_limit_baseline_rise_min: em(c.upper_limit_baseline_rise_min().value),
            lower_limit_gap_min: em(c.lower_limit_gap_min().value),
            lower_limit_baseline_drop_min: em(c.lower_limit_baseline_drop_min().value),
            superscript_shift_up: em(c.superscript_shift_up().value),
            superscript_shift_up_cramped: em(c.superscript_shift_up_cramped().value),
            superscript_baseline_drop_max: em(c.superscript_baseline_drop_max().value),
            superscript_bottom_min: em(c.superscript_bottom_min().value),
            superscript_bottom_max_with_subscript: em(c
                .superscript_bottom_max_with_subscript()
                .value),
            subscript_shift_down: em(c.subscript_shift_down().value),
            subscript_baseline_drop_min: em(c.subscript_baseline_drop_min().value),
            subscript_top_max: em(c.subscript_top_max().value),
            sub_superscript_gap_min: em(c.sub_superscript_gap_min().value),
        })
    }

    /// The vertical size variants the `MATH` table lists for `glyph`,
    /// smallest first, each with the height it covers in em; empty when it
    /// lists none.
    pub(crate) fn vertical_variants(&self, glyph: u16) -> Vec<(u16, f64)> {
        let upem = self.units_per_em();
        self.outlines
            .tables()
            .math
            .and_then(|math| math.variants)
            .and_then(|variants| variants.vertical_constructions.get(GlyphId(glyph)))
            .map(|construction| {
                construction
                    .variants
                    .into_iter()
                    .map(|v| (v.variant_glyph.0, f64::from(v.advance_measurement) / upem))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The horizontal advance of `glyph`, as a fraction of the em; zero
    /// for a glyph the face has no metrics for.
    pub(crate) fn advance_em(&self, glyph: u16) -> f64 {
        self.outlines
            .glyph_hor_advance(GlyphId(glyph))
            .map_or(0.0, |advance| f64::from(advance) / self.units_per_em())
    }

    /// The advance of the face's space character, as a fraction of the em,
    /// or `None` when the face maps no space.
    #[must_use]
    pub fn space_advance_em(&self) -> Option<f64> {
        let glyph = self.outlines.glyph_index(' ')?;
        let advance = self.outlines.glyph_hor_advance(glyph)?;
        Some(f64::from(advance) / self.units_per_em())
    }

    /// How far the ink of `glyph` reaches above and below the baseline, as
    /// fractions of the em (y up), or `None` for a glyph with no outline.
    pub(crate) fn ink_extent_em(&self, glyph: u16) -> Option<(f64, f64)> {
        let rect = self.outlines.glyph_bounding_box(GlyphId(glyph))?;
        let upem = self.units_per_em();
        Some((f64::from(rect.y_min) / upem, f64::from(rect.y_max) / upem))
    }

    /// The glyph the face's character map gives `c`, `None` when it has
    /// none.
    pub(crate) fn glyph_of(&self, c: char) -> Option<u16> {
        self.outlines.glyph_index(c).map(|id| id.0)
    }

    /// The `MATH` italic correction of `glyph`, as a fraction of the em;
    /// zero for a glyph the table does not list.
    pub(crate) fn italic_correction_em(&self, glyph: u16) -> f64 {
        let value = self
            .outlines
            .tables()
            .math
            .and_then(|math| math.glyph_info)
            .and_then(|info| info.italic_corrections)
            .and_then(|table| table.get(GlyphId(glyph)))
            .map_or(0, |value| value.value);
        f64::from(value) / self.units_per_em()
    }

    /// The SVG path data of one glyph, in font units with y growing
    /// upwards, or `None` when the glyph has no outline at all. A space
    /// is the ordinary case of `None`: it advances and draws nothing.
    pub(crate) fn outline(&self, glyph: u16) -> Option<String> {
        let mut builder = PathData::default();
        self.outlines
            .outline_glyph(GlyphId(glyph), &mut builder)
            .map(|_| builder.d)
    }
}

/// The `MATH` constants a display n-ary operator is placed by, each as a
/// fraction of the em, under the table's own names.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct NaryConstants {
    pub(crate) axis: f64,
    pub(crate) display_operator_min_height: f64,
    pub(crate) upper_limit_gap_min: f64,
    pub(crate) upper_limit_baseline_rise_min: f64,
    pub(crate) lower_limit_gap_min: f64,
    pub(crate) lower_limit_baseline_drop_min: f64,
    pub(crate) superscript_shift_up: f64,
    pub(crate) superscript_shift_up_cramped: f64,
    pub(crate) superscript_baseline_drop_max: f64,
    pub(crate) superscript_bottom_min: f64,
    pub(crate) superscript_bottom_max_with_subscript: f64,
    pub(crate) subscript_shift_down: f64,
    pub(crate) subscript_baseline_drop_min: f64,
    pub(crate) subscript_top_max: f64,
    pub(crate) sub_superscript_gap_min: f64,
}

/// Collects an outline into SVG path data.
///
/// Coordinates are written with [`crate::typeset::coord`], which formats
/// them the same way on every platform, so the path data of a glyph is
/// the same bytes on every run.
#[derive(Default)]
struct PathData {
    d: String,
}

impl PathData {
    fn push(&mut self, command: char, values: &[f32]) {
        if !self.d.is_empty() {
            self.d.push(' ');
        }
        self.d.push(command);
        for value in values {
            self.d.push(' ');
            self.d.push_str(&super::coord(f64::from(*value)));
        }
    }
}

impl OutlineBuilder for PathData {
    fn move_to(&mut self, x: f32, y: f32) {
        self.push('M', &[x, y]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.push('L', &[x, y]);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.push('Q', &[x1, y1, x, y]);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.push('C', &[x1, y1, x2, y2, x, y]);
    }

    fn close(&mut self) {
        self.push('Z', &[]);
    }
}

#[cfg(test)]
mod tests;
