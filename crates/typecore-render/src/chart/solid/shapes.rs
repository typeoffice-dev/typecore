//! The solids a 3D bar is drawn as (`c:shape`): a box, a cylinder, a cone or a pyramid, the
//! cone and the pyramid pointed at the bar's own top or at the value axis's maximum.

use std::f64::consts::{FRAC_PI_4, SQRT_2, TAU};

use typecore_model::chart::BarShape;

use super::faces::{box_faces, normal_of};
use super::space::P3;

/// The sides a round solid is drawn with.
const ROUND_SIDES: usize = 48;

/// The faces of the solid `shape` standing on the footprint from `lo` to `hi` across and into
/// the box, from `lo[1]` up to `hi[1]`: each face's corners and its outward normal. A cone or
/// a pyramid narrows from `base` up to its point at `apex`, and the bar is the part of it
/// between its own foot and top: a column's own foot and top for `cone` and `pyramid`, its
/// stack's foot and top for a stacked chart's (`bars` slide 22 drew a stack of two as one
/// cone), the value axis's maximum for `coneToMax` and `pyramidToMax`.
pub(super) fn solid(
    shape: BarShape,
    lo: P3,
    hi: P3,
    (base, apex): (f64, f64),
) -> Vec<(P3, Vec<P3>)> {
    let with_normals = |faces: Vec<Vec<P3>>| {
        faces
            .into_iter()
            .filter(|corners| corners.len() >= 3)
            .map(|corners| (normal_of(&corners), corners))
            .collect()
    };
    let span = (apex - base).max(1e-9);
    let share = |y: f64| ((apex - y) / span).clamp(0.0, 1.0);
    let sides = match shape {
        BarShape::Box => {
            return box_faces(lo, hi)
                .into_iter()
                .map(|(facing, corners)| (facing.normal(), corners))
                .collect();
        }
        BarShape::Cylinder => return with_normals(round(lo, hi, 1.0, 1.0, ROUND_SIDES)),
        BarShape::Cone | BarShape::ConeToMax => ROUND_SIDES,
        BarShape::Pyramid | BarShape::PyramidToMax => 4,
    };
    with_normals(round(lo, hi, share(lo[1]), share(hi[1]), sides))
}

/// A solid of `sides` sides about the footprint's middle, its section `bottom` of the
/// footprint's size at the foot and `top` of it at the top: a prism of 4 sides is the
/// pyramid's square, of many a cylinder's circle.
fn round(lo: P3, hi: P3, bottom: f64, top: f64, sides: usize) -> Vec<Vec<P3>> {
    let (cx, cz) = (f64::midpoint(lo[0], hi[0]), f64::midpoint(lo[2], hi[2]));
    let (rx, rz) = ((hi[0] - lo[0]) / 2.0, (hi[2] - lo[2]) / 2.0);
    // A pyramid's corners stand at the footprint's corners: its square is the circle's
    // through them, a quarter turn off the axes.
    let (scale, turn) = if sides == 4 {
        (SQRT_2, FRAC_PI_4)
    } else {
        (1.0, 0.0)
    };
    let ring = |share: f64, y: f64| -> Vec<P3> {
        (0..sides)
            .map(|k| {
                let a = turn + TAU * k as f64 / sides as f64;
                [
                    cx + rx * scale * share * libm::sin(a),
                    y,
                    cz - rz * scale * share * libm::cos(a),
                ]
            })
            .collect()
    };
    let foot = ring(bottom, lo[1]);
    let head = ring(top, hi[1]);
    let mut faces = Vec::new();
    for k in 0..sides {
        let next = (k + 1) % sides;
        let mut corners = vec![foot[k], head[k], head[next], foot[next]];
        if top == 0.0 {
            corners.remove(2);
        }
        faces.push(corners);
    }
    // The cap faces up, its corners wound against the ring's turn.
    if top > 0.0 {
        faces.push(head.iter().rev().copied().collect());
    }
    faces.push(foot);
    faces
}
