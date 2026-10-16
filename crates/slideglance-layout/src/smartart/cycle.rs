//! `cycle`: nodes on a circle from the top, clockwise (`stAng="0"`, `spanAng="360"`).

use std::f64::consts::PI;

use super::{Rect, Role, settle_under};

/// Below this a span of sines or cosines is zero: two nodes stand on one vertical line.
const FLAT: f64 = 1e-9;

/// The node boxes of `n` items in a `width` by `height` frame.
///
/// A node is a square `node_width` of the frame's width wide. It keeps that size while
/// the radius at which neighbours touch still lets the nodes' bounding box fit the
/// frame; otherwise every node shrinks by PowerPoint's bisection until touching
/// neighbours fit, and no further. The radius is then the largest at which the box
/// fits, found by the same bisection as a share of half the frame's binding side, and
/// the box is centred in the frame.
pub(super) fn place(n: usize, width: f64, height: f64, node_width: f64) -> Vec<(Role, Rect)> {
    let full = node_width * width;
    if n == 1 {
        let d = settle_under(width.min(height) / full, false) * full;
        let rect = Rect {
            x: (width - d) / 2.0,
            y: (height - d) / 2.0,
            cx: d,
            cy: d,
        };
        return vec![(Role::Node(0), rect)];
    }
    let angles: Vec<f64> = (0..n).map(|i| 2.0 * PI * i as f64 / n as f64).collect();
    let xs: Vec<f64> = angles.iter().map(|a| libm::sin(*a)).collect();
    let ys: Vec<f64> = angles.iter().map(|a| -libm::cos(*a)).collect();
    let span = |v: &[f64]| {
        let (lo, hi) = v
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), &x| (lo.min(x), hi.max(x)));
        hi - lo
    };
    let (across, down) = (span(&xs), span(&ys));
    // The radius at which the box of nodes `d` wide fits each side, and the smaller.
    let room = |side: f64, spread: f64, d: f64| {
        if spread > FLAT {
            (side - d) / spread
        } else {
            f64::INFINITY
        }
    };
    let fit = |d: f64| room(width, across, d).min(room(height, down, d));
    // Neighbours `d` wide touch at this radius.
    let touching = 1.0 / (2.0 * libm::sin(PI / n as f64));
    let limit = [(width, across), (height, down)]
        .iter()
        .filter(|(_, spread)| *spread > FLAT)
        .map(|(side, spread)| side / (spread * touching + 1.0))
        .fold(f64::INFINITY, f64::min)
        / full;
    let d = settle_under(limit, true) * full;
    let binding = if room(width, across, d) < room(height, down, d) {
        width
    } else {
        height
    };
    let half = binding / 2.0;
    let r = settle_under(fit(d) / half, false) * half;
    let cx: Vec<f64> = xs.iter().map(|x| r * x).collect();
    let cy: Vec<f64> = ys.iter().map(|y| r * y).collect();
    let low = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
    let left = (width - span(&cx)) / 2.0 - low(&cx);
    let top = (height - span(&cy)) / 2.0 - low(&cy);
    cx.iter()
        .zip(&cy)
        .enumerate()
        .map(|(i, (x, y))| {
            let rect = Rect {
                x: left + x - d / 2.0,
                y: top + y - d / 2.0,
                cx: d,
                cy: d,
            };
            (Role::Node(i), rect)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FNV-1a over the bits of `values`.
    fn fnv(values: impl IntoIterator<Item = f64>) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for v in values {
            for byte in v.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        hash
    }

    #[test]
    fn a_cycles_nodes_take_libms_bits() {
        // Angles where macOS's own math library and libm give other bits (the sine
        // of 26 degrees, the cosine of 33.1, the tangent of 1.1): a call that went
        // back to std's float methods fails the pin here. The proof that every
        // target computes the same bits is the consistency run (testing/consistency).
        let mut values = Vec::new();
        for n in 3..=24 {
            for (_, rect) in place(n, 640.0, 480.0, 90.0) {
                values.extend([rect.x, rect.y, rect.cx, rect.cy]);
            }
        }
        assert_eq!(fnv(values), 0xaa7f042c36856ba9, "the cycle's bits moved");
    }
}
