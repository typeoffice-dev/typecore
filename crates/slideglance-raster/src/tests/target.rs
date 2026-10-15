//! The target: its size, its limits, its determinism and its PNG.

use super::*;

#[test]
fn the_target_is_the_slide_times_the_scale_rounded() {
    let raster = render(&list(Vec::new()), &[], 2.5).expect("drawn");
    assert_eq!((raster.width(), raster.height()), (100, 50));
    assert!(
        raster.premultiplied().iter().all(|&b| b == 0),
        "transparent"
    );
}

#[test]
fn a_scale_that_is_not_a_number_above_zero_is_refused() {
    for scale in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(matches!(
            render(&list(Vec::new()), &[], scale),
            Err(RasterError::Scale(_))
        ));
    }
}

#[test]
fn a_target_past_the_pixel_budget_is_refused_before_it_is_allocated() {
    // 40 by 20 px at 600: 24000 by 12000, past 2^26 pixels.
    assert!(matches!(
        render(&list(Vec::new()), &[], 600.0),
        Err(RasterError::TooLarge { .. })
    ));
}

#[test]
fn an_invalid_list_is_refused() {
    let mut l = list(Vec::new());
    l.items = vec![Item::Path(PathItem {
        fill: None,
        ..PathItem::filled(rect(0.0, 0.0, 1.0, 1.0), solid("000000"))
    })];
    assert!(matches!(drawn_err(&l), RasterError::Invalid(_)));
}

fn drawn_err(list: &DisplayList) -> RasterError {
    match render(list, &[], 1.0) {
        Err(e) => e,
        Ok(_) => panic!("refused"),
    }
}

#[test]
fn the_same_list_gives_the_same_pixels_and_the_same_png() {
    let l = list(vec![
        filled(rect(3.3, 2.7, 20.0, 9.1), "336699"),
        filled(rect(10.0, 5.0, 25.5, 12.25), "FF8800"),
    ]);
    let (a, b) = (drawn(&l), drawn(&l));
    assert_eq!(a.premultiplied(), b.premultiplied());
    assert_eq!(a.to_png().expect("a PNG"), b.to_png().expect("a PNG"));
}

#[test]
fn straight_pixels_divide_by_alpha() {
    let half = Item::Path(PathItem::filled(
        rect(0.0, 0.0, 40.0, 20.0),
        Fill {
            paint: Paint::Solid(color("FF0000", 0.5)),
            rule: FillRule::NonZero,
        },
    ));
    let raster = drawn(&list(vec![half]));
    let p = px(&raster, 5, 5);
    assert!(near(p, [128, 0, 0, 128], 1), "{p:?}");
    let straight = &raster.straight()[..4];
    assert!(near(
        [straight[0], straight[1], straight[2], straight[3]],
        [255, 0, 0, 128],
        1
    ));
}

#[test]
fn render_items_draws_a_fragment_through_its_map() {
    let l = list(vec![filled(rect(10.0, 10.0, 4.0, 4.0), "00FF00")]);
    // The fragment around the square, at twice the size.
    let raster = render_items(
        &l,
        &[],
        &l.items,
        slideglance_draw::Affine::scale(2.0, 2.0)
            .then(slideglance_draw::Affine::translate(-10.0, -10.0)),
        8,
        8,
    )
    .expect("drawn");
    assert_eq!(px(&raster, 0, 0), [0, 255, 0, 255]);
    assert_eq!(px(&raster, 7, 7), [0, 255, 0, 255]);
}
