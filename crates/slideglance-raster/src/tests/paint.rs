//! Paints: gradients with their spread and transform, and patterns.

use slideglance_draw::{Affine, LinearGradient, Pattern, Point, RadialGradient, Spread};

use super::*;

fn linear(spread: Spread) -> Item {
    let gradient = LinearGradient {
        start: Point::new(10.0, 0.0),
        end: Point::new(20.0, 0.0),
        stops: stops(&[(0.0, "FF0000"), (1.0, "0000FF")]),
        spread,
        transform: Affine::IDENTITY,
    };
    Item::Path(PathItem::filled(
        rect(0.0, 0.0, 40.0, 20.0),
        Fill {
            paint: Paint::Linear(Box::new(gradient)),
            rule: FillRule::NonZero,
        },
    ))
}

#[test]
fn a_linear_gradient_runs_between_its_ends_and_pads_past_them() {
    let raster = drawn(&list(vec![linear(Spread::Pad)]));
    assert!(near(px(&raster, 2, 5), [255, 0, 0, 255], 2));
    assert!(near(px(&raster, 35, 5), [0, 0, 255, 255], 2));
    let mid = px(&raster, 15, 5);
    assert!(mid[0] > 80 && mid[2] > 80, "{mid:?}");
}

#[test]
fn a_repeated_gradient_starts_over_and_a_reflected_one_turns_back() {
    // Pixel 22 is 0.25 past the end: red-ish when repeating, blue-ish
    // when reflecting.
    let repeat = px(&drawn(&list(vec![linear(Spread::Repeat)])), 22, 5);
    assert!(repeat[0] > repeat[2], "{repeat:?}");
    let reflect = px(&drawn(&list(vec![linear(Spread::Reflect)])), 22, 5);
    assert!(reflect[2] > reflect[0], "{reflect:?}");
}

#[test]
fn a_gradient_is_placed_by_its_transform() {
    let gradient = LinearGradient {
        start: Point::new(0.0, 0.0),
        end: Point::new(10.0, 0.0),
        stops: stops(&[(0.0, "FF0000"), (1.0, "0000FF")]),
        spread: Spread::Pad,
        transform: Affine::translate(20.0, 0.0),
    };
    let item = Item::Path(PathItem::filled(
        rect(0.0, 0.0, 40.0, 20.0),
        Fill {
            paint: Paint::Linear(Box::new(gradient)),
            rule: FillRule::NonZero,
        },
    ));
    let raster = drawn(&list(vec![item]));
    assert!(near(px(&raster, 15, 5), [255, 0, 0, 255], 2));
    assert!(near(px(&raster, 35, 5), [0, 0, 255, 255], 2));
}

#[test]
fn a_radial_gradient_runs_from_its_focus_to_its_circle() {
    let gradient = RadialGradient::new(
        Point::new(20.0, 10.0),
        8.0,
        Point::new(20.0, 10.0),
        0.0,
        stops(&[(0.0, "FFFFFF"), (1.0, "000000")]),
    )
    .expect("a gradient");
    let item = Item::Path(PathItem::filled(
        rect(0.0, 0.0, 40.0, 20.0),
        Fill {
            paint: Paint::Radial(Box::new(gradient)),
            rule: FillRule::NonZero,
        },
    ));
    let raster = drawn(&list(vec![item]));
    assert!(px(&raster, 20, 10)[0] > 230);
    assert!(px(&raster, 2, 10)[0] < 5);
}

#[test]
fn a_one_colour_gradient_paints_that_colour() {
    let gradient = LinearGradient {
        start: Point::new(0.0, 0.0),
        end: Point::new(0.0, 0.0),
        stops: stops(&[(0.0, "FF0000"), (1.0, "00FF00")]),
        spread: Spread::Pad,
        transform: Affine::IDENTITY,
    };
    let item = Item::Path(PathItem::filled(
        rect(0.0, 0.0, 40.0, 20.0),
        Fill {
            paint: Paint::Linear(Box::new(gradient)),
            rule: FillRule::NonZero,
        },
    ));
    // A line of no length paints its last stop.
    assert_eq!(px(&drawn(&list(vec![item])), 5, 5), [0, 255, 0, 255]);
}

#[test]
fn a_pattern_repeats_its_tile_from_the_tiles_corner() {
    // A 4 by 4 tile at 1, 1 whose top-left quarter is black.
    let pattern = Pattern::new(
        Rect::new(1.0, 1.0, 4.0, 4.0),
        Affine::IDENTITY,
        vec![filled(rect(0.0, 0.0, 2.0, 2.0), "000000")],
    )
    .expect("a pattern");
    let item = Item::Path(PathItem::filled(
        rect(0.0, 0.0, 40.0, 20.0),
        Fill {
            paint: Paint::Pattern(Box::new(pattern)),
            rule: FillRule::NonZero,
        },
    ));
    let raster = drawn(&list(vec![item]));
    for (x, y) in [(1, 1), (5, 1), (9, 5), (2, 2)] {
        assert_eq!(px(&raster, x, y)[3], 255, "{x}, {y}");
    }
    for (x, y) in [(3, 1), (1, 3), (7, 7), (0, 0)] {
        assert_eq!(px(&raster, x, y)[3], 0, "{x}, {y}");
    }
}

#[test]
fn a_pattern_paints_a_stroke_too() {
    let pattern = Pattern::new(
        Rect::new(0.0, 0.0, 2.0, 2.0),
        Affine::IDENTITY,
        vec![filled(rect(0.0, 0.0, 2.0, 2.0), "00FF00")],
    )
    .expect("a pattern");
    let stroke =
        slideglance_draw::Stroke::new(Paint::Pattern(Box::new(pattern)), 4.0).expect("a stroke");
    let raster = drawn(&list(vec![Item::Path(PathItem::stroked(
        rect(10.0, 5.0, 20.0, 10.0),
        stroke,
    ))]));
    assert_eq!(px(&raster, 10, 10), [0, 255, 0, 255]);
    assert_eq!(px(&raster, 20, 10), [0; 4]);
}
