//! `cycle`: nodes on a circle from the top, clockwise (`stAng="0"`, `spanAng="360"`).

use std::f64::consts::PI;

use super::{Rect, Role, settle_under};

/// Below this a span of sines or cosines is zero: two nodes stand on one vertical line.
const FLAT: f64 = 1e-9;

/// How close to the room the radius search comes before it stops, as a share of the
/// range it searches.
const RADIUS_STEP: f64 = 1.0 / 1024.0;

/// How narrow the node-size search's bracket gets, as a share of the size that last
/// fitted, before it stops.
const SIZE_STEP: f64 = 1.0 / 512.0;

/// The node boxes of `n` items in a `width` by `height` frame.
///
/// A node is a square `node_width` of the frame's width wide while its neighbours do not
/// touch on the circle PowerPoint fits in the frame; otherwise the nodes shrink. The
/// radius is found by a bisection on a range: the largest radius at which the nodes'
/// bounding box fits, to within [`RADIUS_STEP`] of the range. The range starts at half
/// the frame's binding side (half its width plus height when the nodes stand on one
/// vertical line). Shrinking is a bisection on the node's share of `node_width`, kept
/// when the radius found for it exceeds the radius at which neighbours touch, until its
/// bracket is [`SIZE_STEP`] of the size kept; every size that fits hands its radius on as
/// the range of the next one, so the radius is searched again only below it. The box of
/// nodes is centred in the frame.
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
    // The radius at which the box of nodes `d` wide fits each side.
    let room = |side: f64, spread: f64, d: f64| {
        if spread > FLAT {
            (side - d) / spread
        } else {
            f64::INFINITY
        }
    };
    let fit = |d: f64| room(width, across, d).min(room(height, down, d));
    // Neighbours `d` wide touch at `d * touching`.
    let touching = 1.0 / (2.0 * libm::sin(PI / n as f64));
    let start = if across > FLAT {
        let binding = if room(width, across, full) < room(height, down, full) {
            width
        } else {
            height
        };
        binding / 2.0
    } else {
        (width + height) / 2.0
    };
    let (d, r) = shrink(full, touching, start, &fit);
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

/// The node size and radius: `full` and the radius found in `start` when neighbours
/// that size do not touch, otherwise the shrinking bisection of [`place`].
fn shrink(full: f64, touching: f64, start: f64, fit: &dyn Fn(f64) -> f64) -> (f64, f64) {
    let r = radius(start, fit(full));
    if r > full * touching {
        return (full, r);
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    let (mut range, mut kept) = (start, 0.0);
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        let d = mid * full;
        let r = radius(range, fit(d));
        if r > d * touching {
            lo = mid;
            range = r;
            kept = r;
        } else {
            hi = mid;
        }
        if lo > 0.0 && (hi - lo) / lo <= SIZE_STEP {
            break;
        }
    }
    (lo * full, kept)
}

/// The radius a bisection on `range` settles on for `room`: the first midpoint at most
/// `room` that comes within [`RADIUS_STEP`] of the range of `room`, or of the whole range
/// when `room` is wider than it. A range that already fits is not kept whole.
fn radius(range: f64, room: f64) -> f64 {
    if room <= 0.0 {
        return 0.0;
    }
    let target = (room / range).min(1.0);
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        if mid * range <= room {
            lo = mid;
            if target - mid <= RADIUS_STEP {
                return mid * range;
            }
        } else {
            hi = mid;
        }
    }
    lo * range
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
        assert_eq!(fnv(values), 0x84a7_6d82_ca6f_7457, "the cycle's bits moved");
    }

    #[test]
    fn a_range_that_fits_comes_back_a_step_under() {
        // `cycle-base-7`: the size 1710/2048 inherits the radius of 1708/2048, which
        // fits, and PowerPoint draws it 1023/1024 of that.
        assert_eq!(radius(1024.0, 2000.0), 1023.0);
        // Within a step of the room: the first fitting midpoint that close is kept.
        assert_eq!(radius(1024.0, 699.5), 699.0);
        assert_eq!(radius(1024.0, 0.0), 0.0);
    }
}
