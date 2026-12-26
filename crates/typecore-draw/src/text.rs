//! Glyph runs: the glyphs `typeslides-text` placed, drawn where it placed
//! them.
//!
//! A run is never shaped again. `typeslides-render` builds each run from a
//! settled line's `LineGlyph`s (`typeslides-text`'s `line_glyphs`): each
//! line glyph names the face and the shaped glyphs of the cluster it starts
//! (`LineGlyph::drawn`), so a run holds the line glyphs one face draws, a
//! glyph's id is the shaper's, its `x` the line glyph's `x` plus its place in
//! the cluster, its `cluster` the line glyph's `offset` taken from the run's
//! first character, and the run's `text` the line glyphs' characters. A face
//! is named by [`FaceId`], an index into the display list's face table,
//! because this crate sits beside `typecore-font` and holds no font of its
//! own.

use std::fmt;

use crate::error::{DrawError, finite, positive};
use crate::geom::Point;
use crate::node::Link;
use crate::style::{Fill, Stroke};

/// A face in a display list's face table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FaceId(u32);

impl FaceId {
    /// The id of the face at `index` in the face table.
    pub(crate) fn from_index(index: usize) -> Option<Self> {
        u32::try_from(index).ok().map(Self)
    }

    /// The face's index in the display list's face table.
    #[must_use]
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A face as a backend finds it: the family name and the style the font
/// set resolved it to.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FaceRef {
    /// The family name, as the font set registers it.
    pub family: String,
    /// The weight, from 100 to 900; 400 is regular, 700 bold.
    pub weight: u16,
    /// True for the italic face.
    pub italic: bool,
}

/// One glyph of a run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    /// The glyph's id in the run's face.
    pub id: u16,
    /// The first character of the run's text this glyph draws, counted in
    /// characters from the run's start.
    pub cluster: usize,
    /// The glyph's origin on the baseline, in px from the run's origin
    /// along the baseline.
    pub x: f64,
    /// The glyph's shift off the baseline, in px, downwards positive: a
    /// superscript is negative.
    pub y: f64,
    /// How far the next glyph starts from this one, in px.
    pub advance: f64,
    /// A turn of the glyph about its origin, in degrees clockwise: a glyph
    /// set along a curve (SVG's `<textPath>`) or upright in vertical text.
    pub rotate: f64,
}

/// Glyphs of one face at one size, on one baseline.
///
/// Invariants, checked by [`GlyphRun::new`]: the size is above zero, the
/// origin and every glyph's numbers are finite, and every glyph's cluster
/// names a character of the run's text. Whether the face is in the display
/// list is checked by the display list's `validate`.
#[derive(Clone, PartialEq)]
pub struct GlyphRun {
    face: FaceId,
    size: f64,
    origin: Point,
    text: String,
    glyphs: Vec<Glyph>,
    /// The fill of the glyphs.
    pub fill: Option<Fill>,
    /// The outline of the glyphs.
    pub stroke: Option<Stroke>,
    /// Where a click on the glyphs goes (a run's `a:rPr` `a:hlinkClick`);
    /// `None` for none.
    pub link: Option<Link>,
    /// Where the pointer coming onto the glyphs goes (a run's `a:rPr` `a:hlinkMouseOver`);
    /// `None` for none. A backend writes none.
    pub hover: Option<Link>,
    /// Whether a backend that keeps a page's characters beside its outlines (a PDF's text
    /// layer, an SVG path's label) keeps this run's. False for text drawn as shapes only, as
    /// PowerPoint draws a body stating `forceAA`; the outlines are drawn either way.
    pub text_layer: bool,
}

/// The run's fields; `hover` only when there is one and `text_layer` only when false, so a run drawn as every run was before the
/// field existed prints as it did, and a printed display list hashes the same
/// (`typeslides-doc`'s `library_versions` test holds published designs to those hashes).
impl fmt::Debug for GlyphRun {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = f.debug_struct("GlyphRun");
        out.field("face", &self.face)
            .field("size", &self.size)
            .field("origin", &self.origin)
            .field("text", &self.text)
            .field("glyphs", &self.glyphs)
            .field("fill", &self.fill)
            .field("stroke", &self.stroke)
            .field("link", &self.link);
        if self.hover.is_some() {
            out.field("hover", &self.hover);
        }
        if !self.text_layer {
            out.field("text_layer", &self.text_layer);
        }
        out.finish()
    }
}

impl GlyphRun {
    /// The run of `glyphs` drawing `text` in `face` at `size` px, its
    /// baseline starting at `origin`.
    ///
    /// # Errors
    ///
    /// [`DrawError::NotPositive`], [`DrawError::NotFinite`] or
    /// [`DrawError::ClusterOutOfRange`] when an invariant does not hold.
    pub fn new(
        face: FaceId,
        size: f64,
        origin: Point,
        text: String,
        glyphs: Vec<Glyph>,
    ) -> Result<Self, DrawError> {
        positive(size, "a font size")?;
        if !origin.is_finite() {
            return Err(DrawError::NotFinite("a run's origin"));
        }
        let chars = text.chars().count();
        for (index, glyph) in glyphs.iter().enumerate() {
            for v in [glyph.x, glyph.y, glyph.advance, glyph.rotate] {
                finite(v, "a glyph's position")?;
            }
            if glyph.cluster >= chars {
                return Err(DrawError::ClusterOutOfRange {
                    glyph: index,
                    cluster: glyph.cluster,
                });
            }
        }
        Ok(Self {
            face,
            size,
            origin,
            text,
            glyphs,
            fill: None,
            stroke: None,
            link: None,
            hover: None,
            text_layer: true,
        })
    }

    /// The face the glyphs are drawn in.
    #[must_use]
    pub fn face(&self) -> FaceId {
        self.face
    }

    /// The font size, in px.
    #[must_use]
    pub fn size(&self) -> f64 {
        self.size
    }

    /// Where the baseline starts.
    #[must_use]
    pub fn origin(&self) -> Point {
        self.origin
    }

    /// The characters the glyphs draw, for a backend that writes text a
    /// reader can select or search (SVG, PDF).
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The glyphs, in drawing order.
    #[must_use]
    pub fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyph(cluster: usize, x: f64) -> Glyph {
        Glyph {
            id: 36,
            cluster,
            x,
            y: 0.0,
            advance: 7.0,
            rotate: 0.0,
        }
    }

    fn face() -> FaceId {
        FaceId::from_index(0).expect("small")
    }

    #[test]
    fn every_cluster_names_a_character_of_the_text() {
        let ok = GlyphRun::new(
            face(),
            12.0,
            Point::new(0.0, 10.0),
            String::from("ab"),
            vec![glyph(0, 0.0), glyph(1, 7.0)],
        );
        assert!(ok.is_ok());
        let past = GlyphRun::new(
            face(),
            12.0,
            Point::new(0.0, 10.0),
            String::from("ab"),
            vec![glyph(0, 0.0), glyph(2, 7.0)],
        );
        assert_eq!(
            past,
            Err(DrawError::ClusterOutOfRange {
                glyph: 1,
                cluster: 2
            })
        );
    }

    #[test]
    fn clusters_count_characters_not_bytes() {
        // Two Hangul syllables are six bytes and two characters.
        let run = GlyphRun::new(
            face(),
            12.0,
            Point::new(0.0, 10.0),
            String::from("\u{AC00}\u{B098}"),
            vec![glyph(0, 0.0), glyph(1, 12.0)],
        );
        assert!(run.is_ok());
        let past = GlyphRun::new(
            face(),
            12.0,
            Point::new(0.0, 10.0),
            String::from("\u{AC00}\u{B098}"),
            vec![glyph(5, 0.0)],
        );
        assert!(past.is_err());
    }

    #[test]
    fn a_run_has_a_size_above_zero_and_finite_positions() {
        let make = |size: f64, x: f64| {
            GlyphRun::new(
                face(),
                size,
                Point::new(0.0, 0.0),
                String::from("a"),
                vec![glyph(0, x)],
            )
        };
        assert_eq!(make(0.0, 0.0), Err(DrawError::NotPositive("a font size")));
        assert_eq!(
            make(12.0, f64::NAN),
            Err(DrawError::NotFinite("a glyph's position"))
        );
        assert!(make(12.0, 3.0).is_ok());
    }
}
