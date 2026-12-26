//! The boxes a copy of an element is laid by: the one it is turned over, scaled and sheared about,
//! and the one a reflection's fade runs across.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/reflections`: shapes, pictures, lines and
//! groups, their boxes read off the pictures its PDF export lays for the reflections.

use typecore_draw::{Affine, Rect};

use crate::error::RenderError;
use crate::fill::tight_bounds;
use crate::geometry::{Drawn, Geometry};
use crate::transform::Frame;

/// An element as its effects take it, its boxes in its own space.
#[derive(Debug, Clone, Copy)]
pub struct Extent<'a> {
    pub frame: &'a Frame,
    /// What the element's outline covers, whether it is painted or not, with the part of its line
    /// that lies outside it. A copy is laid about a point of it: over a path in the upper half of
    /// its shape's box, a shadow turned over at `bl` began at the path's foot, and over a rectangle
    /// outlined with 24 pt, 12 pt under the rectangle.
    pub outline: Rect,
    /// What the lines of its words cover ([`crate::text::DrawnText::reach`]).
    pub words: Option<Rect>,
}

impl<'a> From<&'a Frame> for Extent<'a> {
    /// An element without words whose outline is its box.
    fn from(frame: &'a Frame) -> Self {
        Self {
            frame,
            outline: Rect::new(0.0, 0.0, frame.w, frame.h),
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
        let mut extent = Self::from(frame);
        if let Some(geometry) = geometry {
            let covered = match geometry.drawn(frame.w, frame.h, true)? {
                Drawn::Single(path) => Some(tight_bounds(&path)),
                Drawn::Layers { fills, strokes } => fills
                    .iter()
                    .map(|(path, _)| path)
                    .chain(&strokes)
                    .map(tight_bounds)
                    .reduce(Rect::union),
            };
            extent.outline = covered.unwrap_or(extent.outline);
        }
        let b = extent.outline;
        extent.outline = Rect::new(
            b.x - outside,
            b.y - outside,
            b.width + 2.0 * outside,
            b.height + 2.0 * outside,
        );
        Ok(extent)
    }

    /// The box a reflection's fade runs across in the space `page` maps the element into: its
    /// outline together with its words.
    pub(super) fn faded(&self, page: Affine) -> Rect {
        let outline = page.covering(self.outline);
        self.words
            .map_or(outline, |words| outline.union(page.covering(words)))
    }
}
