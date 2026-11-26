//! The theme a build unit draws with: its colour, font and format schemes after every
//! override, and its colour map. A theme is data a drawer reads without the inheritance
//! that chose it; the product's inheritance gives a build unit's.

use super::fonts::{self, Typeface};
use crate::schema::a;

/// The schemes and colour map one build unit draws with.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Theme<'a> {
    pub colors: Option<&'a a::ColorScheme>,
    pub fonts: Option<&'a a::FontScheme>,
    pub formats: Option<&'a a::StyleMatrix>,
    pub color_map: Option<&'a a::ColorMapping>,
}

impl<'a> Theme<'a> {
    /// A stated face, a theme token resolved against the font scheme for a run in `lang`.
    pub fn typeface(&self, font: &'a a::TextFont, lang: Option<&str>) -> Option<Typeface<'a>> {
        fonts::stated(font, self.fonts, lang)
    }
}
