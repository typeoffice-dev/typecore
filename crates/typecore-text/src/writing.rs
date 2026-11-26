//! Which way a body's words run in its frame: the axis its lines lie
//! along, where each next line stands, and the direction its characters
//! read in, which a caret, a selection and the arrow keys follow.

use slideglance_font::text_model::TextVerticalType;

/// A way across the frame, as it is drawn: `Down` is toward the frame's
/// bottom edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Toward {
    Right,
    Left,
    Down,
    Up,
}

impl Toward {
    /// Whether it runs down or up the frame rather than across.
    #[must_use]
    pub fn is_vertical(self) -> bool {
        matches!(self, Self::Down | Self::Up)
    }

    /// `+1` toward larger coordinates on its axis (right, down), `-1`
    /// toward smaller.
    #[must_use]
    pub fn sign(self) -> f64 {
        match self {
            Self::Right | Self::Down => 1.0,
            Self::Left | Self::Up => -1.0,
        }
    }
}

/// The axis a body's lines lie along.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    /// Lines across the frame, each below the last.
    Horizontal,
    /// Lines down (or up) the frame, side by side.
    Vertical,
}

/// The direction characters read in: a right-to-left run (Arabic,
/// Hebrew) or paragraph, or any other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Direction {
    #[default]
    LeftToRight,
    RightToLeft,
}

impl Direction {
    /// The direction of a character at the embedding level `level`.
    #[must_use]
    pub fn of_level(level: u8) -> Self {
        if level % 2 == 1 {
            Self::RightToLeft
        } else {
            Self::LeftToRight
        }
    }

    #[must_use]
    pub fn is_rtl(self) -> bool {
        self == Self::RightToLeft
    }
}

/// How a body's words run in its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Writing {
    /// Where a left-to-right character's successor stands on its line:
    /// right across a horizontal line, down a `vert`, `eaVert`,
    /// `mongolianVert` or stacked one, up a `vert270` one.
    pub forward: Toward,
    /// Where each next line stands: down a horizontal body, left of the
    /// last in a `vert`, `eaVert` or `wordArtVertRtl` body, right of it
    /// in a `vert270`, `mongolianVert` or `wordArtVert` one.
    pub lines: Toward,
    /// The base direction of the body's first paragraph: `@rtl`, or the
    /// direction of its first strong character (rules P2 and P3).
    pub direction: Direction,
}

impl Writing {
    /// How a body set `vert` whose first paragraph reads `direction` runs.
    #[must_use]
    pub fn of(vert: TextVerticalType, direction: Direction) -> Self {
        let (forward, lines) = match vert {
            TextVerticalType::Vert | TextVerticalType::EaVert => (Toward::Down, Toward::Left),
            TextVerticalType::Vert270 => (Toward::Up, Toward::Right),
            TextVerticalType::MongolianVert | TextVerticalType::WordArtVert => {
                (Toward::Down, Toward::Right)
            }
            TextVerticalType::WordArtVertRtl => (Toward::Down, Toward::Left),
            _ => (Toward::Right, Toward::Down),
        };
        Self {
            forward,
            lines,
            direction,
        }
    }

    /// The axis its lines lie along.
    #[must_use]
    pub fn axis(self) -> Axis {
        if self.forward.is_vertical() {
            Axis::Vertical
        } else {
            Axis::Horizontal
        }
    }

    /// The sign, on the line's axis, of the way a character reading
    /// `direction` advances: a right-to-left character runs against
    /// [`Self::forward`].
    #[must_use]
    pub fn advance_sign(self, direction: Direction) -> f64 {
        match direction {
            Direction::LeftToRight => self.forward.sign(),
            Direction::RightToLeft => -self.forward.sign(),
        }
    }
}

impl Default for Writing {
    fn default() -> Self {
        Self::of(TextVerticalType::Horz, Direction::LeftToRight)
    }
}
