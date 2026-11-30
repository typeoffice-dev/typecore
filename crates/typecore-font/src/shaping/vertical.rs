//! The vertical forms a character standing upright takes (`vert="eaVert"`):
//! a bracket turned, a full stop moved to the top right corner of its cell.
//!
//! PowerPoint 16.113.4 for Mac does not read a face's `vert` feature as the
//! specification does. It walks the lookups the feature names under the
//! `DFLT` script's default language system (every lookup the feature names in
//! a face with no `DFLT` script), whatever the run's language, so Noto Sans
//! CJK JP, whose default system leaves out the lookup turning `！` and `？`,
//! draws them as they lie where Noto Sans CJK KR turns them. It reads a
//! coverage that lists glyphs as it is, and
//! reads a coverage of glyph ranges as the list of the ranges' last glyphs,
//! each standing for its range's start index. So a face whose `vert`
//! lookups list their glyphs (Malgun Gothic, Batang, Gulim, Microsoft YaHei,
//! Microsoft JhengHei, DengXian, SimSun, Meiryo, MS Gothic, MS Mincho) draws
//! every vertical form, and a face whose lookups cover ranges (Yu Gothic, Yu
//! Mincho, Hiragino Sans, Noto Sans and Serif CJK) draws only a range's last
//! character in a form, and that one is its range's first glyph's: Noto Sans
//! CJK draws `「` and `、` as they lie, `。` as the vertical `、`, `）` as the
//! vertical `（` and `】` as the vertical `〈`; Yu Gothic draws `】` as the
//! vertical `〜`. The run's language changes nothing (Japanese, Korean and
//! Simplified Chinese runs alike). Measured on eighteen faces of all four
//! scripts and the Simplified and Traditional Chinese Noto faces, read from
//! the ink of PowerPoint's PDF against each face's own glyphs and from the
//! names the PDF gives the glyphs (`testing/powerpoint-probes/vertical-text`,
//! `forms`).
//!
//! A character turned with the line in such a body (`…`, which is not East
//! Asian) takes a vertical form only in a variable face: Noto Sans KR and SC,
//! Noto Serif SC (TrueType outlines) and Source Han Sans VF (CFF2 outlines)
//! draw `…` as their vertical `‥` (U+FE30), the glyph their lookups substitute
//! as PowerPoint reads them, turned with the line; the static faces draw it in
//! its own glyph turned, though their lookups substitute it as well (Noto Sans
//! CJK KR and SC, Malgun Gothic, Meiryo, Microsoft YaHei, MS Gothic, Yu Gothic
//! UI, Apple SD Gothic Neo). So does every turned character such a lookup
//! covers: PowerPoint 16.114 drew `―` as U+FE31, `⋯` as U+FE30, `⎱` and `ˇ`
//! and `˫` as their substitutes, the last two the combining caron and acute of
//! no advance, in Noto Sans KR, JP, SC and TC, Noto Serif KR and SC and Source
//! Han Sans VF, under Korean, Japanese, Simplified and Traditional Chinese and
//! English runs alike, and each at its substitute's own advance; the static
//! Noto Sans CJK faces drew all five in their own glyphs. [`turned_glyph`]
//! reads a face so.

use ttf_parser::gsub::{SingleSubstitution, SubstitutionSubtable};
use ttf_parser::opentype_layout::{Coverage, LayoutTable};
use ttf_parser::{GlyphId, Tag};

use crate::opentype::FontFace;

/// Which vertical forms the characters of an upright run take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VerticalForms {
    /// The forms PowerPoint reads from the drawing face's own `vert`
    /// lookups: the face the run names is the face drawing it.
    #[default]
    PowerPoint,
    /// The forms of the face the run names, read from its file ahead of
    /// time ([`crate::extracted_metrics::Face::vertical_forms`]), where
    /// another face draws in its stead: each listed character is drawn as
    /// the drawing face's vertical form of the character it pairs with, and
    /// every other character as it lies.
    Named(&'static [(char, char)]),
    /// The forms the specification reads from the drawing face's `vert`
    /// feature, as a shaper applies it.
    Specification,
}

impl VerticalForms {
    /// The forms a run naming `family` takes when `drawing` draws it
    /// (`italic` for an italic run): PowerPoint's reading of `drawing`
    /// where it is the family or the family is unknown, and the family's
    /// extracted forms where another face draws in its stead, so a run
    /// naming Malgun Gothic drawn in Noto Sans CJK KR stands Noto's
    /// vertical forms where Malgun Gothic stands its own.
    #[must_use]
    pub fn for_family(family: Option<&str>, drawing: &FontFace, italic: bool) -> Self {
        let Some(family) = family.filter(|f| !f.is_empty()) else {
            return Self::PowerPoint;
        };
        if drawing
            .all_family_names()
            .iter()
            .any(|name| name.eq_ignore_ascii_case(family))
        {
            return Self::PowerPoint;
        }
        crate::extracted_metrics::extracted_face(family, drawing.weight(), italic)
            .map_or(Self::PowerPoint, |face| Self::Named(face.vertical_forms))
    }
}

/// The glyph `face` draws for `ch`, whose glyph lying down is `glyph`,
/// standing upright under `forms`.
pub(crate) fn upright_glyph(
    face: &FontFace,
    ch: char,
    glyph: GlyphId,
    forms: VerticalForms,
) -> GlyphId {
    match forms {
        VerticalForms::PowerPoint => substituted(face, glyph, Reading::PowerPoint),
        VerticalForms::Specification => substituted(face, glyph, Reading::Specification),
        VerticalForms::Named(pairs) => {
            let Ok(at) = pairs.binary_search_by_key(&ch, |&(from, _)| from) else {
                return glyph;
            };
            let drawn_as = pairs[at].1;
            match face.glyph_index(drawn_as) {
                Some(nominal) => substituted(face, nominal, Reading::Specification),
                None => glyph,
            }
        }
    }
}

/// The glyph `face` draws for a character turned with the line in a body
/// standing East Asian characters upright, whose glyph lying down is
/// `glyph`: in a variable face (one with an `fvar` table), the glyph its
/// `vert` lookups substitute as PowerPoint reads them; in a static face,
/// `glyph`.
pub(crate) fn turned_glyph(face: &FontFace, glyph: GlyphId) -> GlyphId {
    if face.is_variable() {
        substituted(face, glyph, Reading::PowerPoint)
    } else {
        glyph
    }
}

/// How a lookup's coverage is read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    Specification,
    PowerPoint,
}

/// `glyph` through every single substitution of the lookups `face`'s `vert`
/// feature names ([`vert_lookups`]), in lookup order, each coverage read as
/// `reading` says.
fn substituted(face: &FontFace, glyph: GlyphId, reading: Reading) -> GlyphId {
    let parsed = face.face();
    let Some(gsub) = parsed.tables().gsub else {
        return glyph;
    };
    let mut glyph = glyph;
    for index in vert_lookups(&gsub) {
        let Some(lookup) = gsub.lookups.get(index) else {
            continue;
        };
        for at in 0..lookup.subtables.len() {
            let Some(SubstitutionSubtable::Single(single)) =
                lookup.subtables.get::<SubstitutionSubtable>(at)
            else {
                continue;
            };
            let (coverage, substitute) = match single {
                SingleSubstitution::Format1 { coverage, delta } => (coverage, Err(delta)),
                SingleSubstitution::Format2 {
                    coverage,
                    substitutes,
                } => (coverage, Ok(substitutes)),
            };
            let Some(index) = coverage_index(coverage, glyph, reading) else {
                continue;
            };
            glyph = match substitute {
                // The delta is modulo 65536, as the specification states.
                Err(delta) => GlyphId(glyph.0.wrapping_add_signed(delta)),
                Ok(substitutes) => substitutes.get(index).unwrap_or(glyph),
            };
            break;
        }
    }
    glyph
}

/// The coverage index of `glyph`, read as `reading` says.
fn coverage_index(coverage: Coverage<'_>, glyph: GlyphId, reading: Reading) -> Option<u16> {
    match (coverage, reading) {
        (Coverage::Format2 { records }, Reading::PowerPoint) => records
            .into_iter()
            .find(|record| record.end == glyph)
            .map(|record| record.value),
        (coverage, _) => coverage.get(glyph),
    }
}

/// The lookups the `vert` feature names under the `DFLT` script's default
/// language system, or under any script and language in a face with no
/// `DFLT` script, each once, in lookup order.
fn vert_lookups(gsub: &LayoutTable<'_>) -> Vec<u16> {
    let vert = Tag::from_bytes(b"vert");
    let default = gsub
        .scripts
        .into_iter()
        .find(|script| script.tag == Tag::from_bytes(b"DFLT"))
        .and_then(|script| script.default_language);
    let features: Vec<u16> = match default {
        Some(system) => system.feature_indices.into_iter().collect(),
        None => (0..gsub.features.len()).collect(),
    };
    let mut indices: Vec<u16> = features
        .into_iter()
        .filter_map(|index| gsub.features.get(index))
        .filter(|feature| feature.tag == vert)
        .flat_map(|feature| feature.lookup_indices)
        .collect();
    indices.sort_unstable();
    indices.dedup();
    indices
}

#[cfg(test)]
mod tests;
