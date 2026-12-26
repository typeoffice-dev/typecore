//! Where a label that finds its own place (`bestFit`) stands inside a slice of a 3D pie.
//!
//! PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-3d`, `pie-fit`, `pie-wide` and
//! `pie-labels`: 90 labels of 11 to 67 pt on slices of 3 to 45 percent, on discs tilted by 15, 30 and 60
//! degrees and seen from the top, and 39 on slices of 50 to 100 percent stand within 1.5 pt of the place
//! found here, 0.7 pt on average; 8 on discs seen in perspective of 30 within 2.9 pt.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

/// What the outermost corner of a label's box keeps from the rim, px, along the line from the middle of
/// the rim through it: 3.5 pt at every tilt.
const RIM_ROOM: f64 = 4.67;
/// How often a search halves what it looks on.
const HALVINGS: usize = 32;

/// How the page lies on a level of a turned box: the rows that take a page point `(x, y, 1)` to its
/// place across and into the box, each times the third row's.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Level(pub [[f64; 3]; 3]);

impl Level {
    /// The place on the level seen at `at` on the page; none where the page shows no part of it.
    fn under(&self, at: (f64, f64)) -> Option<(f64, f64)> {
        let [across, into, by] = self.0.map(|row| row[0] * at.0 + row[1] * at.1 + row[2]);
        (by > 0.0).then(|| (across / by, into / by))
    }
}

/// The ellipse the rim of a disc's face lands on, px of the page.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rim {
    pub middle: (f64, f64),
    /// Half its width and half its height.
    pub half: (f64, f64),
}

/// A slice's part of the face the viewer sees.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fit {
    pub rim: Rim,
    pub level: Level,
    /// Where the slice's point stands on the level, across and into the box.
    pub point: (f64, f64),
    /// The angles its two cuts run at from there, clockwise from straight into the box.
    pub cuts: (f64, f64),
    /// Where the first cut, the slice's middle line and the second cut meet the rim on the page.
    pub ends: [(f64, f64); 3],
}

impl Fit {
    /// The middle of a label's box, `half` its width and its height, inside the slice, its outermost
    /// corner [`RIM_ROOM`] from the rim. None where the box finds no room between the cuts.
    pub(crate) fn place(&self, half: (f64, f64)) -> Option<(f64, f64)> {
        if self.cuts.1 - self.cuts.0 < PI - 1e-9 {
            self.between_cuts(half)
        } else {
            self.on_middle(half)
        }
    }

    /// In a slice of less than half the pie: the corners nearest the two cuts are as far from the one
    /// as from the other, measured on the disc. None where the box reaches over a cut there.
    fn between_cuts(&self, half: (f64, f64)) -> Option<(f64, f64)> {
        let [from, _, to] = self.ends.map(|end| self.rim.angle(end));
        let (mut low, mut high) = (from, from + (to - from).rem_euclid(TAU));
        for _ in 0..HALVINGS {
            let angle = f64::midpoint(low, high);
            let (first, second) = self.clear(self.rim.against(angle, half)?, half)?;
            if first < second {
                low = angle;
            } else {
                high = angle;
            }
        }
        let at = self.rim.against(f64::midpoint(low, high), half)?;
        let (first, second) = self.clear(at, half)?;
        (first.min(second) >= 0.0).then_some(at)
    }

    /// In a slice of half the pie or more: the corner nearest the disc's middle stands on the slice's
    /// middle line, but the box itself no more than twice as far as that line from the one straight up,
    /// down or across that lies next to it.
    fn on_middle(&self, half: (f64, f64)) -> Option<(f64, f64)> {
        let line = f64::midpoint(self.cuts.0, self.cuts.1);
        let middle = self.rim.angle(self.ends[1]);
        let straight = (middle / FRAC_PI_2).round() * FRAC_PI_2;
        let (mut low, mut high) = (straight, straight + 2.0 * (middle - straight));
        // The corner on the side of the disc's middle, from the middle of the box.
        let corner = (
            -half.0 * libm::sin(middle).signum(),
            half.1 * libm::cos(middle).signum(),
        );
        for _ in 0..HALVINGS {
            let angle = f64::midpoint(low, high);
            let at = self.rim.against(angle, half)?;
            let on = self.on_disc((at.0 + corner.0, at.1 + corner.1))?;
            if past(on, line) * (middle - straight) < 0.0 {
                low = angle;
            } else {
                high = angle;
            }
        }
        self.rim.against(f64::midpoint(low, high), half)
    }

    /// The place on the disc seen at `at` on the page, from the slice's point.
    fn on_disc(&self, at: (f64, f64)) -> Option<(f64, f64)> {
        let on = self.level.under(at)?;
        Some((on.0 - self.point.0, on.1 - self.point.1))
    }

    /// How far the corners of the box about `at` stay from the first and from the second cut, on the
    /// disc; below zero where one lies beyond it.
    fn clear(&self, at: (f64, f64), half: (f64, f64)) -> Option<(f64, f64)> {
        let mut least = (f64::INFINITY, f64::INFINITY);
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let on = self.on_disc((at.0 + x * half.0, at.1 + y * half.1))?;
            least = (
                least.0.min(past(on, self.cuts.0)),
                least.1.min(-past(on, self.cuts.1)),
            );
        }
        Some(least)
    }
}

/// How far `on`, a place on the disc from the slice's point, lies clockwise past the line at `angle`.
fn past(on: (f64, f64), angle: f64) -> f64 {
    on.0 * libm::cos(angle) - on.1 * libm::sin(angle)
}

impl Rim {
    /// The angle of `at` round the ellipse, clockwise from its top, as on the circle it is drawn from.
    fn angle(&self, at: (f64, f64)) -> f64 {
        libm::atan2(
            (at.0 - self.middle.0) / self.half.0,
            (self.middle.1 - at.1) / self.half.1,
        )
    }

    /// The middle of the box, `half` its width and its height, that lies from the ellipse's middle at
    /// `angle` round it with its outermost corner [`RIM_ROOM`] inside. None where the ellipse holds no
    /// such box.
    fn against(&self, angle: f64, half: (f64, f64)) -> Option<(f64, f64)> {
        let way = (
            self.half.0 * libm::sin(angle),
            -self.half.1 * libm::cos(angle),
        );
        let holds = |far: f64| {
            let corner = ((far * way.0).abs() + half.0, (far * way.1).abs() + half.1);
            let share = libm::hypot(corner.0 / self.half.0, corner.1 / self.half.1);
            libm::hypot(corner.0, corner.1) * (1.0 / share - 1.0) >= RIM_ROOM
        };
        if !holds(0.0) {
            return None;
        }
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..HALVINGS {
            let far = f64::midpoint(low, high);
            if holds(far) {
                low = far;
            } else {
                high = far;
            }
        }
        Some((self.middle.0 + low * way.0, self.middle.1 + low * way.1))
    }
}
