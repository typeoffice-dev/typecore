//! Where the label of a pie or doughnut slice stands.

use std::f64::consts::PI;

use typecore_model::chart::LabelPosition;

use super::{Host, LINES_DROP, LabelGeom, Outside, Placed, Rim, centred, on_slice};

/// From a pie slice's rim to the box of a label drawn outside it, px
/// (8.8 at 8 to 24 pt, within 1.1).
const SLICE_GAP_OUT: f64 = 8.8;
/// From the rim to the box of an `inEnd` label (7.5, within 1.2).
const SLICE_PAD_IN: f64 = 7.5;
/// What a `bestFit` label inside a slice keeps from the rim, px ([`between_cuts`]).
const SLICE_PAD_BEST_FIT: f64 = 5.0;

/// Where a box outside a pie's rim hangs off the rim point at its slice's
/// middle, `(across, along the page)` in px, by the slice's quadrant: from
/// the point to the box's near vertical edge and to its near horizontal
/// one. 26 labels of 1 to 3 lines at 8 to 24 pt on four slices held to
/// within 0.4 px of each, except across of the lower left (6.6 to 9.4)
/// (`chart-text.pptx` slides 10, 12).
const SLICE_CORNER_UR: (f64, f64) = (8.6, 5.2);
const SLICE_CORNER_LR: (f64, f64) = (8.0, 6.6);
const SLICE_CORNER_LL: (f64, f64) = (9.3, 1.5);
const SLICE_CORNER_UL: (f64, f64) = (9.3, 0.7);
/// Below this share of the slice's middle along the smaller axis the
/// outside label stands off along it, and from this plus
/// [`SLICE_CORNER_SPAN`] on it hangs by its corner.
const SLICE_CORNER_FROM: f64 = 0.2;
const SLICE_CORNER_SPAN: f64 = 0.3;

/// The middle of a `bestFit` label's box inside a pie's slice, from the slice's point, `half` its width
/// and its height; none where the slice is too narrow for it. The slice is `outer` long, its middle at
/// `mid` and its sweep `sweep`.
///
/// The box starts at the point as far in as its corners allow: against both cuts, or in half a pie and
/// more with its near corner on the point (on a middle line straight up, down or across, with its near
/// side). From there it moves out along the slice's middle by what its farthest corner lacks of the rim,
/// less [`SLICE_PAD_BEST_FIT`]: 99 labels of 11 to 67 pt on slices of 2 to 90 percent stand within
/// 0.5 pt of it, and each of the 75 that find no such way out stands outside (PowerPoint 16.114 for Mac,
/// `testing/powerpoint-probes/chart-3d`, `crowded`).
fn between_cuts(outer: f64, (mid, sweep): (f64, f64), half: (f64, f64)) -> Option<(f64, f64)> {
    let way = (libm::cos(mid), libm::sin(mid));
    let start = if sweep < PI - 1e-6 {
        let cut = |angle: f64| (libm::cos(angle), libm::sin(angle));
        let (first, second) = (cut(mid - sweep / 2.0), cut(mid + sweep / 2.0));
        // How far the middle of a box against a cut is from it.
        let off = |cut: (f64, f64)| half.0 * cut.1.abs() + half.1 * cut.0.abs();
        let (along_first, along_second) = (
            off(second) / libm::sin(sweep),
            off(first) / libm::sin(sweep),
        );
        (
            along_first * first.0 + along_second * second.0,
            along_first * first.1 + along_second * second.1,
        )
    } else {
        let side = |way: f64| if way.abs() < 1e-6 { 0.0 } else { way.signum() };
        (side(way.0) * half.0, side(way.1) * half.1)
    };
    let farthest = libm::hypot(start.0.abs() + half.0, start.1.abs() + half.1);
    let out = outer - SLICE_PAD_BEST_FIT - farthest;
    (out >= 0.0).then_some((start.0 + out * way.0, start.1 + out * way.1))
}

/// What the label of a flat pie's slice stands against that finds no place for its box, `half` its width
/// and its height, inside; none where it finds one, and in a ring.
pub(super) fn outside(host: &Host, half: (f64, f64)) -> Option<Outside> {
    let Host::Slice {
        cx,
        cy,
        inner,
        outer,
        mid,
        sweep,
    } = *host
    else {
        return None;
    };
    if inner > 0.0 || between_cuts(outer, (mid, sweep), half).is_some() {
        return None;
    }
    let way = (libm::cos(mid), libm::sin(mid));
    let rim = Rim {
        middle: (cx, cy),
        half: (outer, outer),
    };
    Some(Outside {
        rims: [rim; 2],
        from: (cx + outer * way.0, cy + outer * way.1),
        way,
    })
}

/// Where the label of `g` stands against a pie or doughnut slice
/// ([`Host::Slice`]).
pub(super) fn place_on_slice(host: &Host, pos: LabelPosition, g: &LabelGeom) -> Placed {
    let Host::Slice {
        cx,
        cy,
        inner,
        outer,
        mid,
        sweep,
    } = *host
    else {
        return centred(0.0, 0.0, g);
    };
    let (dx, dy) = (libm::cos(mid), libm::sin(mid));
    let (w, h) = g.extent();
    // How far the box reaches from its centre along the slice's
    // middle.
    let along = dx.abs() * w / 2.0 + dy.abs() * h / 2.0;
    let ring = f64::midpoint(inner, outer);
    // Outside the rim a box hangs off the rim point at the slice's
    // middle by its nearest corner, a fixed gap from it in each
    // direction that depends on the quadrant. Near the vertical
    // and the horizontal it stands off along the slice's middle.
    let at_out_end = |at: f64| {
        let radial = (cx + at * dx, cy + at * dy);
        let (gap_x, gap_y) = match (dx >= 0.0, dy >= 0.0) {
            (true, false) => SLICE_CORNER_UR,
            (true, true) => SLICE_CORNER_LR,
            (false, true) => SLICE_CORNER_LL,
            (false, false) => SLICE_CORNER_UL,
        };
        let rim = (cx + outer * dx, cy + outer * dy);
        let corner = (
            rim.0 + dx.signum() * (w / 2.0 + gap_x),
            rim.1 + dy.signum() * (h / 2.0 + gap_y),
        );
        let weight =
            ((dx.abs().min(dy.abs()) - SLICE_CORNER_FROM) / SLICE_CORNER_SPAN).clamp(0.0, 1.0);
        (
            radial.0 + weight * (corner.0 - radial.0),
            radial.1 + weight * (corner.1 - radial.1),
        )
    };
    let outer_at = outer + SLICE_GAP_OUT + along;
    let centre = match pos {
        _ if inner > 0.0 => {
            let d = ring;
            (cx + d * dx, cy + d * dy)
        }
        LabelPosition::OutEnd => at_out_end(outer_at),
        LabelPosition::InEnd => {
            let d = outer - SLICE_PAD_IN - along;
            (cx + d * dx, cy + d * dy)
        }
        LabelPosition::BestFit => {
            let half = g.half_box();
            let (x, y) = outside(host, half).map_or_else(
                || {
                    let (x, y) = between_cuts(outer, (mid, sweep), half).unwrap_or_default();
                    (cx + x, cy + y)
                },
                |stands| stands.alone(half),
            );
            (x, y + LINES_DROP)
        }
        _ => (cx + ring * dx, cy + ring * dy),
    };
    on_slice(centre.0, centre.1, g)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Labels on slices of a flat pie of 134.69 pt, a line of percent and category or a long name each
    /// (PowerPoint 16.114 for Mac, `crowded`; it places them on whole pixels, 0.75 pt apart): the slide,
    /// the slice's middle clockwise from the top and its sweep in degrees, the size of the label's box and
    /// its middle from the pie's in pt, none where the label stands outside.
    #[test]
    fn a_label_finds_its_place_between_the_cuts_of_its_slice() {
        const PX: f64 = 4.0 / 3.0;
        let read = [
            (1, 97.2, 165.6, (23.3, 27.4), Some((105.8, 25.3))),
            (2, 142.2, 165.6, (23.3, 27.4), Some((69.8, 89.1))),
            (3, 0.0, 180.0, (23.3, 27.4), Some((0.0, -114.9))),
            (9, 97.2, 165.6, (66.7, 15.2), Some((95.2, 15.5))),
            (11, 187.2, 165.6, (66.7, 15.2), Some((-41.3, 69.5))),
            (11, 0.0, 180.0, (61.8, 15.2), Some((-0.2, -103.8))),
            (15, 180.0, 180.0, (61.8, 15.2), Some((-0.2, 104.0))),
            (17, 3.6, 7.2, (11.1, 15.2), Some((7.4, -122.5))),
            (17, 270.0, 180.0, (16.1, 15.2), Some((-121.3, -0.3))),
            (37, 7.2, 14.4, (18.2, 27.4), Some((13.2, -115.7))),
            (38, 81.6, 14.4, (18.2, 27.4), Some((118.2, -16.7))),
            (41, 100.8, 144.0, (23.3, 27.4), Some((109.5, 26.8))),
            (43, 173.4, 10.8, (18.2, 27.4), Some((12.5, 115.3))),
            (50, 37.7, 75.3, (60.2, 15.2), Some((68.7, -73.8))),
            (50, 226.0, 50.2, (66.7, 15.2), Some((-76.5, 61.2))),
            (55, 2.0, 324.0, (23.3, 27.4), Some((15.0, -108.9))),
            (56, 2.0, 324.0, (60.2, 15.2), Some((32.7, -76.8))),
            (56, 182.0, 36.0, (60.5, 15.2), Some((-3.9, 118.2))),
            (19, 160.8, 7.2, (11.1, 15.2), None),
            (38, 67.2, 14.4, (18.2, 27.4), None),
            (35, 16.2, 10.8, (18.2, 27.4), None),
            (21, 3.6, 7.2, (15.1, 25.0), None),
            (9, 3.6, 7.2, (60.2, 15.2), None),
        ];
        for (slide, middle, sweep, (width, height), want) in read {
            let slice = (f64::to_radians(middle - 90.0), f64::to_radians(sweep));
            let half = (width / 2.0 * PX, height / 2.0 * PX);
            let got = between_cuts(134.69 * PX, slice, half).map(|(x, y)| (x / PX, y / PX));
            let near = match (got, want) {
                (Some(got), Some(want)) => libm::hypot(got.0 - want.0, got.1 - want.1) < 0.6,
                (None, None) => true,
                _ => false,
            };
            assert!(near, "slide {slide}: {got:.1?}, PowerPoint {want:.1?}");
        }
    }
}
