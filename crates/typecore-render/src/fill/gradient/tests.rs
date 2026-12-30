use typecore_draw::{Item, Paint, Path, Rect};

use super::*;
use crate::fill::rect_path::shape_path_pattern;
use crate::fill::tests::{gradient_of, opaque};
use crate::fill::tight_bounds;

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
/// [`linear_ends`] gives it on the page, scaled and unscaled.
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

/// How far along its run `fill`'s circle draws `at` over a box `w` by `h`.
fn share(fill: &GradientSpec, (w, h): (f64, f64), at: (f64, f64)) -> f64 {
    let focus = fill.center.expect("a start");
    let focus = (focus.0 * w, focus.1 * h);
    let ((cx, cy), r) = end_circle(fill, (0.0, 0.0, w, h), focus, POINT_PX);
    // The circle through `at` of those growing from the start to the end circle.
    let (dx, dy) = (cx - focus.0, cy - focus.1);
    let (px, py) = (at.0 - focus.0, at.1 - focus.1);
    let a = r * r - dx * dx - dy * dy;
    let b = px * dx + py * dy;
    (libm::hypot(b, a.sqrt() * libm::hypot(px, py)) - b) / a
}

/// PowerPoint 16.114 drew the stops of circular overlays at these places of a box 80 by 560
/// (`testing/powerpoint-probes/overlay-blends`, `make_run_deck.py`): half of the run is green,
/// three quarters blue. A fill's circle starting 336 below the box's middle grows past the box.
#[test]
fn a_circular_overlay_runs_to_the_circle_round_its_box() {
    let tall = (80.0, 560.0);
    let circle = |start: (f64, f64), overlays| {
        let mut fill = red_to_blue(0.0, false);
        fill.kind = GradientKind::Circle;
        fill.center = Some(start);
        fill.overlays = overlays;
        fill
    };
    // The half diagonal is 282.8, and the starts lie 0, 336 and 728 from the middle.
    for (start, reach) in [(0.5, 282.8), (1.1, 618.8), (1.8, 1010.8)] {
        let fill = circle((0.5, start), true);
        for along in [0.5, 0.75] {
            let at = (40.0, start * 560.0 - along * reach);
            let drawn = share(&fill, tall, at);
            assert!(
                (drawn - along).abs() < 0.005,
                "{start}: {drawn} for {along}"
            );
        }
    }
    let grown = share(&circle((0.5, 1.1), false), tall, (40.0, 0.0));
    assert!((grown - 616.0 / 673.3).abs() < 0.005, "{grown}");
}

/// The part of the box an `a:fillToRect` leaves holds the first stop, and the bands run on from it to
/// the sides it does not reach.
#[test]
fn a_rect_path_gradient_runs_out_from_the_part_its_insets_leave() {
    let drawn = |start: RelRect| {
        let mut fill = red_to_blue(0.0, false);
        fill.kind = GradientKind::Rectangle;
        fill.center = Some((0.25, 0.25));
        fill.start = Some(Box::new(start));
        let area = Rect::new(0.0, 0.0, 300.0, 200.0);
        match gradient_paint(&fill, area, Some((300.0, 200.0))) {
            Ok(Some(Paint::Pattern(p))) => p.items.clone(),
            other => panic!("a pattern, not {other:?}"),
        }
    };
    let inner = |items: &[Item]| match items.last() {
        Some(Item::Path(p)) => {
            let fill = p.fill.as_ref().map(|f| f.paint.clone());
            assert_eq!(fill, Some(Paint::Solid(opaque("FF0000"))));
            tight_bounds(&p.path)
        }
        other => panic!("the part itself, not {other:?}"),
    };
    let part = drawn(RelRect {
        left: 0.2,
        top: 0.2,
        right: 0.6,
        bottom: 0.6,
    });
    assert_eq!(part.len(), 5);
    let at = inner(&part);
    for (got, want) in [
        (at.x, 60.0),
        (at.y, 40.0),
        (at.width, 60.0),
        (at.height, 40.0),
    ] {
        assert!((got - want).abs() < 1e-9, "{at:?}");
    }
    let whole = drawn(RelRect::default());
    assert_eq!(whole.len(), 1);
    assert_eq!(inner(&whole), Rect::new(0.0, 0.0, 300.0, 200.0));
}

/// A path along the shape lays the outline into boxes between what the insets leave of the box and the
/// whole box.
#[test]
fn a_shape_path_gradient_grows_from_the_part_its_insets_leave() {
    let mut fill = red_to_blue(0.0, false);
    fill.kind = GradientKind::Shape;
    fill.start = Some(Box::new(RelRect {
        left: 0.2,
        top: 0.4,
        right: 0.6,
        bottom: 0.6,
    }));
    let size = (300.0, 200.0);
    let outline = Path::rect(Rect::new(0.0, 0.0, size.0, size.1)).expect("a box");
    let Ok(Some(Paint::Pattern(p))) = shape_path_pattern(&fill, &outline, size) else {
        panic!("a pattern");
    };
    let ring = |n: usize| match &p.items[n] {
        Item::Group(g) => match &g.items[0] {
            Item::Path(path) => tight_bounds(&path.path.transformed(g.transform)),
            other => panic!("a ring, not {other:?}"),
        },
        other => panic!("a ring, not {other:?}"),
    };
    // Half of the way out, of 64 rings: the start runs from 60 to 120 across and is no higher than a
    // line at 80.
    let half = ring(32);
    let want = [
        (half.x, 30.0),
        (half.y, 40.0),
        (half.width, 180.0),
        (half.height, 100.0),
    ];
    for (got, want) in want {
        assert!((got - want).abs() < 1e-9, "{half:?}");
    }
}
