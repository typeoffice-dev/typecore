//! Effect lists (`a:effectLst`).

use super::*;

#[test]
fn a_preset_shadow_offsets_the_alpha_along_its_direction() {
    let (items, notes) = drawn(&list(preset(1)));
    let prims = body_primitives(&items);
    assert!(prims.contains(&Primitive::Offset {
        input: Input::SourceAlpha,
        dx: 20.0,
        dy: 0.0
    }));
    assert!(notes.is_empty(), "a drop preset is drawn as written");
    assert_eq!(floods(&prims), [rgb("FF0000")]);
}

#[test]
fn a_shadow_that_does_not_turn_with_the_shape_is_laid_on_the_page() {
    // Slide 24 of the probe document: @rotWithShape 0 keeps a @dir 0 shadow level
    // under a shape turned 30 degrees, so the copy undoes the turn.
    let turned = frame(300.0, 200.0, 30.0);
    let copy_of = |rotate: bool| {
        let (items, _) = drawn_on(
            &list(EffectList {
                outer_shadow: Some(shadow(rotate, "ctr")),
                ..EffectList::default()
            }),
            &turned,
        );
        copies(&items)[0].transform
    };
    // Laid on the page, the copy turned by the shape's group lands 30 px to
    // the right of the body's centre on the page: undo the turn, offset,
    // turn back.
    let fixed = copy_of(false);
    let centre = Affine::rotate(30.0, 150.0, 100.0)
        .then(fixed)
        .apply(Point::new(150.0, 100.0));
    assert!(
        (centre.x - 180.0).abs() < 1e-9 && (centre.y - 100.0).abs() < 1e-9,
        "{centre:?}"
    );
    // Slide 23: @rotWithShape 1 leaves the copy in the shape's own box.
    assert_eq!(copy_of(true), Affine::translate(30.0, 0.0));
}

#[test]
fn a_plain_outer_shadow_is_a_copy_and_the_body_is_not_filtered() {
    let (items, _) = drawn(&list(EffectList {
        outer_shadow: Some(OuterShadow {
            blur: 12.0,
            ..shadow(true, "b")
        }),
        ..EffectList::default()
    }));
    assert_eq!(items.len(), 2);
    assert!(matches!(items.last(), Some(Item::Path(_))));
    let copy = copies(&items)[0];
    let filter = copy.filter.as_ref().expect("the shadow's filter");
    assert_eq!(filter.space(), FilterSpace::Srgb);
    // The blur is a third of the radius; the region reaches three deviations
    // and eight px of ink past the box.
    assert!(filter.primitives().contains(&Primitive::GaussianBlur {
        input: Input::SourceAlpha,
        std_dev_x: 4.0,
        std_dev_y: 4.0
    }));
    assert_eq!(filter.region(), Rect::new(-20.0, -20.0, 340.0, 240.0));
}

#[test]
fn a_shadow_beside_a_glow_stays_in_the_chain() {
    let (items, _) = drawn(&list(EffectList {
        outer_shadow: Some(shadow(true, "b")),
        glow: Some((10.0, rgb("00FF00"))),
        ..EffectList::default()
    }));
    assert_eq!(items.len(), 1, "no copy");
    let prims = body_primitives(&items);
    assert!(offsets(&prims).contains(&(30.0, 0.0)));
}

#[test]
fn a_blur_that_does_not_grow_is_cut_to_the_box() {
    let blur = |grow| {
        list(EffectList {
            blur: Some((13.333, grow)),
            ..EffectList::default()
        })
    };
    let (kept, _) = drawn(&blur(false));
    let prims = body_primitives(&kept);
    assert!(prims.contains(&Primitive::GaussianBlur {
        input: Input::SourceGraphic,
        std_dev_x: 4.44,
        std_dev_y: 4.44
    }));
    assert!(prims.iter().any(|p| matches!(p, Primitive::Image { .. })));
    let (grown, _) = drawn(&blur(true));
    assert!(
        !body_primitives(&grown)
            .iter()
            .any(|p| matches!(p, Primitive::Image { .. }))
    );
}

#[test]
fn a_perspective_preset_stands_its_copy_on_the_bottom_sheared() {
    // shdw3: half height on the box's bottom, the top leaning left by 0.866
    // of the box's height.
    let (items, notes) = drawn(&list(preset(3)));
    assert!(notes.is_empty());
    let expected = Affine::translate(170.0, 200.0)
        .then(Affine::scale(1.0, 0.5))
        .then(Affine::skew_x(40.893))
        .then(Affine::translate(-150.0, -200.0));
    assert_eq!(copies(&items)[0].transform, expected);
    // shdw8 mirrors below the bottom and leans the other way.
    let (items, _) = drawn(&list(preset(8)));
    let expected = Affine::translate(170.0, 200.0)
        .then(Affine::scale(1.0, -0.5))
        .then(Affine::skew_x(-40.893))
        .then(Affine::translate(-150.0, -200.0));
    assert_eq!(copies(&items)[0].transform, expected);
}

#[test]
fn a_sheared_preset_beside_a_scaled_outer_shadow_keeps_its_shear_under_it() {
    // PowerPoint drew `shdw3` beside a scaled outer shadow as it drew it
    // alone, and drew the outer shadow over the preset's.
    let mut effects = preset(3);
    effects.outer_shadow = Some(OuterShadow {
        blur: 0.0,
        distance: 10.0,
        direction: 45.0,
        color: rgb("00B050"),
        scale: (0.6, 0.6),
        skew: (0.0, 0.0),
        alignment: "tl".into(),
        rotate_with_shape: false,
    });
    let (items, notes) = drawn(&list(effects));
    assert!(notes.is_empty(), "{notes:?}");
    let alone = drawn(&list(preset(3))).0;
    let drawn = copies(&items);
    assert_eq!(drawn.len(), 2);
    assert_eq!(drawn[0].transform, copies(&alone)[0].transform);
    assert_eq!(
        drawn[1].transform,
        Affine::translate(7.07, 7.07)
            .then(Affine::scale(0.6, 0.6))
            .then(Affine::translate(0.0, 0.0))
    );
}

#[test]
fn the_scaling_presets_hold_their_measured_corner() {
    let (small, _) = drawn(&list(preset(9)));
    assert_eq!(
        copies(&small)[0].transform,
        Affine::translate(20.0, 0.0)
            .then(Affine::scale(0.75, 0.75))
            .then(Affine::translate(0.0, 0.0))
    );
    let (large, _) = drawn(&list(preset(10)));
    assert_eq!(
        copies(&large)[0].transform,
        Affine::translate(320.0, 200.0)
            .then(Affine::scale(1.25, 1.25))
            .then(Affine::translate(-300.0, -200.0))
    );
}

#[test]
fn the_doubled_presets_draw_a_fainter_second_copy() {
    let (far, _) = drawn(&list(preset(13)));
    let prims = body_primitives(&far);
    assert!(offsets(&prims).contains(&(40.0, 0.0)));
    assert!(floods(&prims).iter().any(|c| (c.alpha - 0.6).abs() < 1e-12));
    let (back, _) = drawn(&list(preset(17)));
    assert!(offsets(&body_primitives(&back)).contains(&(-20.0, 0.0)));
    let (one, _) = drawn(&list(preset(1)));
    assert_eq!(offsets(&body_primitives(&one)).len(), 1);
}

#[test]
fn a_solid_fill_overlay_blends_over_the_shape() {
    let (items, notes) = drawn(&list(EffectList {
        fill_overlay: Some(FillOverlay {
            blend: Blend::Multiply,
            fill: FillSpec::Solid(rgb("FF0000")),
        }),
        ..EffectList::default()
    }));
    assert!(notes.is_empty());
    let prims = body_primitives(&items);
    assert!(matches!(
        prims.last(),
        Some(Primitive::Blend {
            mode: BlendMode::Multiply,
            input2: Input::SourceGraphic,
            ..
        })
    ));
}

#[test]
fn a_gradient_fill_overlay_is_laid_over_the_box_and_multiplied() {
    let gradient = gradient_of(&[(0.0, rgb("FF0000")), (1.0, rgb("FFFF00"))]);
    let (items, _) = drawn(&list(EffectList {
        fill_overlay: Some(FillOverlay {
            blend: Blend::Over,
            fill: FillSpec::Gradient(gradient),
        }),
        ..EffectList::default()
    }));
    let prims = body_primitives(&items);
    assert!(prims.iter().any(|p| matches!(p, Primitive::Image { .. })));
    assert!(matches!(
        prims.last(),
        Some(Primitive::Blend {
            mode: BlendMode::Multiply,
            ..
        })
    ));
}

#[test]
fn an_overlay_that_paints_nothing_draws_nothing_as_powerpoint_does() {
    let (items, notes) = drawn(&list(EffectList {
        fill_overlay: Some(FillOverlay {
            blend: Blend::Over,
            fill: FillSpec::None,
        }),
        ..EffectList::default()
    }));
    assert!(matches!(items.as_slice(), [Item::Path(_)]));
    assert!(notes.is_empty(), "{notes:?}");
}

fn reflection() -> EffectsSpec {
    list(EffectList {
        reflection: Some(Reflection {
            blur: 0.0,
            start_alpha: 0.6,
            start_position: 0.0,
            end_alpha: 0.0,
            end_position: 0.9,
            distance: 0.0,
            direction: 90.0,
            fade_direction: 90.0,
            scale: (1.0, -1.0),
            skew: (0.0, 0.0),
            alignment: "bl".to_owned(),
            rotate_with_shape: true,
        }),
        ..EffectList::default()
    })
}

/// Where the top of the box stands in the reflection of the body `extent` places, and where the
/// fade begins and ends, down the box.
fn reflected(extent: &Extent<'_>) -> (f64, f64, f64) {
    let mut list = DisplayList::new(960.0, 540.0).expect("a list");
    let items = apply(
        &reflection(),
        body(),
        *extent,
        None,
        &mut list,
        &mut Notes::new(),
    );
    let items = items.expect("drawn");
    let copy = copies(&items)[0];
    assert!(copy.filter.is_none(), "no blur, no filter");
    let Some(Item::Group(inner)) = copy.items.first() else {
        panic!("the faded body");
    };
    let mask = inner.mask.as_ref().expect("a fade");
    let Some(Item::Group(laid)) = mask.items.first() else {
        panic!("the fade laid on the copy");
    };
    let Some(Item::Path(path)) = laid.items.first() else {
        panic!("a painted box");
    };
    let Some(Paint::Linear(fade)) = path.fill.as_ref().map(|fill| &fill.paint) else {
        panic!("a straight fade");
    };
    let at = copy.transform.then(laid.transform);
    (
        copy.transform.apply(Point::new(0.0, 0.0)).y,
        at.apply(fade.start).y,
        at.apply(fade.end).y,
    )
}

fn assert_near(a: (f64, f64, f64), b: (f64, f64, f64)) {
    let off = [a.0 - b.0, a.1 - b.1, a.2 - b.2];
    assert!(off.iter().all(|d| d.abs() < 1e-9), "{a:?}, not {b:?}");
}

/// Turned over about the foot of the box, faded from there to where its top falls.
#[test]
fn a_reflection_is_a_faded_copy() {
    let frame = frame(300.0, 200.0, 0.0);
    assert_near(reflected(&Extent::from(&frame)), (400.0, 200.0, 400.0));
}

/// An outline that is not the box, and words reaching past it over its head.
#[test]
fn a_reflection_is_laid_by_the_outline_and_faded_across_the_words() {
    let frame = frame(300.0, 200.0, 0.0);
    let upper = Extent {
        outline: Rect::new(0.0, 0.0, 300.0, 120.0),
        ..Extent::from(&frame)
    };
    assert_near(reflected(&upper), (240.0, 120.0, 240.0));
    let worded = Extent {
        words: Some(Rect::new(-20.0, -16.0, 340.0, 80.0)),
        ..Extent::from(&frame)
    };
    assert_near(reflected(&worded), (400.0, 200.0, 416.0));
}

/// A line centred on an outline reaches half its width past it, one inside it not at all.
#[test]
fn the_box_of_an_element_counts_its_line() {
    let frame = frame(300.0, 200.0, 0.0);
    let geometry = Geometry::of(None);
    let extent = Extent::of(&frame, Some(&geometry), 12.0).expect("a box");
    assert_eq!(extent.outline, Rect::new(-12.0, -12.0, 324.0, 224.0));
}

#[test]
fn the_body_box_bounds_the_chain_filter() {
    let (items, _) = drawn(&dag(true, vec![DagEffect::Blur(30.0)]));
    let Some(Item::Group(g)) = items.last() else {
        panic!("a filtered body");
    };
    assert_eq!(
        g.filter.as_ref().map(|f| f.region()),
        Some(Rect::new(-150.0, -100.0, 600.0, 400.0))
    );
}
