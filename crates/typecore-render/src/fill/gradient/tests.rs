use slideglance_draw::{Item, Paint, Rect};

use super::*;
use crate::fill::tests::{gradient_of, opaque};

fn red_to_blue(angle: f64, scaled: bool) -> GradientSpec {
    let mut g = gradient_of(&[(0.0, opaque("FF0000")), (1.0, opaque("0000FF"))]);
    g.angle = angle;
    g.scaled = scaled;
    g
}

#[test]
fn a_rect_path_gradient_is_four_bands_meeting_at_the_start() {
    let mut fill = red_to_blue(0.0, false);
    fill.kind = GradientKind::Rectangle;
    fill.center = Some((0.5, 0.5));
    let Ok(Some(Paint::Pattern(p))) = gradient_paint(
        &fill,
        Rect::new(0.0, 0.0, 300.0, 200.0),
        Some((300.0, 200.0)),
    ) else {
        panic!("a pattern");
    };
    assert_eq!(p.items.len(), 4);
    // The top side runs from the start straight up to the box's top.
    let Item::Path(top) = &p.items[0] else {
        panic!("a band");
    };
    let Some(Paint::Linear(lin)) = top.fill.as_ref().map(|f| &f.paint) else {
        panic!("a linear band");
    };
    assert_eq!(
        (lin.start.x, lin.start.y, lin.end.x, lin.end.y),
        (150.0, 100.0, 150.0, 0.0)
    );
}

/// The 4 by 2 inch shapes PowerPoint 16.113 for Mac drew (saved as PDF, the
/// axial shading's coordinates read in the shape's EMU): every oblique
/// gradient ends on the box's corners, scaled ones with their bands along
/// the stretched unit square's lines.
#[test]
fn a_shape_gradient_ends_where_powerpoint_ends_it() {
    let (w, h) = (3_657_600.0, 1_828_800.0);
    for (angle, scaled, start, end) in [
        (
            30.0,
            true,
            (592_518.0, -513_136.0),
            (3_065_082.0, 2_341_936.0),
        ),
        (
            30.0,
            false,
            (61_253.0, -106_094.0),
            (3_596_347.0, 1_934_894.0),
        ),
        (
            60.0,
            true,
            (1_444_464.0, -416_981.0),
            (2_213_136.0, 2_245_781.0),
        ),
        (
            60.0,
            false,
            (975_653.0, -563_294.0),
            (2_681_947.0, 2_392_094.0),
        ),
        (
            135.0,
            false,
            (3_200_400.0, -457_200.0),
            (457_200.0, 2_286_000.0),
        ),
    ] {
        let (from, to) = linear_ends(&red_to_blue(angle, scaled), 0.0, 0.0, w, h);
        let close =
            |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 2.0 && (a.1 - b.1).abs() < 2.0;
        assert!(
            close(from, start) && close(to, end),
            "{angle} scaled {scaled}: {from:?} -> {to:?}, PowerPoint {start:?} -> {end:?}"
        );
    }
}

/// A scaled 45 degree gradient runs corner to corner of the unit square.
#[test]
fn a_scaled_diagonal_runs_corner_to_corner() {
    let Ok(Some(Paint::Linear(lin))) = gradient_paint(
        &red_to_blue(45.0, true),
        Rect::new(0.0, 0.0, 400.0, 100.0),
        Some((400.0, 100.0)),
    ) else {
        panic!("a linear gradient");
    };
    assert_eq!(
        (lin.start.x, lin.start.y, lin.end.x, lin.end.y),
        (0.0, 0.0, 1.0, 1.0)
    );
}

/// The unit-square ends paint every point of the box with the share
/// [`linear_ends`] gives it on the slide, scaled and unscaled.
#[test]
fn the_unit_square_ends_agree_with_the_slides() {
    let (w, h) = (400.0, 100.0);
    for angle in [0.0, 30.0, 60.0, 90.0, 135.0, 250.0] {
        for scaled in [true, false] {
            let fill = red_to_blue(angle, scaled);
            let ((sx1, sy1), (sx2, sy2)) = linear_ends(&fill, 0.0, 0.0, w, h);
            let ((ux1, uy1), (ux2, uy2)) = unit_ends(&fill, w, h);
            for (px, py) in [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h), (130.0, 70.0)] {
                let along = |x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64| {
                    let (dx, dy) = (x2 - x1, y2 - y1);
                    ((x - x1) * dx + (y - y1) * dy) / (dx * dx + dy * dy)
                };
                let slide = along(sx1, sy1, sx2, sy2, px, py);
                let unit = along(ux1, uy1, ux2, uy2, px / w, py / h);
                assert!(
                    (slide - unit).abs() < 1e-9,
                    "{angle} scaled {scaled} at ({px}, {py}): {slide} vs {unit}"
                );
            }
        }
    }
}

#[test]
fn an_upright_gradient_is_laid_over_the_covering_box_and_turned_back() {
    let Ok(Some(Paint::Linear(lin))) =
        upright_gradient(&red_to_blue(0.0, false), 90.0, 200.0, 100.0)
    else {
        panic!("a linear gradient");
    };
    // The covering box of a 200 by 100 frame turned a quarter is 100 by 200
    // at (50, -50): the gradient runs across its width.
    assert!((lin.start.x - 50.0).abs() < 1e-9 && (lin.end.x - 150.0).abs() < 1e-9);
    assert_eq!(lin.transform, Affine::rotate(-90.0, 100.0, 50.0));
}
