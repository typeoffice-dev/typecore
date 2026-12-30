//! Into how many intervals an automatic scale divides its axis at most: as many as the labels of the axis
//! leave room for.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `scales`: scatter, column, bar and
//! bubble charts whose axes were 60 to 700 pt long, their labels of 10, 18 and 28 pt in three faces, level and
//! turned, each chart asking one count of its axis.

use super::MAX_INTERVALS;

/// How many digits wide the scale takes the label of a number to be, whatever the axis writes.
pub(crate) const LABEL_DIGITS: f64 = 7.5;

/// How many labels standing over one another up an axis, or on end along one, leave their room free.
const LABELS_FREE: f64 = 2.0;

/// How far a label is turned that takes its axis by its width and not by its line, or the other way round.
const HALFWAY: f64 = 45.0;
const UPRIGHT: f64 = 90.0;

/// The lengths the value axes of a chart choose their automatic units by, px: of the one across the plot and
/// of the one up it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ScaleRoom {
    pub across: f64,
    pub up: f64,
}

impl ScaleRoom {
    /// That of a chart that is not laid out: no axis runs out of room.
    pub(crate) const UNBOUNDED: Self = Self {
        across: f64::INFINITY,
        up: f64::INFINITY,
    };
}

/// The label of a number as the scale of its axis reckons with it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ScaleLabel {
    /// Its width, px: [`LABEL_DIGITS`] digits.
    pub width: f64,
    /// The height of its line with the gap its face states under one, px.
    pub line: f64,
    /// How far it is turned, degrees.
    pub turn: f64,
}

impl ScaleLabel {
    /// The most intervals an axis of `length` px is divided into: the lengths of its label that lie end to end
    /// in it, two of them left free where labels stand over one another.
    ///
    /// A label turned short of halfway takes what its line and its width reach along the axis, one turned
    /// further what they reach across it, but one on end its width up an axis and its line along one. Labels
    /// turned further than halfway along an axis are taken as those turned less than halfway up one are.
    pub(crate) fn intervals(self, length: f64, across: bool) -> u32 {
        let turn = self.turn.abs().min(UPRIGHT);
        let (sin, cos) = libm::sincos(turn.to_radians());
        let stacked = (self.width * sin + self.line * cos, LABELS_FREE);
        let abreast = (self.width * cos + self.line * sin, 0.0);
        let (pitch, free) = match (across, turn >= UPRIGHT) {
            (true, true) => (self.line, LABELS_FREE),
            (false, true) => (self.width, 0.0),
            (true, false) if turn <= HALFWAY => abreast,
            (false, false) if turn >= HALFWAY => abreast,
            _ => stacked,
        };
        let count = (length / pitch + 1e-9).floor() - free;
        if count.is_nan() {
            return 1;
        }
        count.clamp(1.0, MAX_INTERVALS) as u32
    }
}

#[cfg(test)]
mod tests;
