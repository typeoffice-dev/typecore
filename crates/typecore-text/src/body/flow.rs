//! What a request states besides its words: how its words run in the box, and its insets.

use slideglance_font::text_model::{BodyProperties, TextVerticalType};
use slideglance_units::Emu;

use super::EMU_PER_PX;

/// The insets of a text body, in px.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

impl Insets {
    /// The four insets `a:bodyPr` states. A shape whose geometry has its own text
    /// rectangle insets its words further; the caller adds that.
    #[must_use]
    pub fn of_body(body: &BodyProperties) -> Self {
        let px = |e: Emu| e.0 as f64 / EMU_PER_PX;
        Self {
            left: px(body.margin_left),
            right: px(body.margin_right),
            top: px(body.margin_top),
            bottom: px(body.margin_bottom),
        }
    }
}

/// How a request's words run in their box, which decides how they are measured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextFlow {
    /// Lines run across the box and stack down it (`horz`).
    #[default]
    Across,
    /// Lines are turned a quarter (`vert`, `vert270`, `eaVert`, `mongolianVert`): a line
    /// runs down the box, so the column is the box's height, the lines stack across its
    /// width, and each character takes the advance it is drawn with standing in a
    /// column (`slideglance_font`'s `ColumnMeasurer`).
    Turned,
    /// Characters stand one under another in columns (`wordArtVert`,
    /// `wordArtVertRtl`): measured as the drawing places them
    /// ([`crate::drawn::stacked`]), a column as long as the box is tall and the
    /// columns side by side across it.
    Stacked,
}

impl TextFlow {
    /// The flow of a body stating `vert`.
    #[must_use]
    pub fn of(vert: TextVerticalType) -> Self {
        match vert {
            TextVerticalType::Horz => Self::Across,
            TextVerticalType::WordArtVert | TextVerticalType::WordArtVertRtl => Self::Stacked,
            TextVerticalType::Vert
            | TextVerticalType::Vert270
            | TextVerticalType::EaVert
            | TextVerticalType::MongolianVert => Self::Turned,
        }
    }

    /// Whether lines (or columns) run down the box and stack across it: the box's
    /// height is what a line has, and its width is what the lines take together.
    #[must_use]
    pub fn runs_down(self) -> bool {
        self != Self::Across
    }
}
