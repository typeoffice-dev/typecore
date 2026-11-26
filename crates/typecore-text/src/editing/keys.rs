//! The arrow keys read through a body's writing: which unit a key moves a
//! caret by and which way, so a canvas routes a key press and decides
//! nothing.

use super::moves::{Heading, Unit};
use crate::writing::{Direction, Toward, Writing};

/// An arrow key, named by the way it points on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Arrow {
    Left,
    Right,
    Up,
    Down,
}

impl Arrow {
    fn toward(self) -> Toward {
        match self {
            Self::Left => Toward::Left,
            Self::Right => Toward::Right,
            Self::Up => Toward::Up,
            Self::Down => Toward::Down,
        }
    }
}

/// What is held with an arrow key, as the Mac reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ArrowModifier {
    #[default]
    None,
    /// Option: a word along the line, a paragraph across lines.
    Word,
    /// Command: the line's edge along it, the body's across lines.
    Edge,
}

impl Writing {
    /// The move an arrow key held with `modifier` makes in a body written
    /// this way. A key along the lines moves within a line (characters, a
    /// word, the line's edge); across the lines, it moves between lines (a
    /// line, a paragraph, the body's edge), forward where it points the
    /// way the lines follow one another. Along a horizontal line the keys
    /// move as the line shows it (left is back in a left-to-right line,
    /// forward in a right-to-left one); along a vertical line the key
    /// pointing where characters advance moves forward.
    #[must_use]
    pub fn arrow(self, arrow: Arrow, modifier: ArrowModifier) -> (Unit, Heading) {
        let toward = arrow.toward();
        if toward.is_vertical() == self.forward.is_vertical() {
            let forward = toward == self.forward;
            if self.forward.is_vertical() {
                let heading = if forward {
                    Heading::Forward
                } else {
                    Heading::Backward
                };
                return match modifier {
                    ArrowModifier::None => (Unit::Grapheme, heading),
                    ArrowModifier::Word => (Unit::Word, heading),
                    ArrowModifier::Edge if forward => (Unit::LineEnd, heading),
                    ArrowModifier::Edge => (Unit::LineStart, heading),
                };
            }
            let heading = if toward == Toward::Right {
                Heading::Right
            } else {
                Heading::Left
            };
            // The line's start is at its left in a left-to-right body.
            let to_end = (toward == Toward::Right) == (self.direction == Direction::LeftToRight);
            return match modifier {
                ArrowModifier::None => (Unit::Grapheme, heading),
                ArrowModifier::Word => (Unit::Word, heading),
                ArrowModifier::Edge if to_end => (Unit::LineEnd, heading),
                ArrowModifier::Edge => (Unit::LineStart, heading),
            };
        }
        let forward = toward == self.lines;
        let heading = if forward {
            Heading::Forward
        } else {
            Heading::Backward
        };
        match modifier {
            ArrowModifier::None => (Unit::Line, heading),
            ArrowModifier::Word => (Unit::Paragraph, heading),
            ArrowModifier::Edge if forward => (Unit::BodyEnd, heading),
            ArrowModifier::Edge => (Unit::BodyStart, heading),
        }
    }
}
