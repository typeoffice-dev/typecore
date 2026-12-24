//! The lengths a drag stops at while a person sizes a layout, an item of one, a gap or a padding.
//! Such a length is written as it is shown, so it stops at whole hundredths of the unit rather
//! than between them; ⇧ takes it on in whole steps.

use crate::place::EMU_PER_PX;

/// The unit a dragged length stops at, which the owner of the canvas names.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    /// How many of the unit a page px is.
    pub per_px: f64,
    /// The finest length a drag stops at, in the unit.
    pub fine: f64,
    /// The step it goes on by with ⇧ held, in the unit.
    pub step: f64,
}

impl Measure {
    /// The length nearest `px` page px a drag stops at, with ⇧ held (`steps`) one a whole number
    /// of steps long.
    #[must_use]
    pub fn rounded(&self, px: f64, steps: bool) -> f64 {
        let unit = if steps { self.step } else { self.fine };
        if self.per_px > 0.0 && unit > 0.0 {
            (px * self.per_px / unit).round() * unit / self.per_px
        } else {
            px
        }
    }

    /// The shortest length a drag stops at that is longer than `limit` page px.
    #[must_use]
    pub fn above(&self, limit: f64) -> f64 {
        if self.per_px > 0.0 && self.fine > 0.0 {
            // A limit that is a stop itself is not one above it, however its division rounds.
            let stops = (limit + SAME) * self.per_px / self.fine;
            stops.ceil() * self.fine / self.per_px
        } else {
            limit + 1.0 / EMU_PER_PX
        }
    }
}

/// How far apart two lengths, in page px, are still one: half an EMU, the finest length a page
/// states.
const SAME: f64 = 0.5 / EMU_PER_PX;

/// Whether `a` and `b` page px are written as one length.
pub(super) fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < SAME
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_length_stops_at_hundredths_of_the_unit_and_with_shift_at_whole_steps() {
        let cm = Measure {
            per_px: 2.54 / 96.0,
            fine: 0.01,
            step: 0.5,
        };
        for (length, steps, stops) in [
            (5.246_4, false, 5.25),
            (0.004, false, 0.0),
            (-0.302, false, -0.3),
            (5.246_4, true, 5.0),
            (5.251, true, 5.5),
            (-0.302, true, -0.5),
        ] {
            let to = cm.rounded(length / cm.per_px, steps) * cm.per_px;
            assert!((to - stops).abs() < 1e-9, "{length} {steps}: {to}");
        }
    }

    #[test]
    fn a_length_above_a_limit_is_the_next_hundredth() {
        let cm = Measure {
            per_px: 2.54 / 96.0,
            fine: 0.01,
            step: 0.5,
        };
        for (limit, above) in [(-5.25, -5.24), (-5.246, -5.24), (-4.0, -3.99), (0.0, 0.01)] {
            let to = cm.above(limit / cm.per_px) * cm.per_px;
            assert!((to - above).abs() < 1e-9, "{limit}: {to}");
        }
    }

    #[test]
    fn a_unit_of_no_length_leaves_the_pointers_own() {
        let none = Measure {
            per_px: 0.0,
            fine: 0.01,
            step: 0.5,
        };
        assert_eq!(none.rounded(12.34, false), 12.34);
    }
}
