//! Effect lists (`a:effectLst`).

use super::*;

/// The primitives of a copy's filter.
fn cast_primitives(copy: &Group) -> Vec<Primitive> {
    let filter = copy.filter.as_ref().expect("a filter");
    filter.primitives().to_vec()
}

#[test]
fn a_preset_shadow_is_a_copy_moved_along_its_direction() {
    let (items, notes) = drawn(&list(preset(1)));
    assert!(matches!(items.last(), Some(Item::Path(_))));
    let [copy] = copies(&items)[..] else {
        panic!("one copy");
    };
    assert_eq!(copy.transform, Affine::translate(20.0, 0.0));
    assert!(notes.is_empty(), "a drop preset is drawn as written");
    assert_eq!(floods(&cast_primitives(copy)), [rgb("FF0000")]);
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

/// Whether a filter lies over what `copy` is of.
fn is_of_the_filtered(copy: &Group) -> bool {
    let Some(Item::Group(inner)) = copy.items.first() else {
        panic!("what is copied");
    };
    matches!(inner.items.first(), Some(Item::Group(face)) if face.filter.is_some())
}

/// PowerPoint 16.114 drew an outer shadow larger by the glow and as soft as soft edges left the
/// box, and a preset one as it drew it alone.
#[test]
fn an_outer_shadow_is_cast_from_the_glow_and_the_soft_edges_and_a_preset_one_is_not() {
    let glow = EffectList {
        glow: Some((10.0, rgb("00FF00"))),
        ..EffectList::default()
    };
    let soft = EffectList {
        soft_edge: Some(10.0),
        ..EffectList::default()
    };
    for beside in [glow, soft] {
        let (items, _) = drawn(&list(EffectList {
            outer_shadow: Some(shadow(true, "b")),
            preset_shadow: preset(1).preset_shadow,
            ..beside
        }));
        // The glow lies over the copies.
        let [preset, outer, ..] = copies(&items)[..] else {
            panic!("two copies");
        };
        assert!(!is_of_the_filtered(preset));
        assert!(is_of_the_filtered(outer));
        assert_eq!(outer.transform, Affine::translate(30.0, 0.0));
        assert!(!offsets(&body_primitives(&items)).contains(&(30.0, 0.0)));
    }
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

/// How a copy of a 160 by 80 pt rectangle is scaled and skewed, about which point, and where PowerPoint
/// 16.114 drew the corners of its shadow, from the top left one clockwise, in points from the corner of the
/// rectangle (`testing/powerpoint-probes/effects-and-words` of the builder, `leaning-shadows`).
type Leaning = ((f64, f64), (f64, f64), &'static str, [(f64, f64); 4]);

const LEANING: [Leaning; 6] = [
    (
        (1.0, 0.5),
        (30.0, 0.0),
        "bl",
        [(-46.19, 40.0), (113.81, 40.0), (160.0, 80.0), (0.0, 80.0)],
    ),
    (
        (1.5, 0.5),
        (30.0, 0.0),
        "bl",
        [(-46.19, 40.0), (193.81, 40.0), (240.0, 80.0), (0.0, 80.0)],
    ),
    (
        (0.5, 1.0),
        (30.0, 0.0),
        "bl",
        [(-46.19, 0.0), (33.81, 0.0), (80.0, 80.0), (0.0, 80.0)],
    ),
    (
        (0.5, 1.5),
        (0.0, 10.0),
        "br",
        [(80.0, -68.21), (160.0, -40.0), (160.0, 80.0), (80.0, 51.79)],
    ),
    (
        (0.5, 1.5),
        (-20.0, 10.0),
        "br",
        [
            (109.12, -68.21),
            (189.12, -40.0),
            (160.0, 80.0),
            (80.0, 51.79),
        ],
    ),
    (
        (2.0, -0.3),
        (13.34, 0.0),
        "bl",
        [(-18.97, 104.0), (301.03, 104.0), (320.0, 80.0), (0.0, 80.0)],
    ),
];

/// The reflection PowerPoint 16.114 drew of the same rectangle (`leaning-reflections`), to the pixels of
/// 0.24 pt it holds it in.
const LEANING_OVER: Leaning = (
    (0.5, -0.5),
    (20.0, 10.0),
    "br",
    [(51.0, 91.6), (130.9, 119.9), (160.0, 80.0), (80.0, 51.9)],
);

/// Asserts that `copy`, drawn of the rectangle, has its corners at `theirs`, in points.
fn assert_corners(copy: &Group, theirs: [(f64, f64); 4], within: f64) {
    let px = 96.0 / 72.0;
    let of_the_shape = [(0.0, 0.0), (160.0, 0.0), (160.0, 80.0), (0.0, 80.0)];
    for ((x, y), their) in of_the_shape.into_iter().zip(theirs) {
        let at = copy.transform.apply(Point::new(x * px, y * px));
        assert!(
            (at.x / px - their.0).abs() < within && (at.y / px - their.1).abs() < within,
            "({x}, {y}) at ({}, {}), {their:?} in PowerPoint",
            at.x / px,
            at.y / px
        );
    }
}

/// Each axis takes its own factor and the other axis, unscaled, by the tangent of its skew, about the point
/// `@algn` names, in a shadow and in a reflection.
#[test]
fn a_scaled_and_skewed_copy_stands_where_powerpoint_draws_it() {
    let rectangle = frame(160.0 * 96.0 / 72.0, 80.0 * 96.0 / 72.0, 0.0);
    for (scale, skew, alignment, theirs) in LEANING {
        let stated = list(EffectList {
            outer_shadow: Some(OuterShadow {
                distance: 0.0,
                scale,
                skew,
                ..shadow(true, alignment)
            }),
            ..EffectList::default()
        });
        let (items, _) = drawn_on(&stated, &rectangle);
        assert_corners(copies(&items)[0], theirs, 0.01);
    }
    let (scale, skew, alignment, theirs) = LEANING_OVER;
    let EffectsSpec::List(mut stated) = reflection() else {
        panic!("a list");
    };
    if let Some(reflection) = &mut stated.reflection {
        reflection.scale = scale;
        reflection.skew = skew;
        alignment.clone_into(&mut reflection.alignment);
    }
    let (items, _) = drawn_on(&EffectsSpec::List(stated), &rectangle);
    assert_corners(copies(&items)[0], theirs, 0.3);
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
    // How far each copy of the preset is moved, bottom first, and how opaque it is.
    let cast = |number| {
        let (items, _) = drawn(&list(preset(number)));
        let laid = copies(&items).into_iter().map(|copy| {
            let color = floods(&cast_primitives(copy))[0];
            (copy.transform, color.alpha)
        });
        laid.collect::<Vec<_>>()
    };
    let moved = |by, alpha| (Affine::translate(by, 0.0), alpha);
    assert_eq!(cast(13), [moved(40.0, 0.6), moved(20.0, 1.0)]);
    assert_eq!(cast(17), [moved(-20.0, 0.6), moved(20.0, 1.0)]);
    assert_eq!(cast(1), [moved(20.0, 1.0)]);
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
fn a_gradient_fill_overlay_is_laid_over_the_box_and_blended_as_a_solid_one() {
    let gradient = gradient_of(&[(0.0, rgb("FF0000")), (1.0, rgb("FFFF00"))]);
    let (items, _) = drawn(&list(EffectList {
        fill_overlay: Some(FillOverlay {
            blend: Blend::Screen,
            fill: FillSpec::Gradient(gradient),
        }),
        ..EffectList::default()
    }));
    let prims = body_primitives(&items);
    assert!(prims.iter().any(|p| matches!(p, Primitive::Image { .. })));
    assert!(matches!(
        prims.last(),
        Some(Primitive::Blend {
            mode: BlendMode::Screen,
            ..
        })
    ));
}

/// The mode `over` is no blend mode of that name: a grey of a half laid whole over a fill leaves it,
/// so the rule reads both colours channel by channel and never lays one over the other.
#[test]
fn an_overlay_of_the_mode_over_is_mixed_channel_by_channel() {
    for (opacity, last) in [(1.0, CompositeOp::In), (0.5, LESS)] {
        let faint = |item| match item {
            Item::Path(mut path) => {
                if let Some(Fill {
                    paint: Paint::Solid(color),
                    ..
                }) = &mut path.fill
                {
                    color.alpha = opacity;
                }
                Item::Path(path)
            }
            other => other,
        };
        let spec = list(EffectList {
            fill_overlay: Some(FillOverlay {
                blend: Blend::Over,
                fill: FillSpec::Solid(rgb("808080")),
            }),
            ..EffectList::default()
        });
        let f = frame(300.0, 200.0, 0.0);
        let mut out = DisplayList::new(960.0, 540.0).expect("a list");
        let face = body().into_iter().map(faint).collect();
        let items = apply(
            &spec,
            face,
            Extent::from(&f),
            None,
            &mut out,
            &mut Notes::new(),
        )
        .expect("drawn");
        let prims = body_primitives(&items);
        assert!(!prims.iter().any(|p| matches!(p, Primitive::Blend { .. })));
        // An opaque face takes the mixed colour whole and its own edges afterwards.
        let Some(Primitive::Composite { op, .. }) = prims.last() else {
            panic!("{opacity}: {:?}", prims.last());
        };
        assert_eq!(*op, last, "{opacity}");
    }
}

/// The first input less the second.
const LESS: CompositeOp = CompositeOp::Arithmetic {
    k1: 0.0,
    k2: 1.0,
    k3: -1.0,
    k4: 0.0,
};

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
    reflected_as(&reflection(), extent)
}

fn reflected_as(stated: &EffectsSpec, extent: &Extent<'_>) -> (f64, f64, f64) {
    let mut list = DisplayList::new(960.0, 540.0).expect("a list");
    let items = apply(
        stated,
        body(),
        extent.clone(),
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

/// The outline `rect` with no line.
fn outline(rect: Rect) -> Outline {
    Outline {
        path: Path::rect(rect).expect("a rectangle"),
        outside: 0.0,
    }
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
        outlines: vec![outline(Rect::new(0.0, 0.0, 300.0, 120.0))],
        ..Extent::from(&frame)
    };
    assert_near(reflected(&upper), (240.0, 120.0, 240.0));
    let worded = Extent {
        words: Some(Rect::new(-20.0, -16.0, 340.0, 80.0)),
        ..Extent::from(&frame)
    };
    assert_near(reflected(&worded), (400.0, 200.0, 416.0));
}

/// PowerPoint 16.114 on a box from 150 to 210 pt reflected 80 pt away, each way the copy goes
/// (`testing/powerpoint-probes/reflections`, `reflections-away`): the fade begins half the distance
/// before the copy, and past the far end of one that is not turned over. Words reaching further
/// down than that line begin it at their own foot (`reflections` slides 7 and 9).
#[test]
fn a_distant_reflection_fades_from_the_line_it_is_turned_over_about() {
    let frame = frame(200.0, 60.0, 0.0);
    let laid = |direction: f64, scale: f64, words: Option<Rect>| {
        let EffectsSpec::List(mut effects) = reflection() else {
            panic!("a list");
        };
        let stated = effects.reflection.as_mut().expect("a reflection");
        (stated.distance, stated.direction) = (80.0, direction);
        stated.scale.1 = scale;
        let extent = Extent {
            words,
            ..Extent::from(&frame)
        };
        reflected_as(&EffectsSpec::List(effects), &extent)
    };
    let away = |direction, scale| laid(direction, scale, None);
    assert_near(away(90.0, -1.0), (200.0, 100.0, 200.0));
    assert_near(away(0.0, -1.0), (120.0, 20.0, 120.0));
    assert_near(away(270.0, -1.0), (40.0, -60.0, 40.0));
    assert_near(away(90.0, -0.5), (170.0, 120.0, 170.0));
    assert_near(away(90.0, 1.0), (80.0, 80.0, 180.0));
    let worded = |foot: f64| laid(90.0, -1.0, Some(Rect::new(0.0, 0.0, 200.0, foot)));
    assert_near(worded(90.0), (200.0, 100.0, 200.0));
    assert_near(worded(130.0), (200.0, 70.0, 200.0));
}

/// A line centred on an outline reaches half its width past it, one inside it not at all.
#[test]
fn the_box_of_an_element_counts_its_line() {
    let frame = frame(300.0, 200.0, 0.0);
    let geometry = Geometry::of(None);
    let extent = Extent::of(&frame, Some(&geometry), 12.0).expect("a box");
    assert_eq!(
        extent.outline(Affine::IDENTITY),
        Rect::new(-12.0, -12.0, 324.0, 224.0)
    );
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

/// A level line has a box of no height, and its glow is drawn round it.
#[test]
fn the_filter_of_a_thin_element_reaches_as_far_as_it_draws() {
    let level = frame(300.0, 0.0, 0.0);
    let geometry = Geometry::of(None);
    let extent = Extent::of(&level, Some(&geometry), 2.0).expect("a box");
    let line = Path::rect(Rect::new(0.0, 0.0, 300.0, 0.0)).expect("a line");
    let body = vec![Item::Path(PathItem::filled(
        line,
        Fill {
            paint: Paint::Solid(rgb("4472C4")),
            rule: FillRule::NonZero,
        },
    ))];
    let glow = list(EffectList {
        glow: Some((10.0, rgb("00FF00"))),
        ..EffectList::default()
    });
    let mut out = DisplayList::new(960.0, 540.0).expect("a list");
    let items = apply(&glow, body, extent, None, &mut out, &mut Notes::new()).expect("drawn");
    let [Item::Group(group), Item::Path(_)] = items.as_slice() else {
        panic!("the line over its glow");
    };
    let region = group.filter.as_ref().expect("a filter").region();
    // The line's 2 px and the glow's reach.
    assert!(
        (region.height - 2.0 * (2.0 + 4.73 + 4.98)).abs() < 0.01,
        "{region:?}"
    );
}

/// A soft edge is cut from the element's silhouette: its alpha as it is where it is opaque, and
/// divided by its opacity where it is painted half transparent, so that the middle keeps its own
/// opacity and an edge between two pixels its place.
#[test]
fn a_soft_edge_is_cut_from_the_silhouette_whatever_the_opacity() {
    let soft = list(EffectList {
        soft_edge: Some(10.0),
        ..EffectList::default()
    });
    for spec in [soft, dag(true, vec![DagEffect::SoftEdge(10.0)])] {
        for (alpha, slope) in [(1.0, None), (0.5, Some(2.0))] {
            let mut body = body();
            let Some(Item::Path(face)) = body.first_mut() else {
                panic!("a face");
            };
            let color = ResolvedColor::new(Rgb::new(0, 0, 0), alpha);
            face.fill.as_mut().expect("a fill").paint = Paint::Solid(color);
            let frame = frame(300.0, 200.0, 0.0);
            let mut out = DisplayList::new(960.0, 540.0).expect("a list");
            let items = apply(&spec, body, &frame, None, &mut out, &mut Notes::new());
            let items = items.expect("drawn");
            let prims = body_primitives(&items);
            let eroded = prims.iter().find_map(|p| match p {
                Primitive::Morphology { input, .. } => Some(*input),
                _ => None,
            });
            let cut = match eroded.expect("an erosion") {
                Input::Result(at) => match &prims[at] {
                    Primitive::ComponentTransfer {
                        a: Transfer::Linear { slope, .. },
                        ..
                    } => Some(*slope),
                    other => panic!("a silhouette, got {other:?}"),
                },
                _ => None,
            };
            assert_eq!(cut, slope, "{spec:?} at {alpha}");
        }
    }
}
