//! The grid PowerPoint for Mac lays a chart's interior positions on.
//!
//! Measured in PowerPoint 16.113.4's PDF export on every column, bar, line
//! and area probe of `chart-combo`, `chart-look`, `chart-series`,
//! `chart-text` and `chart-layout`: a value gridline, a tick mark, a bar's
//! edge and the x of a line's or an area's interior point stood on a
//! 1/300 inch grid of the slide (0.32 px at 96 dpi), counted from the
//! slide's own origin and not from the chart frame's (a frame 20 px down
//! the slide still put its gridlines at multiples of 0.32 px of the
//! slide). Each position was the nearest multiple of its exact position.
//! What stood on the plot's edge, and the first and last point of a line
//! or an area, kept the exact position, and so did the y of a line's or an
//! area's points and the axis lines.
//!
//! The renderer draws a chart in its frame's own coordinates, so the
//! frame's origin on the slide is held for the span of one chart's render
//! ([`enter`]); outside one the origin is the frame's own.

use std::cell::Cell;

/// One cell of the grid, px at 96 dpi: 1/300 inch.
const CELL: f64 = 96.0 / 300.0;

/// How close to the plot's edge a position counts as on it, px.
const EDGE_EPSILON: f64 = 1e-6;

thread_local! {
    static ORIGIN: Cell<(f64, f64)> = const { Cell::new((0.0, 0.0)) };
}

/// Holds the origin of the chart being drawn until it is dropped.
pub(super) struct OriginGuard {
    previous: (f64, f64),
}

impl Drop for OriginGuard {
    fn drop(&mut self) {
        ORIGIN.with(|origin| origin.set(self.previous));
    }
}

/// Take `(x, y)`, the chart frame's top left on the slide in px, as the
/// origin positions are snapped against until the guard is dropped.
pub(super) fn enter(x: f64, y: f64) -> OriginGuard {
    let previous = ORIGIN.with(|origin| origin.replace((x, y)));
    OriginGuard { previous }
}

/// The top left of the chart being drawn on the slide, px.
pub(super) fn origin() -> (f64, f64) {
    ORIGIN.with(Cell::get)
}

/// The grid line nearest `absolute`. A position half way between two
/// lines goes to the upper one with a margin far above float noise, so a
/// chart moved by whole cells draws the same relative to its frame.
fn nearest(absolute: f64) -> f64 {
    (absolute / CELL + 0.5 + 1e-6).floor() * CELL
}

/// `x`, a position along the chart's width, on the grid, unless it stands
/// on `[lo, hi]`'s ends.
pub(super) fn along_x(x: f64, lo: f64, hi: f64) -> f64 {
    if !x.is_finite() || x <= lo + EDGE_EPSILON || x >= hi - EDGE_EPSILON {
        return x;
    }
    let origin = ORIGIN.with(Cell::get).0;
    nearest(origin + x) - origin
}

/// `y`, a position along the chart's height, on the grid, unless it stands
/// on `[lo, hi]`'s ends.
pub(super) fn along_y(y: f64, lo: f64, hi: f64) -> f64 {
    if !y.is_finite() || y <= lo + EDGE_EPSILON || y >= hi - EDGE_EPSILON {
        return y;
    }
    let origin = ORIGIN.with(Cell::get).1;
    nearest(origin + y) - origin
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interior_positions_land_on_the_slides_grid_and_ends_stay() {
        let _guard = enter(48.0, 20.0);
        // 20 px is not a multiple of 0.32, so a position of the frame is
        // snapped by where it stands on the slide.
        let y = along_y(46.3, 0.0, 600.0);
        let on_slide = 20.0 + y;
        assert!(((on_slide / CELL).round() * CELL - on_slide).abs() < 1e-9);
        assert!((y - 46.3).abs() <= CELL / 2.0 + 1e-9);
        assert_eq!(along_y(0.0, 0.0, 600.0), 0.0);
        assert_eq!(along_y(600.0, 0.0, 600.0), 600.0);
        assert_eq!(along_x(14.803, 14.803, 900.0), 14.803);
    }

    #[test]
    fn the_origin_is_restored_when_the_guard_drops() {
        {
            let _guard = enter(0.1, 0.1);
        }
        assert!((along_x(10.1, 0.0, 100.0) - nearest(10.1)).abs() < 1e-9);
    }
}
