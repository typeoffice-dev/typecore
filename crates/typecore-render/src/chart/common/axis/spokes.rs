//! The names of a radar chart's categories at the ends of its spokes.

use typecore_draw::Item;
use typecore_text::drawn::label::Anchor;

use super::names::{AxisText, turned_extent};
use crate::chart::common::breaks::NameLine;
use crate::chart::common::effects::clipped_to;
use crate::chart::context::Chart;
use crate::chart::scale::Rect;
use crate::error::RenderError;

/// The side of a spoke's end the box of its name stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AtSpoke {
    Over,
    Right,
    Under,
    Left,
}

impl AtSpoke {
    /// The side of spoke `spoke` of `spokes`, the first of which runs straight up and the others round
    /// from it: over and under a spoke that runs straight up and down, beside every other.
    pub(crate) fn of(spoke: usize, spokes: usize, anticlockwise: bool) -> Self {
        if spoke == 0 {
            Self::Over
        } else if 2 * spoke == spokes {
            Self::Under
        } else if (2 * spoke < spokes) != anticlockwise {
            Self::Right
        } else {
            Self::Left
        }
    }
}

impl AxisText {
    /// The lines of one name, turned by `turn`, whose spoke ends at `(x, y)`, in a chart's frame `frame`
    /// px.
    ///
    /// The box round the lines, as they are turned and [`AxisText::over_line`] higher, stands with its
    /// side or its middle at the end of the spoke, the lines at the top of it and centred in one
    /// another. What reaches past the frame is cut there, and lines past it are not drawn
    /// (`testing/powerpoint-probes/chart-drawing`, `radars`).
    pub(crate) fn set_at_spoke(
        &self,
        chart: &Chart<'_, '_>,
        (turn, lines): (f64, &[NameLine]),
        (x, y): (f64, f64),
        side: AtSpoke,
        frame: (f64, f64),
    ) -> Result<Vec<Item>, RenderError> {
        let stood = self.stood(chart, lines);
        let deep: f64 = stood.iter().map(|(high, _)| high).sum();
        let widest = self.widest_of(chart, lines);
        let (across, up) = turned_extent(turn, widest, deep);
        let over = self.over_line();
        let (x, y) = match side {
            AtSpoke::Over => (x, y - over - up / 2.0),
            AtSpoke::Under => (x, y + up / 2.0),
            AtSpoke::Right => (x + across / 2.0, y - over / 2.0),
            AtSpoke::Left => (x - across / 2.0, y - over / 2.0),
        };
        let level = turn.abs() < f64::EPSILON;
        let about = (!level).then_some((turn, x, y));
        let first = y - deep / 2.0;
        let mut top = first;
        let mut items = Vec::new();
        for (line, (high, under)) in lines.iter().zip(stood) {
            if !level || (top + high > 0.0 && top < frame.1) {
                items.extend(self.one_line(
                    chart,
                    (line, widest),
                    (x, first + under),
                    Anchor::Middle,
                    about,
                )?);
            }
            top += high;
        }
        cut_at_frame(items, (x, y), (across / 2.0, up / 2.0), frame)
    }
}

/// `items`, which reach `half` px to both sides of `(x, y)`, in a frame `frame` px: cut at its sides
/// where they reach past one, and none where they stand past it.
pub(crate) fn cut_at_frame(
    items: Vec<Item>,
    (x, y): (f64, f64),
    half: (f64, f64),
    frame: (f64, f64),
) -> Result<Vec<Item>, RenderError> {
    let past = |at: f64, half: f64, length: f64| at + half <= 0.0 || at - half >= length;
    let within = |at: f64, half: f64, length: f64| at - half >= 0.0 && at + half <= length;
    if past(x, half.0, frame.0) || past(y, half.1, frame.1) {
        Ok(Vec::new())
    } else if within(x, half.0, frame.0) && within(y, half.1, frame.1) {
        Ok(items)
    } else {
        clipped_to(items, Rect::new(0.0, 0.0, frame.0, frame.1))
    }
}
