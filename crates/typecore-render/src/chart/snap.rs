//! The grid PowerPoint for Mac lays a chart's interior positions on.
//!
//! Measured in PowerPoint 16.113.4's PDF export on every column, bar, line
//! and area probe of `chart-combo`, `chart-look`, `chart-series`,
//! `chart-text` and `chart-layout`: a value gridline, a tick mark, a bar's
//! edge and the x of a line's or an area's interior point stood on a
//! 1/300 inch grid of the page (0.32 px at 96 dpi), counted from the
//! page's own origin and not from the chart frame's (a frame 20 px down
//! the page still put its gridlines at multiples of 0.32 px of the
//! page). Each position was the nearest multiple of its exact position.
//! What stood on the plot's edge, and the first and last point of a line
//! or an area, kept the exact position, and so did the y of a line's or an
//! area's points and the axis lines.
//!
//! The renderer draws a chart in its frame's own coordinates, so the
//! frame's origin on the page is held for the span of one chart's render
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

/// Take `(x, y)`, the chart frame's top left on the page in px, as the
/// origin positions are snapped against until the guard is dropped.
pub(super) fn enter(x: f64, y: f64) -> OriginGuard {
    let previous = ORIGIN.with(|origin| origin.replace((x, y)));
    OriginGuard { previous }
}

/// The top left of the chart being drawn on the page, px.
pub(super) fn origin() -> (f64, f64) {
    ORIGIN.with(Cell::get)
}

/// The grid line nearest `absolute`. A position half way between two
/// lines goes to the upper one with a margin far above float noise, so a
/// chart moved by whole cells draws the same relative to its frame.
fn nearest(absolute: f64) -> f64 {
    (absolute / CELL + 0.5 + 1e-6).floor() * CELL
}

/// Whether `at` stays where it is: on an end of `[lo, hi]`, or no position at all.
fn stays(at: f64, lo: f64, hi: f64) -> bool {
    !at.is_finite() || (at - lo).abs() <= EDGE_EPSILON || (at - hi).abs() <= EDGE_EPSILON
}

/// `x`, a position along the chart's width, on the grid, unless it stands
/// on `[lo, hi]`'s ends.
pub(crate) fn along_x(x: f64, lo: f64, hi: f64) -> f64 {
    if stays(x, lo, hi) {
        return x;
    }
    let origin = ORIGIN.with(Cell::get).0;
    nearest(origin + x) - origin
}

/// `x`, an end of a bar that runs across the chart, on the grid as [`along_x`] puts a position, but for one
/// half way between two lines, which goes to the lesser: PowerPoint 16.114 drew the bar that ended 2282.5
/// cells along the page to the 2282nd, where a gridline stood on the 2283rd
/// (`testing/powerpoint-probes/chart-drawing`, `ties`). Of the plot's sides only the left one, `lo`, is an end that
/// stays off the grid: bars that hang from a right side at 529.77 pt ended on the line at 529.68 (`tiers` slides 25
/// and 28).
pub(crate) fn bar_end(x: f64, lo: f64, _: f64) -> f64 {
    // The width is run from the other side, where the lesser line is the upper one.
    let origin = ORIGIN.with(Cell::get).0;
    if stays(x, lo, lo) {
        return x;
    }
    -nearest(-(origin + x)) - origin
}

/// `y`, a position along the chart's height, on the grid, unless it stands
/// on `[lo, hi]`'s ends.
pub(crate) fn along_y(y: f64, lo: f64, hi: f64) -> f64 {
    if stays(y, lo, hi) {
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
        // snapped by where it stands on the page.
        let y = along_y(46.3, 0.0, 600.0);
        let on_slide = 20.0 + y;
        assert!(((on_slide / CELL).round() * CELL - on_slide).abs() < 1e-9);
        assert!((y - 46.3).abs() <= CELL / 2.0 + 1e-9);
        assert_eq!(along_y(0.0, 0.0, 600.0), 0.0);
        assert_eq!(along_y(600.0, 0.0, 600.0), 600.0);
        assert_eq!(along_x(14.803, 14.803, 900.0), 14.803);
    }

    #[test]
    fn a_position_between_two_lines_goes_to_the_upper_but_the_end_of_a_bar_to_the_lesser() {
        for cells in [10.5, 11.5] {
            let x = cells * CELL;
            assert!((along_x(x, 0.0, 100.0) / CELL - (cells + 0.5)).abs() < 1e-9);
            assert!((along_y(x, 0.0, 100.0) / CELL - (cells + 0.5)).abs() < 1e-9);
            assert!((bar_end(x, 0.0, 100.0) / CELL - (cells - 0.5)).abs() < 1e-9);
        }
        assert!((bar_end(10.6 * CELL, 0.0, 100.0) / CELL - 11.0).abs() < 1e-9);
        assert!((bar_end(100.0, 0.0, 100.0) / CELL - 312.0).abs() < 1e-9);
        assert_eq!(bar_end(0.1, 0.1, 100.0), 0.1);
    }

    #[test]
    fn the_origin_is_restored_when_the_guard_drops() {
        {
            let _guard = enter(0.1, 0.1);
        }
        assert!((along_x(10.1, 0.0, 100.0) - nearest(10.1)).abs() < 1e-9);
    }
}
