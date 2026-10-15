//! An equation set in Cambria Math and read back: the glyphs and the outlines they come
//! from.

use super::*;

/// One equation set at `size`, and the face it was set with.
pub(super) struct Set<'a> {
    pub(super) glyphs: Vec<Glyph>,
    pub(super) width: f64,
    pub(super) outlines: Face<'a>,
}

pub(super) fn set<'a>(bytes: &'a [u8], body: &str, size: f64) -> Set<'a> {
    set_omml(bytes, &o_math(body), size)
}

/// `body` set inline, as an equation in a line of text is.
pub(super) fn set_inline<'a>(bytes: &'a [u8], body: &str, size: f64) -> Set<'a> {
    set_omml(bytes, &slideglance_math::inline_omml(&o_math(body)), size)
}

pub(super) fn set_omml<'a>(bytes: &'a [u8], omml: &str, size: f64) -> Set<'a> {
    let index = math_index(bytes);
    let face = MathFace::new(bytes, index).expect("the face parses");
    let typeset = typeset_omml_with(
        omml,
        TypesetOptions {
            font_size_pt: size,
            max_width_pt: None,
        },
        &face,
    )
    .expect("the equation typesets");
    Set {
        glyphs: typeset
            .drawables
            .into_iter()
            .filter_map(|d| match d {
                Drawable::Glyph(g) => Some(g),
                Drawable::Rule(_) | Drawable::Line(_) => None,
            })
            .collect(),
        width: typeset.width,
        outlines: Face::parse(bytes, index).expect("the face parses"),
    }
}

impl Set<'_> {
    /// The glyph drawing `c`, the first one in drawing order.
    pub(super) fn glyph(&self, c: char) -> &Glyph {
        let id = self
            .outlines
            .glyph_index(c)
            .expect("the face maps the character")
            .0;
        self.glyphs
            .iter()
            .find(|g| g.id == id)
            .unwrap_or_else(|| panic!("no {c} among {:?}", self.ids()))
    }

    /// The glyph drawing `c` whose origin is furthest right.
    pub(super) fn last(&self, c: char) -> &Glyph {
        let id = self
            .outlines
            .glyph_index(c)
            .expect("the face maps the character")
            .0;
        self.glyphs
            .iter()
            .filter(|g| g.id == id)
            .max_by(|a, b| a.x.total_cmp(&b.x))
            .unwrap_or_else(|| panic!("no {c} among {:?}", self.ids()))
    }

    pub(super) fn ids(&self) -> Vec<u16> {
        self.glyphs.iter().map(|g| g.id).collect()
    }

    /// The ink of `glyph`, top and bottom in points, y down.
    pub(super) fn ink(&self, glyph: &Glyph) -> (f64, f64) {
        let rect = self
            .outlines
            .glyph_bounding_box(GlyphId(glyph.id))
            .expect("the glyph inks");
        let upem = f64::from(self.outlines.units_per_em());
        (
            glyph.y - f64::from(rect.y_max) / upem * glyph.size,
            glyph.y - f64::from(rect.y_min) / upem * glyph.size,
        )
    }

    /// The math axis, in points above the baseline.
    pub(super) fn axis(&self, size: f64) -> f64 {
        let constants = self
            .outlines
            .tables()
            .math
            .and_then(|m| m.constants)
            .expect("the face has MATH constants");
        f64::from(constants.axis_height().value) / f64::from(self.outlines.units_per_em()) * size
    }
}

/// The ink height in points of the opening fence, the first glyph.
pub(super) fn fence_height(s: &Set) -> f64 {
    let (top, bottom) = s.ink(&s.glyphs[0]);
    bottom - top
}
