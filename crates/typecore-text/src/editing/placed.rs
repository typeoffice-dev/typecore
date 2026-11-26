//! A body's answers on the slide: points taken back into its frame and
//! carets, boxes and underlines carried out of it by the map its element
//! places it with, so a turned or scaled shape's caret leans with it.

use slideglance_draw::{Affine, Point};

use super::moves::{Cursor, Heading, Unit};
use super::{Caret, CompositionMark, EditBody, Quad, SelectionRect, TextPos, TextSpan};
use crate::writing::Writing;

/// An [`EditBody`] and the map from its frame into the space it is placed
/// in.
#[derive(Clone, Copy, Debug)]
pub struct Placed<'b> {
    body: &'b EditBody,
    at: Affine,
    back: Option<Affine>,
}

impl<'b> Placed<'b> {
    pub(super) fn new(body: &'b EditBody, at: Affine) -> Self {
        Self {
            body,
            at,
            back: at.inverse(),
        }
    }

    /// The body itself, answering in its frame.
    #[must_use]
    pub fn body(&self) -> &'b EditBody {
        self.body
    }

    /// The map from the body's frame into the space it is placed in.
    #[must_use]
    pub fn at(&self) -> Affine {
        self.at
    }

    #[must_use]
    pub fn writing(&self) -> Writing {
        self.body.writing()
    }

    /// [`EditBody::hit`] for a point in the placed space; the body's start
    /// where the map cannot be undone (a shape scaled to nothing).
    #[must_use]
    pub fn hit(&self, at: Point) -> TextPos {
        match self.back {
            Some(back) => self.body.hit(back.apply(at)),
            None => self.body.start(),
        }
    }

    /// [`EditBody::caret`], placed.
    #[must_use]
    pub fn caret(&self, pos: TextPos) -> Option<Caret> {
        self.body.caret(pos).map(|c| Caret {
            from: self.at.apply(c.from),
            to: self.at.apply(c.to),
            direction: c.direction,
        })
    }

    /// [`EditBody::selection_rects`], each box carried out as its four
    /// corners.
    #[must_use]
    pub fn selection_rects(&self, range: TextSpan) -> Vec<SelectionRect> {
        self.body
            .selection_rects(range)
            .into_iter()
            .map(|r| SelectionRect {
                quad: Quad {
                    corners: r.quad.corners.map(|p| self.at.apply(p)),
                },
                ..r
            })
            .collect()
    }

    /// [`EditBody::composition_marks`], placed.
    #[must_use]
    pub fn composition_marks(
        &self,
        range: TextSpan,
        active: Option<TextSpan>,
    ) -> Vec<CompositionMark> {
        self.body
            .composition_marks(range, active)
            .into_iter()
            .map(|m| CompositionMark {
                from: self.at.apply(m.from),
                to: self.at.apply(m.to),
                active: m.active,
            })
            .collect()
    }

    /// [`EditBody::move_caret`]: a move reads no coordinate of the placed
    /// space, its goal along the line being kept in the frame's px.
    #[must_use]
    pub fn move_caret(&self, from: Cursor, unit: Unit, heading: Heading) -> Cursor {
        self.body.move_caret(from, unit, heading)
    }

    #[must_use]
    pub fn word_at(&self, pos: TextPos) -> TextSpan {
        self.body.word_at(pos)
    }

    #[must_use]
    pub fn text(&self, span: TextSpan) -> String {
        self.body.text(span)
    }

    #[must_use]
    pub fn paragraph_at(&self, pos: TextPos) -> TextSpan {
        self.body.paragraph_at(pos)
    }

    #[must_use]
    pub fn surrounding(&self, pos: TextPos, before: usize, after: usize) -> TextSpan {
        self.body.surrounding(pos, before, after)
    }
}
