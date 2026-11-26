//! What the editing operations take and answer: places, ranges, carets,
//! the boxes a selection covers and the underline of a composition.

use slideglance_draw::{Point, Rect};

use crate::writing::Direction;

/// Which side of a place a caret leans to where the place is two places on
/// the screen: the end of one line and the start of the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Affinity {
    /// With the character after it: the start of the next line.
    #[default]
    Downstream,
    /// With the character before it: the end of the line it wraps after.
    Upstream,
}

/// A place between two characters of a body: before character `offset` of
/// paragraph `paragraph`, both counted from 0 in characters as the body
/// states them (an edit addresses them so).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextPos {
    pub paragraph: usize,
    pub offset: usize,
    pub affinity: Affinity,
}

impl TextPos {
    /// The place before `offset` of `paragraph`, leaning downstream.
    #[must_use]
    pub fn new(paragraph: usize, offset: usize) -> Self {
        Self {
            paragraph,
            offset,
            affinity: Affinity::Downstream,
        }
    }

    /// The place, leaning to `affinity`.
    #[must_use]
    pub fn leaning(self, affinity: Affinity) -> Self {
        Self { affinity, ..self }
    }

    /// The paragraph and offset, which order places in the text.
    fn key(self) -> (usize, usize) {
        (self.paragraph, self.offset)
    }
}

/// A range of a body's characters, from `start` up to `end` (left out),
/// `start` never after `end`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextSpan {
    pub start: TextPos,
    pub end: TextPos,
}

impl TextSpan {
    /// The range between two places, in either order.
    #[must_use]
    pub fn between(a: TextPos, b: TextPos) -> Self {
        if a.key() <= b.key() {
            Self { start: a, end: b }
        } else {
            Self { start: b, end: a }
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.start.key() == self.end.key()
    }

    /// Whether the character `offset` of `paragraph` is in the range.
    #[must_use]
    pub fn holds(&self, paragraph: usize, offset: usize) -> bool {
        let at = (paragraph, offset);
        self.start.key() <= at && at < self.end.key()
    }
}

/// A caret: a line of no width across its line's strip, `from` on the
/// strip's edge that a horizontal line's top (a vertical line's left)
/// lies on, `to` on the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caret {
    pub from: Point,
    pub to: Point,
    /// The direction of the character the caret leans to.
    pub direction: Direction,
}

impl Caret {
    /// The box covering the caret: what an input method places its
    /// candidate window beside (egui's `IMEOutput::cursor_rect`).
    #[must_use]
    pub fn rect(&self) -> Rect {
        Rect::covering([self.from, self.to]).unwrap_or_else(|| Rect::new(0.0, 0.0, 0.0, 0.0))
    }
}

/// Four corners of a box, in order around it: a selection's box on a
/// slide, turned with the shape it is in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub corners: [Point; 4],
}

impl Quad {
    /// The quad of an upright box.
    #[must_use]
    pub fn of(rect: Rect) -> Self {
        Self {
            corners: rect.corners(),
        }
    }

    /// The upright box covering it.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        Rect::covering(self.corners).unwrap_or_else(|| Rect::new(0.0, 0.0, 0.0, 0.0))
    }
}

/// The box a selection covers on one line, over characters of one
/// direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionRect {
    pub quad: Quad,
    /// The line it is on, counted over the body's lines in drawing order.
    pub line: usize,
    pub direction: Direction,
}

/// One segment of the line an input method's composition is underlined
/// with, along one line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompositionMark {
    pub from: Point,
    pub to: Point,
    /// Whether it underlines the clause being converted, which is drawn
    /// thicker than the rest of the composition.
    pub active: bool,
}
