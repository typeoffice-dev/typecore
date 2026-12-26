//! Where the label of a pie or doughnut slice stands.

use typecore_model::chart::LabelPosition;

use super::{Host, LabelGeom, Placed, centred, on_slice};

/// From a pie slice's rim to the box of a label drawn outside it, px
/// (8.8 at 8 to 24 pt, within 1.1).
const SLICE_GAP_OUT: f64 = 8.8;
/// From the rim to the box of an `inEnd` label (7.5, within 1.2).
const SLICE_PAD_IN: f64 = 7.5;
/// From the rim to the box of a `bestFit` label that fits inside the slice
/// (5.5, within 1.2).
const SLICE_PAD_BEST_FIT: f64 = 5.5;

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
    // middle, and across it.
    let along = dx.abs() * w / 2.0 + dy.abs() * h / 2.0;
    let across = dy.abs() * w + dx.abs() * h;
    let ring = f64::midpoint(inner, outer);
    // Outside the rim a box hangs off the rim point at the slice's
    // middle by its nearest corner, a fixed gap from it in each
    // direction that depends on the quadrant. Near the vertical
    // and the horizontal it stands off along the slice's middle.
    let outside = |at: f64| {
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
        LabelPosition::OutEnd => outside(outer_at),
        LabelPosition::InEnd => {
            let d = outer - SLICE_PAD_IN - along;
            (cx + d * dx, cy + d * dy)
        }
        LabelPosition::BestFit => {
            let inside = outer - SLICE_PAD_BEST_FIT - along;
            if 2.0 * inside * libm::sin(sweep / 2.0) >= across {
                (cx + inside * dx, cy + inside * dy)
            } else {
                outside(outer_at)
            }
        }
        _ => (cx + ring * dx, cy + ring * dy),
    };
    on_slice(centre.0, centre.1, g)
}
