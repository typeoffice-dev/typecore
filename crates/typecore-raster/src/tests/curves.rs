//! Curves cover what the exact curve does, not what a coarse polygon inside it does.

use std::f64::consts::PI;

use typecore_draw::{Clip, EdgeMode, Group, PathBuilder, Stroke};

use super::*;

/// The disc of `radius` about the middle of the 40 by 20 px slide.
fn disc(radius: f64) -> Path {
    discs(&[(20.0, radius)])
}

/// One path of discs, each about a point so many px along the line through the middle of the
/// slide and of a radius.
fn discs(places: &[(f64, f64)]) -> Path {
    let mut b = PathBuilder::new();
    for &(x, radius) in places {
        b.move_to(x - radius, 10.0);
        for x in [x + radius, x - radius] {
            b.arc_to(
                (radius, radius),
                0.0,
                false,
                true,
                typecore_draw::Point::new(x, 10.0),
            );
        }
        b.close();
    }
    b.finish().expect("a path")
}

/// How much of the target `item` covers at 16 pixels to the px, in pixels.
fn covered(item: Item) -> f64 {
    let raster = render(&list(vec![item]), &[], 16.0).expect("drawn");
    raster
        .premultiplied()
        .iter()
        .skip(3)
        .step_by(4)
        .map(|&a| f64::from(a))
        .sum::<f64>()
        / 255.0
}

/// The radius of the disc that covers `area` pixels.
fn radius_of(area: f64) -> f64 {
    (area / PI).sqrt()
}

#[test]
fn a_disc_keeps_its_radius() {
    let radius = radius_of(covered(filled(disc(9.0), "000000")));
    assert!((radius - 144.0).abs() < 0.03, "{radius}");
}

#[test]
fn a_curved_stroke_keeps_both_its_edges() {
    let stroke = Stroke::new(Paint::Solid(color("000000", 1.0)), 2.0).expect("a stroke");
    let inside = |hole: f64| {
        let ring = Item::Path(PathItem::stroked(disc(8.0), stroke.clone()));
        let inner = filled(disc(hole), "000000");
        covered(Item::Group(Group::new(vec![ring, inner])))
    };
    // With a disc over its hole's edge only the outer edge is left; without one both count.
    let outer = radius_of(inside(8.0));
    assert!((outer - 144.0).abs() < 0.03, "{outer}");
    let ring = covered(Item::Path(PathItem::stroked(disc(8.0), stroke.clone())));
    let inner = radius_of(PI * outer * outer - ring);
    assert!((inner - 112.0).abs() < 0.03, "{inner}");
}

#[test]
fn a_curved_clip_keeps_its_radius() {
    let mut group = Group::new(vec![filled(rect(0.0, 0.0, 40.0, 20.0), "000000")]);
    group.clip = Some(Clip {
        path: disc(9.0),
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    });
    let radius = radius_of(covered(Item::Group(group)));
    assert!((radius - 144.0).abs() < 0.03, "{radius}");
}

#[test]
fn a_curve_past_a_side_leaves_the_pixels_inside_alone() {
    // A slab whose left end is an arc far outside the slide.
    let mut b = PathBuilder::new();
    b.move_to(-500.0, 5.0)
        .line_to(30.0, 5.0)
        .line_to(30.0, 15.0)
        .line_to(-500.0, 15.0)
        .arc_to(
            (5.0, 5.0),
            0.0,
            false,
            true,
            typecore_draw::Point::new(-500.0, 5.0),
        );
    b.close();
    let area = covered(filled(b.finish().expect("a path"), "000000"));
    assert!((area - 480.0 * 160.0).abs() < 1.0, "{area}");
}

#[test]
fn a_disc_that_reaches_far_past_the_slide_keeps_its_edge() {
    // It begins in the middle of the slide and ends 640,000 pixels past it.
    let disc = discs(&[(20_020.0, 20_000.0)]);
    let area = covered(filled(disc, "000000"));
    assert!((area - 320.0 * 320.0).abs() < 0.1 * 320.0, "{area}");
}

#[test]
fn a_disc_keeps_its_radius_beside_one_of_its_path_that_reaches_far() {
    let radius = radius_of(covered(filled(discs(&[(20.0, 9.0), (2e9, 1e9)]), "000000")));
    assert!((radius - 144.0).abs() < 0.03, "{radius}");
}
