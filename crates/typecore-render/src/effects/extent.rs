//! The boxes a copy of an element is laid by: the one it is turned over, scaled and sheared about,
//! and the one a reflection's fade runs across.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/reflections`: shapes, pictures, lines and
//! groups, their boxes read off the pictures its PDF export lays for the reflections.

use typecore_draw::{Affine, Path, Rect};

use crate::error::RenderError;
use crate::fill::tight_bounds;
use crate::geometry::{Drawn, Geometry};
use crate::transform::Frame;

/// A path of an element's outline.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    pub path: Path,
    /// How far the element's line reaches past the path, in px.
    pub outside: f64,
}

impl Outline {
    /// The outline mapped by `at`.
    pub(super) fn mapped(&self, at: Affine) -> Self {
        let (across, down) = at.axis_scales();
        Self {
            path: self.path.transformed(at),
            outside: self.outside * (across * down).sqrt(),
        }
    }

    fn bounds(&self) -> Rect {
        grown(tight_bounds(&self.path), self.outside)
    }
}

/// An element as its effects take it, in its own space.
#[derive(Debug, Clone)]
pub struct Extent<'a> {
    pub frame: &'a Frame,
    /// The element's outline, whether it is painted or not; none for one whose outline is its box.
    ///
    /// A copy is laid about a point of the box round it with the part of the line that lies outside
    /// it: over a path in the upper half of its shape's box, a shadow turned over at `bl` began at
    /// the path's foot, and over a rectangle outlined with 24 pt, 12 pt under the rectangle.
    pub outlines: Vec<Outline>,
    /// What the lines of its words cover ([`crate::text::DrawnText::reach`]).
    pub words: Option<Rect>,
}

impl<'a> From<&'a Frame> for Extent<'a> {
    /// An element without words whose outline is its box.
    fn from(frame: &'a Frame) -> Self {
        Self {
            frame,
            outlines: Vec::new(),
            words: None,
        }
    }
}

impl<'a> Extent<'a> {
    /// The element of `geometry`, or of its box where it has none, whose line reaches `outside`
    /// px past it.
    pub fn of(
        frame: &'a Frame,
        geometry: Option<&Geometry>,
        outside: f64,
    ) -> Result<Self, RenderError> {
        let paths = match geometry {
            None => Vec::new(),
            Some(geometry) => match geometry.drawn(frame.w, frame.h, true)? {
                Drawn::Single(path) => vec![path],
                Drawn::Layers { fills, strokes } => fills
                    .into_iter()
                    .map(|(path, _)| path)
                    .chain(strokes)
                    .collect(),
            },
        };
        let paths = if paths.is_empty() {
            vec![Path::rect(Rect::new(0.0, 0.0, frame.w, frame.h))?]
        } else {
            paths
        };
        let outline = |path| Outline { path, outside };
        Ok(Self {
            outlines: paths.into_iter().map(outline).collect(),
            ..Self::from(frame)
        })
    }

    /// Maps the element's outline by `at`.
    pub fn outlined_by(&mut self, at: Affine) {
        for outline in &mut self.outlines {
            *outline = outline.mapped(at);
        }
    }

    /// The box round the outline and its line in the space `at` maps the element into.
    pub(super) fn outline(&self, at: Affine) -> Rect {
        self.outlines
            .iter()
            .map(|outline| outline.mapped(at).bounds())
            .reduce(Rect::union)
            .unwrap_or_else(|| at.covering(Rect::new(0.0, 0.0, self.frame.w, self.frame.h)))
    }

    /// The box the fade of a reflection `2 * gap` px away runs across in the space `page` maps the
    /// element into: the outline down to the line it is turned over about, together with the words
    /// and with what the element's other effects add to them. PowerPoint 16.114 took neither the
    /// words nor a glow further down for the distance: under a box 60 pt high whose words ran 105 pt
    /// past it, a fade 130 pt away began at the last line's foot, and round a box with a glow of
    /// 10 pt, 80 pt away, 40 pt under the box (`testing/powerpoint-probes/reflections`).
    pub(super) fn faded(&self, page: Affine, lit: &Lit, gap: f64) -> Rect {
        let covered = |at: Affine, by: f64, glow: f64, words: bool| {
            let outline = grown(self.outline(at), glow);
            let words = self.words.filter(|_| words).map(|w| at.covering(w));
            grown(words.map_or(outline, |words| outline.union(words)), by)
        };
        let mut led = self.outline(page);
        led.height += gap;
        lit.shadows
            .iter()
            .map(|cast| covered(page.then(cast.at), cast.blur, cast.glow, cast.words))
            .fold(covered(page, 0.0, lit.glow, true), Rect::union)
            .union(led)
    }
}

/// How far the glow and the shadows a reflection turns over with the element reach.
///
/// PowerPoint 16.114 ran the fade over a glow of 10 pt from 10 pt outside the outline of a filled
/// box, and over a shadow 20 pt under it, blurred by 20 pt, from 40 pt under it; round words a glow
/// added nothing and a shadow its offset (`testing/powerpoint-probes/reflections`,
/// `reflected-effects`).
#[derive(Debug, Default)]
pub(super) struct Lit {
    /// The radius of the glow, in px.
    pub glow: f64,
    pub shadows: Vec<LitShadow>,
}

/// A shadow turned over with its element.
#[derive(Debug)]
pub(super) struct LitShadow {
    /// The shadow's map in the element's space.
    pub at: Affine,
    /// The radius of its blur, in px.
    pub blur: f64,
    /// The radius of the glow that casts it, in px.
    pub glow: f64,
    /// Whether the element's words cast it.
    pub words: bool,
}

/// `b` with `by` px more on every side.
pub(super) fn grown(b: Rect, by: f64) -> Rect {
    Rect::new(b.x - by, b.y - by, b.width + 2.0 * by, b.height + 2.0 * by)
}
