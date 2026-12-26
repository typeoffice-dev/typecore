//! The letters of the slides the tests of 3D charts compare with, as wide as PowerPoint 16.114 for Mac
//! set them.

use typecore_font::text_measurer::{FaceExtents, FontStyle, TextMeasurer};

use super::probe::ProbeFaces;

/// The px of a point.
pub(super) const PX: f64 = 4.0 / 3.0;

/// The advances of the letters the slides use, in thousandths of the em, in Calibri and Arial.
const ADVANCES: [(char, f64, f64); 41] = [
    (' ', 226.0, 278.0),
    ('-', 306.0, 333.0),
    ('0', 507.0, 556.0),
    ('1', 507.0, 556.0),
    ('2', 507.0, 556.0),
    ('3', 507.0, 556.0),
    ('4', 507.0, 556.0),
    ('5', 507.0, 556.0),
    ('6', 507.0, 556.0),
    ('7', 507.0, 556.0),
    ('8', 507.0, 556.0),
    ('9', 507.0, 556.0),
    ('C', 533.0, 722.0),
    ('I', 252.0, 278.0),
    ('M', 855.0, 833.0),
    ('Q', 673.0, 778.0),
    ('R', 543.0, 722.0),
    ('S', 459.0, 667.0),
    ('T', 487.0, 611.0),
    ('V', 567.0, 667.0),
    ('a', 479.0, 556.0),
    ('b', 525.0, 556.0),
    ('c', 423.0, 500.0),
    ('d', 525.0, 556.0),
    ('e', 498.0, 556.0),
    ('f', 305.0, 278.0),
    ('g', 471.0, 556.0),
    ('h', 525.0, 556.0),
    ('i', 229.0, 222.0),
    ('l', 229.0, 222.0),
    ('m', 799.0, 833.0),
    ('n', 525.0, 556.0),
    ('o', 527.0, 556.0),
    ('r', 349.0, 333.0),
    ('s', 391.0, 500.0),
    ('t', 335.0, 278.0),
    ('u', 525.0, 556.0),
    ('w', 715.0, 722.0),
    ('y', 453.0, 500.0),
    ('z', 395.0, 500.0),
    ('…', 690.0, 1000.0),
];

/// The probe faces' vertical metrics with the advances of the letters these slides use.
pub(super) struct Faces;

impl TextMeasurer for Faces {
    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        _: FontStyle,
        font_family: Option<&str>,
        _: Option<&str>,
    ) -> f64 {
        let em: f64 = text
            .chars()
            .map(|c| {
                let (_, calibri, arial) = ADVANCES
                    .iter()
                    .find(|(letter, ..)| *letter == c)
                    .unwrap_or_else(|| panic!("no advance for {c:?}"));
                if font_family == Some("Arial") {
                    *arial
                } else {
                    *calibri
                }
            })
            .sum();
        em / 1000.0 * font_size_pt * PX
    }

    fn get_line_height_ratio(&self, font_family: Option<&str>, ea: Option<&str>) -> f64 {
        ProbeFaces.get_line_height_ratio(font_family, ea)
    }

    fn get_ascender_ratio(&self, font_family: Option<&str>, ea: Option<&str>) -> f64 {
        ProbeFaces.get_ascender_ratio(font_family, ea)
    }

    fn face_extents(&self, font_family: Option<&str>, ea: Option<&str>) -> Option<FaceExtents> {
        ProbeFaces.face_extents(font_family, ea)
    }
}
