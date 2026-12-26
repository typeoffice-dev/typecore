//! The radial charts: pie, doughnut, of-pie and radar (SlideGlance 1's `radial.rs`).

pub(crate) mod of_pie;
pub(crate) mod pie;
pub(crate) mod radar;
pub(crate) mod slice_labels;

use std::f64::consts::PI;

use typecore_draw::{Path, PathBuilder};

use crate::chart::paint::{circle, pt};
use crate::error::RenderError;

/// A pie wedge about `(cx, cy)` of `radius` from `start` through `sweep` radians clockwise
/// from three o'clock, or the whole disc when the sweep is a full turn.
pub(crate) fn wedge(
    cx: f64,
    cy: f64,
    radius: f64,
    start: f64,
    sweep: f64,
) -> Result<Path, RenderError> {
    if sweep >= 2.0 * PI - 1e-9 {
        return circle(cx, cy, radius);
    }
    let mut b = PathBuilder::new();
    b.move_to(cx, cy)
        .line_to(
            cx + radius * libm::cos(start),
            cy + radius * libm::sin(start),
        )
        .arc_to(
            (radius, radius),
            0.0,
            sweep > PI,
            true,
            pt(
                cx + radius * libm::cos(start + sweep),
                cy + radius * libm::sin(start + sweep),
            ),
        );
    b.close();
    Ok(b.finish()?)
}
