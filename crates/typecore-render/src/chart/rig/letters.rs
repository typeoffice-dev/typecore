//! The letters PowerPoint 16.114 for Mac drew the decks of the chart probes with, as wide as it set them.

use std::collections::BTreeMap;

use typecore_font::RunGlyphs;
use typecore_font::text_measurer::{FaceExtents, FontStyle, TextMeasurer};
use typecore_font::text_model::RunProperties;

use crate::chart::common::pt_px;
use crate::chart::text::{TEXT_GRID, holds_east_asian};

/// The face PowerPoint draws the East Asian words of a text in that states none for them.
const EAST_ASIAN_FACE: &str = "Malgun Gothic";

/// The win ascent and descent and the `hhea` line of the faces of the decks, in em, and whether they
/// are East Asian.
const FACES: [(&str, f64, f64, f64, bool); 11] = [
    ("Calibri", 0.952_148, 0.268_555, 1.220_703, false),
    ("Arial", 0.905_273, 0.211_914, 1.149_902, false),
    ("Verdana", 1.005_371, 0.209_961, 1.215_332, false),
    ("Times New Roman", 0.891_113, 0.216_309, 1.107_422, false),
    ("Georgia", 0.916_992, 0.219_238, 1.136_230, false),
    ("Cambria", 0.950_195, 0.222_168, 1.172_363, false),
    ("Consolas", 0.919_922, 0.250_977, 1.170_898, false),
    ("Tahoma", 1.000_488, 0.206_543, 1.207_031, false),
    ("Malgun Gothic", 1.088_379, 0.241_699, 1.330_078, true),
    ("Yu Gothic", 0.984_863, 0.302_246, 1.602_051, true),
    ("SimSun", 0.859_375, 0.140_625, 1.140_625, true),
];

/// The faces PowerPoint drew a deck with: the advances of the letters in it, em.
pub(crate) struct Letters(BTreeMap<String, BTreeMap<char, f64>>);

impl Letters {
    /// The letters of a deck whose `advances.json` holds `advances`.
    pub(crate) fn of(advances: &str) -> Self {
        Self(serde_json::from_str(advances).expect("the advances"))
    }

    /// How far `text` advances at `size` pt in `face`, px.
    pub(super) fn length(&self, text: &str, size: f64, face: &str) -> f64 {
        self.set(text, size, [Some(face), None], false)
    }

    /// How far `text` advances at `size` pt in the first of `faces` that holds each letter, px.
    fn set(&self, text: &str, size: f64, faces: [Option<&str>; 2], bold: bool) -> f64 {
        text.chars()
            .map(|letter| self.advance(letter, faces, bold) * pt_px(size))
            .map(|px| TEXT_GRID.snap_px(px))
            .sum()
    }

    fn extents(family: Option<&str>) -> FaceExtents {
        let (_, ascent, descent, hhea_line, east_asian) = FACES
            .into_iter()
            .find(|face| Some(face.0) == family)
            .unwrap_or_else(|| panic!("no lines for {family:?}"));
        FaceExtents {
            ascent,
            descent,
            hhea_line,
            east_asian,
        }
    }

    /// The advance of `letter` in the first of `faces` that holds it, em, in its bold face where `bold`
    /// and the deck drew with that.
    fn advance(&self, letter: char, faces: [Option<&str>; 2], bold: bool) -> f64 {
        let held = |face: Option<&str>| {
            let face = face?;
            let strong = bold.then(|| self.0.get(&format!("{face} Bold"))).flatten();
            let letters = strong.or_else(|| self.0.get(face))?;
            letters.get(&letter).copied()
        };
        faces
            .into_iter()
            .chain([Some(EAST_ASIAN_FACE)])
            .find_map(held)
            .unwrap_or_else(|| panic!("no advance for {letter:?} in {faces:?}"))
    }
}

impl TextMeasurer for Letters {
    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        self.set(
            text,
            font_size_pt,
            [font_family, font_family_ea],
            style.bold,
        )
    }

    fn get_line_height_ratio(&self, font_family: Option<&str>, _: Option<&str>) -> f64 {
        let face = Self::extents(font_family);
        face.ascent + face.descent
    }

    /// The share of the ascent in the line, as that of a line 1.2 em high.
    fn get_ascender_ratio(&self, font_family: Option<&str>, _: Option<&str>) -> f64 {
        let face = Self::extents(font_family);
        1.2 * face.ascent / (face.ascent + face.descent)
    }

    fn face_extents(&self, font_family: Option<&str>, _: Option<&str>) -> Option<FaceExtents> {
        Some(Self::extents(font_family))
    }

    fn text_face_extents(&self, text: &str, props: &RunProperties) -> Vec<FaceExtents> {
        let (latin, east_asian) = (
            props.font_family.as_deref(),
            props.font_family_ea.as_deref(),
        );
        let of_letter = |letter: char| {
            let held = Self::extents(latin).east_asian;
            if held || !holds_east_asian(letter.encode_utf8(&mut [0; 4])) {
                latin
            } else {
                east_asian.or(Some(EAST_ASIAN_FACE))
            }
        };
        let mut families: Vec<_> = text.chars().map(of_letter).collect();
        families.dedup();
        families.into_iter().map(Self::extents).collect()
    }
}

/// The letters drawn with the glyphs of faces the tests hold, `faces`: every run stands where the letters
/// put it.
pub(super) struct Shown<'l> {
    pub letters: &'l Letters,
    pub faces: &'l dyn TextMeasurer,
}

/// The first of the scripts the tests hold no glyphs of, whose letters are drawn with [`STAND_IN`]'s.
const EAST_ASIAN: char = '\u{1100}';
const STAND_IN: char = 'n';

impl TextMeasurer for Shown<'_> {
    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        font_family: Option<&str>,
        font_family_ea: Option<&str>,
    ) -> f64 {
        self.letters
            .measure_text_width(text, font_size_pt, style, font_family, font_family_ea)
    }

    fn measure_run_glyphs(
        &self,
        text: &str,
        font_size_pt: f64,
        style: FontStyle,
        props: &RunProperties,
        chain: Option<&str>,
    ) -> RunGlyphs {
        let held: String = text
            .chars()
            .map(|letter| {
                if letter < EAST_ASIAN {
                    letter
                } else {
                    STAND_IN
                }
            })
            .collect();
        let drawn = self
            .faces
            .measure_run_glyphs(&held, font_size_pt, style, props, chain);
        RunGlyphs {
            advances: self.measure_run_advances(text, font_size_pt, style, props, chain),
            ..drawn
        }
    }

    fn get_line_height_ratio(&self, font_family: Option<&str>, ea: Option<&str>) -> f64 {
        self.letters.get_line_height_ratio(font_family, ea)
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, ea: Option<&str>) -> f64 {
        self.letters.get_ascender_ratio(font_family, ea)
    }

    fn face_extents(&self, font_family: Option<&str>, ea: Option<&str>) -> Option<FaceExtents> {
        self.letters.face_extents(font_family, ea)
    }

    fn text_face_extents(&self, text: &str, props: &RunProperties) -> Vec<FaceExtents> {
        self.letters.text_face_extents(text, props)
    }
}
