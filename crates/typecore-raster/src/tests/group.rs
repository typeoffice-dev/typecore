//! Groups: transform, clip, mask and opacity.

use typecore_draw::{Affine, Clip, Compose, EdgeMode, Group, Mask, MaskKind, Opacity};

use super::*;

fn whole(hex: &str) -> Item {
    filled(rect(0.0, 0.0, 40.0, 20.0), hex)
}

#[test]
fn a_group_moves_its_items_by_its_transform() {
    let mut group = Group::new(vec![filled(rect(0.0, 0.0, 4.0, 4.0), "FF0000")]);
    group.transform = Affine::translate(10.0, 5.0);
    let raster = drawn(&list(vec![Item::Group(group)]));
    assert_eq!(px(&raster, 10, 5), [255, 0, 0, 255]);
    assert_eq!(px(&raster, 1, 1), [0; 4]);
}

#[test]
fn a_clip_shows_only_the_points_inside_it() {
    let mut group = Group::new(vec![whole("FF0000")]);
    group.clip = Some(Clip {
        path: rect(10.0, 5.0, 10.0, 5.0),
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    });
    let raster = drawn(&list(vec![Item::Group(group)]));
    assert_eq!(px(&raster, 15, 7), [255, 0, 0, 255]);
    assert_eq!(px(&raster, 5, 7), [0; 4], "left of the clip");
    assert_eq!(px(&raster, 15, 15), [0; 4], "below the clip");
}

#[test]
fn a_clip_is_in_the_groups_own_space() {
    let mut group = Group::new(vec![whole("FF0000")]);
    group.transform = Affine::translate(20.0, 0.0);
    group.clip = Some(Clip {
        path: rect(0.0, 0.0, 5.0, 5.0),
        rule: FillRule::NonZero,
        edges: EdgeMode::Smooth,
    });
    let raster = drawn(&list(vec![Item::Group(group)]));
    assert_eq!(px(&raster, 22, 2), [255, 0, 0, 255]);
    // Drawn by the group past its clip's moved square.
    assert_eq!(px(&raster, 30, 10), [0; 4]);
}

#[test]
fn a_luminance_mask_shows_under_white_and_hides_under_black() {
    let mut group = Group::new(vec![whole("FF0000")]);
    group.mask = Some(Box::new(Mask {
        kind: MaskKind::Luminance,
        items: vec![
            filled(rect(0.0, 0.0, 20.0, 20.0), "FFFFFF"),
            filled(rect(20.0, 0.0, 20.0, 20.0), "000000"),
        ],
    }));
    let raster = drawn(&list(vec![Item::Group(group)]));
    assert_eq!(px(&raster, 5, 5), [255, 0, 0, 255]);
    assert_eq!(px(&raster, 30, 5), [0; 4]);
}

#[test]
fn an_alpha_mask_reads_alpha_not_colour() {
    let mut group = Group::new(vec![whole("FF0000")]);
    group.mask = Some(Box::new(Mask {
        kind: MaskKind::Alpha,
        items: vec![filled(rect(0.0, 0.0, 20.0, 20.0), "000000")],
    }));
    let raster = drawn(&list(vec![Item::Group(group)]));
    // Black is opaque: the alpha mask shows the group there.
    assert_eq!(px(&raster, 5, 5), [255, 0, 0, 255]);
    assert_eq!(px(&raster, 30, 5), [0; 4]);
}

#[test]
fn a_groups_opacity_fades_its_result_once() {
    let mut group = Group::new(vec![whole("FF0000"), whole("FF0000")]);
    group.opacity = Opacity::new(0.5).expect("an opacity");
    let raster = drawn(&list(vec![Item::Group(group)]));
    // Two opaque squares faded together, not each.
    assert!(near(px(&raster, 5, 5), [128, 0, 0, 128], 1));
}

/// Two drawings mixed at a quarter: the first faded to three quarters and the second, faded to a
/// quarter, added to it.
#[test]
fn an_added_group_mixes_with_the_items_before_it() {
    let faded = |square, opacity, compose| {
        let mut group = Group::new(vec![square]);
        group.opacity = Opacity::new(opacity).expect("an opacity");
        group.compose = compose;
        Item::Group(group)
    };
    let left = filled(rect(0.0, 0.0, 20.0, 40.0), "FF0000");
    let mixed = Group::new(vec![
        faded(whole("0000FF"), 0.75, Compose::Over),
        faded(left, 0.25, Compose::Plus),
    ]);
    let raster = drawn(&list(vec![Item::Group(mixed.clone())]));
    // Opaque where both are, and the first alone, faded, beside it.
    assert!(near(px(&raster, 5, 5), [64, 0, 191, 255], 1));
    assert!(near(px(&raster, 30, 5), [0, 0, 191, 191], 1));
    // The addition stays within its group: what lies behind shows through what the mix leaves.
    let raster = drawn(&list(vec![whole("00FF00"), Item::Group(mixed)]));
    assert!(near(px(&raster, 5, 5), [64, 0, 191, 255], 1));
    assert!(near(px(&raster, 30, 5), [0, 64, 191, 255], 1));
}

#[test]
fn a_transparent_group_draws_nothing() {
    let mut group = Group::new(vec![whole("FF0000")]);
    group.opacity = Opacity::new(0.0).expect("an opacity");
    let raster = drawn(&list(vec![Item::Group(group)]));
    assert!(raster.premultiplied().iter().all(|&b| b == 0));
}
