//! `cycle`: the ring nodes on a circle from `stAng` (0 at the top,
//! clockwise) over `spanAng`, a step of `spanAng / n` for a full circle and
//! `spanAng / (n - 1)` for an arc; `ctrShpMap="fNode"` puts the first node in the centre.
//! The radius is searched at full node size first; only when neighbours cannot keep
//! `sibSp` apart are the nodes shrunk.

use std::f64::consts::PI;

use typecore_model::schema::{
    dgm::AlgorithmType as A, dgm::ConstraintType as C, dgm::ParameterId as P,
};

use super::Rect;
use super::conn::{is_round, reach};
use super::engine::{EPS, Engine, Laid};
use super::place::{number, param};

/// The most ring members whose sizes are compared two by two; a larger ring is fitted
/// by its largest member.
const MAX_PAIRWISE: usize = 64;
/// The most sizes the search for the nodes' size tries, each fitted along both sides, and the
/// members or pairs of them gone over that cost as much as touching one node.
const MAX_SIZES: usize = 60;
const MEMBERS: usize = 4;
/// Below this a span of sines or cosines is zero: two nodes stand on one vertical line.
const FLAT: f64 = 1e-9;

/// How close to the room the radius search comes before it stops, as a share of the
/// range it searches.
const RADIUS_STEP: f64 = 1.0 / 1024.0;

/// How narrow the node-size search's bracket gets, as a share of the size that last
/// fitted, before it stops.
const SIZE_STEP: f64 = 1.0 / 512.0;

/// The ring's angles and the rules its nodes keep.
pub(crate) struct Ring {
    /// Each node's angle, radians clockwise from the top.
    pub angles: Vec<f64>,
    /// The radius at which neighbours one unit wide touch; `None` for one node.
    pub touching: Option<f64>,
    /// The room neighbours keep between their outlines, at full node size (`sibSp`).
    pub sib: f64,
    /// The centre node's size and the room it keeps from the ring (`sp`).
    pub centre: Option<(f64, f64)>,
    /// An arc's start and span, radians; `None` for a full circle.
    pub arc: Option<(f64, f64)>,
    /// The nodes' width and height as shares of their larger side: the box of nodes is
    /// fitted with their own sides (measurement `testing/powerpoint-probes/smartart-algorithms`,
    /// `conn-cycle-2D-4`: nodes 1625600 by 975360 reach 1799 EMU from the frame's top).
    pub aspect: (f64, f64),
    /// Each member's width and height as shares of the largest side, when they differ
    /// (built-in `cycle1`: spaces a third of a node's size stand between the nodes);
    /// empty when every member takes [`Ring::aspect`].
    pub sizes: Vec<(f64, f64)>,
    /// Whether the nodes are round: neighbours keep `sibSp` between their outlines along
    /// the line joining their centres, an ellipse's or a box's (`conn-cycle-2D-6`: boxes
    /// 1625600 by 975360 shrink to 0.949 where circles that size would not).
    pub round: bool,
}

impl Ring {
    /// Angles of `n` nodes from `start` over `span` degrees.
    /// A negative `span` runs counter-clockwise (measurement `cycle-ccw`).
    pub(crate) fn new(n: usize, start: f64, span: f64, half_step: bool) -> Self {
        let full = span.rem_euclid(360.0) == 0.0;
        let span = if span == 0.0 { 360.0 } else { span };
        let back = span < 0.0;
        let start = start.to_radians();
        let angles: Vec<f64> = (0..n)
            .map(|i| {
                if full {
                    let half = if half_step { PI / n as f64 } else { 0.0 };
                    let turn = 2.0 * PI * i as f64 / n as f64;
                    if back {
                        start - half - turn
                    } else {
                        start + half + turn
                    }
                } else if n > 1 {
                    start + span.to_radians() * i as f64 / (n - 1) as f64
                } else {
                    start
                }
            })
            .collect();
        let touching = if n < 2 {
            None
        } else if full {
            Some(1.0 / (2.0 * libm::sin(PI / n as f64)))
        } else {
            Some(1.0 / (2.0 * libm::sin(span.to_radians().abs() / (n - 1) as f64 / 2.0)))
        };
        Ring {
            angles,
            touching,
            sib: 0.0,
            centre: None,
            arc: (!full).then(|| (start, span.to_radians())),
            aspect: (1.0, 1.0),
            sizes: Vec::new(),
            round: true,
        }
    }

    /// The radius the search starts from for an arc in a `width` by `height` box: half the
    /// largest diameter whose arc fits. Of `k` = nodes less one, fewer than
    /// two take `2w + 2h`, two take `w + h`, more the box over the unit arc's box (measured in
    /// PowerPoint 16.114: two and three nodes on arcs of 90, 180, 270 and -120 degrees in three
    /// frames lay out as these starts give and not as the other's, `smartart-algorithms`
    /// `readings-consts` `arc-*`; one node lies where any start puts it).
    fn arc_start(&self, start: f64, span: f64, width: f64, height: f64) -> f64 {
        let k = self.angles.len().saturating_sub(1);
        let diam = match k {
            0 | 1 => 2.0 * width + 2.0 * height,
            2 => width + height,
            _ => {
                let mut xs = vec![libm::sin(start), libm::sin(start + span)];
                let mut ys = vec![-libm::cos(start), -libm::cos(start + span)];
                // The arc's extremes at the quarter turns it passes.
                let (lo, hi) = if span >= 0.0 {
                    (start, start + span)
                } else {
                    (start + span, start)
                };
                let mut q = (lo / (PI / 2.0)).ceil() * (PI / 2.0);
                while q <= hi {
                    xs.push(libm::sin(q));
                    ys.push(-libm::cos(q));
                    q += PI / 2.0;
                }
                let spread = |v: &[f64]| {
                    let (a, b) = v
                        .iter()
                        .fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
                    b - a
                };
                let (aw, ah) = (spread(&xs), spread(&ys));
                let fw = if aw > FLAT { width / aw } else { f64::INFINITY };
                let fh = if ah > FLAT {
                    height / ah
                } else {
                    f64::INFINITY
                };
                2.0 * fw.min(fh)
            }
        };
        diam / 2.0
    }
}

/// The node size and the node boxes of a ring of nodes `full` wide in a `width` by
/// `height` box.
///
/// A node keeps its full size while its neighbours keep `sibSp` apart on the circle fitted
/// to the box; otherwise the nodes shrink. The radius is found by a bisection on a range:
/// the largest radius at which the nodes' bounding box fits, to within [`RADIUS_STEP`] of
/// the range. The range starts at half the box's binding side (half its width plus height
/// when the nodes stand on one vertical line). Shrinking is a bisection on the
/// node's share of `full`, kept when the radius found for it leaves neighbours apart, until
/// its bracket is [`SIZE_STEP`] of the size kept; every size that fits hands its radius on
/// as the range of the next one. The box of nodes is centred.
pub(crate) fn ring(ring: &Ring, width: f64, height: f64, full: f64) -> (f64, Vec<Rect>) {
    let n = ring.angles.len();
    if n == 0 {
        return (full, Vec::new());
    }
    if n == 1 && ring.centre.is_none() {
        // One node fills the box by its own sides (built-in `cycle5`: a single rounded
        // rectangle 0.65 as tall as wide spans the frame's width).
        let (aw, ah) = ring.aspect;
        let limit = (width / aw.max(EPS)).min(height / ah.max(EPS)) / full;
        let d = if limit >= 1.0 {
            full
        } else {
            super::search(|s| s <= limit) * full
        };
        let rect = Rect {
            x: (width - d) / 2.0,
            y: (height - d) / 2.0,
            cx: d,
            cy: d,
        };
        return (d, vec![rect]);
    }
    let xs: Vec<f64> = ring.angles.iter().map(|a| libm::sin(*a)).collect();
    let ys: Vec<f64> = ring.angles.iter().map(|a| -libm::cos(*a)).collect();
    let span = |v: &[f64]| {
        let (lo, hi) = v
            .iter()
            .fold((f64::MAX, f64::MIN), |(lo, hi), &x| (lo.min(x), hi.max(x)));
        hi - lo
    };
    let across = span(&xs);
    // The radius at which the box of nodes `d` wide fits each side.
    let room = |side: f64, spread: f64, d: f64| {
        if spread > FLAT {
            (side - d) / spread
        } else {
            f64::INFINITY
        }
    };
    let (aw, ah) = ring.aspect;
    let size = |i: usize| ring.sizes.get(i).copied().unwrap_or((aw, ah));
    // The largest radius at which the box of members `d` wide fits `side` along `pos`: of
    // every two members, the outer edges of the one further along and the one before.
    let fits_along = |side: f64, pos: &[f64], d: f64, pick: fn((f64, f64)) -> f64| {
        if ring.sizes.is_empty() || n > MAX_PAIRWISE {
            let spread = span(pos);
            let w = pick((aw, ah)) * d;
            return room(side, spread, w);
        }
        let mut best = f64::INFINITY;
        for i in 0..n {
            for j in 0..n {
                let gap = pos[i] - pos[j];
                if gap > FLAT {
                    let half = (pick(size(i)) + pick(size(j))) * d / 2.0;
                    best = best.min((side - half) / gap);
                }
            }
        }
        best
    };
    let fit = |d: f64| fits_along(width, &xs, d, |s| s.0).min(fits_along(height, &ys, d, |s| s.1));
    // Each node with the next one round the ring, and the last with the first, on an arc too:
    // the two ends of an arc over most of the circle stand nearer each other than to their
    // neighbours (measured in PowerPoint 16.114: three nodes over 270 degrees in a wide frame
    // keep the first and the last apart, `smartart-algorithms` readings-consts `arc-270-3-wide`).
    let mut pairs: Vec<(usize, usize)> = (1..n).map(|i| (i - 1, i)).collect();
    if n > 2 {
        pairs.push((n - 1, 0));
    }
    // Whether nodes `d` wide stand apart on a circle of radius `r`.
    let apart = |d: f64, r: f64| {
        let scale = d / full;
        let neighbours = ring.touching.is_none() || {
            pairs.iter().all(|&(i, j)| {
                let (dx, dy) = (xs[j] - xs[i], ys[j] - ys[i]);
                let len = libm::hypot(dx, dy);
                let (ui, uj) = (size(i), size(j));
                let outlines = reach(d * ui.0, d * ui.1, dx / len, dy / len, ring.round)
                    + reach(d * uj.0, d * uj.1, dx / len, dy / len, ring.round);
                len > FLAT && r * len > outlines + ring.sib * scale
            })
        };
        let centre = ring
            .centre
            .is_none_or(|(dc, sp)| r >= (dc * scale + d) / 2.0 + sp * scale);
        neighbours && centre
    };
    let start = if let Some((a0, span)) = ring.arc {
        ring.arc_start(a0, span, width, height)
    } else if across > FLAT {
        let binding =
            if fits_along(width, &xs, full, |s| s.0) < fits_along(height, &ys, full, |s| s.1) {
                width
            } else {
                height
            };
        binding / 2.0
    } else {
        (width + height) / 2.0
    };
    let (d, r) = shrink(full, start, &fit, &apart);
    let cx: Vec<f64> = xs.iter().map(|x| r * x).collect();
    let cy: Vec<f64> = ys.iter().map(|y| r * y).collect();
    let low = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
    let left = (width - span(&cx)) / 2.0 - low(&cx);
    let top = (height - span(&cy)) / 2.0 - low(&cy);
    let rects = cx
        .iter()
        .zip(&cy)
        .map(|(x, y)| Rect {
            x: left + x - d / 2.0,
            y: top + y - d / 2.0,
            cx: d,
            cy: d,
        })
        .collect();
    (d, rects)
}

/// The node size and radius: `full` and the radius found in `start` when nodes that size
/// stand apart, otherwise the shrinking bisection of [`ring`].
fn shrink(
    full: f64,
    start: f64,
    fit: &dyn Fn(f64) -> f64,
    apart: &dyn Fn(f64, f64) -> bool,
) -> (f64, f64) {
    let r = radius(start, fit(full));
    if apart(full, r) {
        return (full, r);
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    let (mut range, mut kept) = (start, 0.0);
    for _ in 0..MAX_SIZES {
        let mid = (lo + hi) / 2.0;
        let d = mid * full;
        let r = radius(range, fit(d));
        if apart(d, r) {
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

/// A cycle places its children only in [`lay_out`], with its own search.
pub(crate) fn place_current(_e: &mut Engine<'_, '_, '_, '_>, _n: usize, _w: f64, _h: f64) -> bool {
    true
}

/// Lays out the ring of `n` in its box `w` by `h`.
pub(crate) fn lay_out(e: &mut Engine<'_, '_, '_, '_>, n: usize, w: f64, h: f64) {
    e.scale_under(n, 1.0, 1.0, 1.0);
    e.arrange(n, w, h);
    let mut members: Vec<usize> = e.tree.nodes[n]
        .children
        .iter()
        .copied()
        // A space takes its place on the ring like a node (built-in `cycle1`: a space
        // before each node sets the nodes on the diagonals); a connector does not.
        .filter(|c| e.kind(*c) != Some(A::Conn))
        .collect();
    let centre = if param(e, n, P::CtrShpMap, "none") == "fNode" && !members.is_empty() {
        Some(members.remove(0))
    } else {
        None
    };
    let full = members
        .iter()
        .map(|c| e.st[*c].w.max(e.st[*c].h))
        .fold(0.0, f64::max);
    if full <= 0.0 {
        return;
    }
    // A start past a whole turn is taken within one and a span is at most a whole turn
    // either way, which also bounds the quarter turns `arc_start` steps through.
    let st_ang = number(e, n, P::StAng, 0.0);
    let st_ang = if st_ang.abs() >= 360.0 {
        st_ang.rem_euclid(360.0)
    } else {
        st_ang
    };
    let span_ang = number(e, n, P::SpanAng, 360.0).clamp(-360.0, 360.0);
    let half = param(e, n, P::StElem, "node") == "trans";
    let mut r = Ring::new(members.len(), st_ang, span_ang, half);
    r.sib = e.space(n, C::SibSp);
    if let Some(c) = centre {
        r.centre = Some((e.st[c].w.max(e.st[c].h), e.space(n, C::Sp)));
    }
    let along = param(e, n, P::RotPath, "none") == "alongPath";
    // Nodes turned along the path keep the square of their larger side.
    if !along {
        let side =
            |f: fn(&Laid) -> f64| members.iter().map(|c| f(&e.st[*c])).fold(0.0, f64::max) / full;
        r.aspect = (side(|s| s.w), side(|s| s.h));
        r.round = members.iter().all(|c| is_round(e, *c));
        let sizes: Vec<(f64, f64)> = members
            .iter()
            .map(|c| (e.st[*c].w / full, e.st[*c].h / full))
            .collect();
        if sizes.iter().any(|z| *z != r.aspect) {
            r.sizes = sizes;
        }
    }
    let pairs = if r.sizes.is_empty() || members.len() > MAX_PAIRWISE {
        members.len()
    } else {
        members.len() * members.len()
    };
    e.weigh(pairs * MAX_SIZES / MEMBERS);
    if e.given_up() {
        return;
    }
    let (d, rects) = ring(&r, w, h, full);
    let s = d / full;
    e.scale_under(n, s, s, s);
    e.arrange(n, w, h);
    for (i, (c, rect)) in members.iter().zip(&rects).enumerate() {
        let (cw, ch) = (e.st[*c].w, e.st[*c].h);
        e.st[*c].x = rect.x + (rect.cx - cw) / 2.0;
        e.st[*c].y = rect.y + (rect.cy - ch) / 2.0;
        if along {
            e.st[*c].rot = r.angles[i].to_degrees();
        }
    }
    if let Some(c) = centre {
        let (cw, ch) = (e.st[c].w, e.st[c].h);
        // The ring's centre: halfway between its box's sides once centred.
        let mid_x = rects
            .iter()
            .map(|q| q.x + q.cx / 2.0)
            .fold(0.0, |a, b| a + b)
            / rects.len().max(1) as f64;
        let mid_y = rects
            .iter()
            .map(|q| q.y + q.cy / 2.0)
            .fold(0.0, |a, b| a + b)
            / rects.len().max(1) as f64;
        let (mx, my) = if rects.is_empty() {
            (w / 2.0, h / 2.0)
        } else {
            (mid_x, mid_y)
        };
        e.st[c].x = mx - cw / 2.0;
        e.st[c].y = my - ch / 2.0;
    }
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
            let (_, rects) = ring(&Ring::new(n, 0.0, 360.0, false), 640.0, 480.0, 90.0 * 640.0);
            for rect in rects {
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

    #[test]
    fn an_arc_steps_over_one_node_fewer() {
        let r = Ring::new(3, 0.0, 180.0, false);
        assert!((r.angles[2] - PI).abs() < 1e-12);
        let full = Ring::new(4, 0.0, 360.0, true);
        assert!((full.angles[0] - PI / 4.0).abs() < 1e-12);
    }
}
