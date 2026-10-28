//! Where a PowerPoint effect's result can be other than transparent.
//!
//! An effect's filter region is SVG's default, half the element's box past each
//! side, while what the effect draws lies within the drawing grown by how far its
//! primitives carry a pixel. Read primitive by primitive from what the source
//! drew: a pixel-by-pixel primitive that keeps transparent pixels transparent
//! keeps its input's extent, one that intersects two inputs keeps their common
//! part, one that adds them their union, a move moves it and a blur or a dilation
//! grows it by its reach. A flood, a colour matrix adding alpha, a transfer
//! giving alpha to transparency or any other primitive is unbounded, and the
//! filter keeps its region.
//!
//! Only [`FilterKind::Effect`] filters are cut: their graphs are SlideGlance's
//! own, and every one ends in what its source drew. An SVG picture's filter keeps
//! its region as the picture states it.

use slideglance_draw::{
    ColorMatrix, CompositeOp, Filter, FilterKind, Input, MorphologyOp, Primitive,
};
use vello_cpu::Pixmap;

use super::color;
use super::ops;

/// A box of buffer pixels, x0, y0, x1, y1; empty when x0 >= x1 or y0 >= y1.
pub(crate) type Extent = (isize, isize, isize, isize);

/// The box of buffer pixels outside which the last result of `filter`, run on
/// `source` with lengths scaled by `sx` and `sy`, is transparent, and the box
/// holding every pixel a blur reads that is not transparent; `None` when the
/// filter is not an effect, a primitive can draw anywhere, a blur reads a result
/// that can, or an image primitive is drawn, whose pixels depend on where the
/// buffer lies on the engine's tiles.
///
/// A blur's running sums carry their rounding along the whole line, so a cut
/// buffer must hold every pixel a blur adds that is not zero: before it, the sums
/// add zeros and stay zero, as they did over the region.
pub(crate) fn extent(
    filter: &Filter,
    source: &Pixmap,
    (sx, sy): (f64, f64),
) -> Option<(Extent, Extent)> {
    if filter.kind() != FilterKind::Effect
        || filter
            .primitives()
            .iter()
            .any(|p| matches!(p, Primitive::Image { .. }))
    {
        return None;
    }
    let mut blurred: Extent = (0, 0, 0, 0);
    let (w, h) = (usize::from(source.width()), usize::from(source.height()));
    let drawn = drawn(source);
    let mut results: Vec<Option<Extent>> = Vec::with_capacity(filter.primitives().len());
    for p in filter.primitives() {
        let of = |input: &Input| match input {
            Input::SourceGraphic | Input::SourceAlpha => Some(drawn),
            Input::Result(j) => results[*j],
        };
        let out = match p {
            Primitive::Offset { input, dx, dy } => of(input).map(|e| {
                let (dx, dy) = (
                    ops::held((dx * sx).round() as isize, w),
                    ops::held((dy * sy).round() as isize, h),
                );
                (e.0 + dx, e.1 + dy, e.2 + dx, e.3 + dy)
            }),
            Primitive::GaussianBlur {
                input,
                std_dev_x,
                std_dev_y,
            } => {
                blurred = union(blurred, of(input)?);
                // A box or kernel reaches no further than three deviations and a pixel.
                let (rx, ry) = (
                    (3.0 * std_dev_x * sx).ceil() + 2.0,
                    (3.0 * std_dev_y * sy).ceil() + 2.0,
                );
                of(input).map(|e| grown(e, rx, ry))
            }
            Primitive::Morphology {
                input,
                op,
                radius_x,
                radius_y,
            } => match ops::morphology_window((*radius_x, *radius_y), (sx, sy), (w, h)) {
                Some((rx, ry)) if *op == MorphologyOp::Dilate => {
                    of(input).map(|e| grown(e, rx as f64, ry as f64))
                }
                // An erosion keeps nothing its input did not hold.
                _ => of(input),
            },
            Primitive::Composite { input, input2, op } => {
                let (a, b) = (of(input), of(input2));
                match op {
                    CompositeOp::In => meet(a, b),
                    CompositeOp::Out => a,
                    CompositeOp::Atop => b,
                    CompositeOp::Over | CompositeOp::Xor => join(a, b),
                    CompositeOp::Arithmetic { k2, k3, k4, .. } => {
                        if *k4 != 0.0 {
                            None
                        } else if *k2 == 0.0 && *k3 == 0.0 {
                            meet(a, b)
                        } else {
                            join(a, b)
                        }
                    }
                }
            }
            Primitive::Merge { inputs } => inputs
                .iter()
                .map(of)
                .try_fold((0, 0, 0, 0), |acc, e| e.map(|e| union(acc, e))),
            Primitive::Blend { input, input2, .. } => join(of(input), of(input2)),
            Primitive::ColorMatrix { input, matrix } => {
                // The alpha of a transparent pixel is the alpha row's constant.
                let keeps = match matrix {
                    ColorMatrix::Matrix(m) => m[19] == 0.0,
                    _ => true,
                };
                if keeps { of(input) } else { None }
            }
            Primitive::ComponentTransfer { input, a, .. } => {
                if color::apply(a, 0.0) == 0.0 {
                    of(input)
                } else {
                    None
                }
            }
            _ => None,
        };
        results.push(out);
    }
    Some((results.pop().flatten()?, blurred))
}

/// The box of the pixels `source` drew anything in.
fn drawn(source: &Pixmap) -> Extent {
    let w = usize::from(source.width());
    let (mut x0, mut y0, mut x1, mut y1) = (isize::MAX, isize::MAX, 0, 0);
    for (y, row) in source.data().chunks_exact(w.max(1)).enumerate() {
        let Some(first) = row.iter().position(|p| p.a != 0) else {
            continue;
        };
        let last = row.iter().rposition(|p| p.a != 0).unwrap_or(first);
        x0 = x0.min(first as isize);
        x1 = x1.max(last as isize + 1);
        y0 = y0.min(y as isize);
        y1 = y as isize + 1;
    }
    if x0 == isize::MAX {
        (0, 0, 0, 0)
    } else {
        (x0, y0, x1, y1)
    }
}

pub(crate) fn is_empty(e: Extent) -> bool {
    e.0 >= e.2 || e.1 >= e.3
}

pub(crate) fn grown(e: Extent, rx: f64, ry: f64) -> Extent {
    if is_empty(e) {
        return e;
    }
    // Finite and within any buffer's reach, so the casts saturate at worst.
    let (rx, ry) = (rx as isize, ry as isize);
    (
        e.0.saturating_sub(rx),
        e.1.saturating_sub(ry),
        e.2.saturating_add(rx),
        e.3.saturating_add(ry),
    )
}

pub(crate) fn union(a: Extent, b: Extent) -> Extent {
    match (is_empty(a), is_empty(b)) {
        (true, _) => b,
        (_, true) => a,
        _ => (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)),
    }
}

/// Both bounded: their common part; one unbounded: the other.
fn meet(a: Option<Extent>, b: Option<Extent>) -> Option<Extent> {
    match (a, b) {
        (Some(a), Some(b)) => Some((a.0.max(b.0), a.1.max(b.1), a.2.min(b.2), a.3.min(b.3))),
        (Some(e), None) | (None, Some(e)) => Some(e),
        (None, None) => None,
    }
}

/// Their union; unbounded when either is.
fn join(a: Option<Extent>, b: Option<Extent>) -> Option<Extent> {
    Some(union(a?, b?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extents_meet_join_and_grow() {
        let a = Some((0, 0, 10, 10));
        let b = Some((5, 5, 20, 20));
        assert_eq!(meet(a, b), Some((5, 5, 10, 10)));
        assert_eq!(meet(a, None), a);
        assert_eq!(join(a, b), Some((0, 0, 20, 20)));
        assert_eq!(join(a, None), None);
        assert_eq!(grown((0, 0, 10, 10), 3.0, 1.0), (-3, -1, 13, 11));
        assert!(is_empty(grown((4, 4, 4, 9), 3.0, 3.0)));
    }
}
