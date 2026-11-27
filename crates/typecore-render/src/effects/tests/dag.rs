//! Effect graphs (`a:effectDag`).

use super::*;

#[test]
fn a_relative_offset_moves_the_element_by_a_share_of_its_box() {
    // Slide 33: 20 % and 10 % of a 300 by 200 px box.
    let (items, _) = drawn(&dag(true, vec![DagEffect::RelativeOffset(0.2, 0.1)]));
    let prims = body_primitives(&items);
    assert_eq!(
        prims.first(),
        Some(&Primitive::Offset {
            input: Input::SourceGraphic,
            dx: 60.0,
            dy: 20.0
        })
    );
}

#[test]
fn sibling_effects_yield_themselves_without_the_source() {
    // Slide 35: a glow and a shadow as siblings draw no shape.
    let (items, _) = drawn(&dag(
        false,
        vec![
            DagEffect::Glow(13.333, rgb("00B050")),
            DagEffect::OuterShadow(shadow(true, "b")),
        ],
    ));
    let prims = body_primitives(&items);
    let merges: Vec<&Vec<Input>> = prims
        .iter()
        .filter_map(|p| match p {
            Primitive::Merge { inputs } => Some(inputs),
            _ => None,
        })
        .collect();
    // The last merge lays the two results over each other, and no merge of
    // the two names the source.
    let siblings = merges[merges.len() - 2];
    assert!(!siblings.contains(&Input::SourceGraphic), "{siblings:?}");
    assert!(floods(&prims).contains(&rgb("00B050")));
}

#[test]
fn a_blend_lays_its_container_over_the_input() {
    let (items, _) = drawn(&dag(
        true,
        vec![DagEffect::Blend(
            Blend::Over,
            Container {
                tree: true,
                name: None,
                effects: vec![DagEffect::RelativeOffset(0.3, 0.3)],
            },
        )],
    ));
    let prims = body_primitives(&items);
    assert_eq!(offsets(&prims), [(90.0, 60.0)]);
    assert!(prims.contains(&Primitive::Blend {
        input: Input::Result(0),
        input2: Input::SourceGraphic,
        mode: BlendMode::Normal
    }));
}

/// The growth is black, the element over it: PowerPoint 16.114 for Mac shows a blue
/// rectangle and a red to green gradient grown in black on screen
/// (`testing/powerpoint-probes/alpha-outset`).
#[test]
fn an_alpha_outset_grows_the_element_in_black() {
    let (items, _) = drawn(&dag(true, vec![DagEffect::AlphaOutset(13.333)]));
    let prims = body_primitives(&items);
    assert!(
        offsets(&prims).contains(&(12.13, 0.0)),
        "{:?}",
        offsets(&prims)
    );
    let grown = prims
        .iter()
        .position(|p| matches!(p, Primitive::Merge { .. }))
        .expect("the grown copies");
    let index = Input::Result;
    assert!(
        !prims
            .iter()
            .any(|p| matches!(p, Primitive::Composite { input, .. } if *input == index(grown))),
        "the grown colours are not drawn"
    );
    let under = prims
        .iter()
        .position(|p| {
            matches!(
                p,
                Primitive::Composite {
                    input: Input::SourceGraphic,
                    op: CompositeOp::Over,
                    ..
                }
            )
        })
        .expect("the element over the black silhouette");
    let Primitive::Composite { input2, .. } = &prims[under] else {
        unreachable!()
    };
    assert_ne!(*input2, index(grown));
}

/// effects.pptx slide 63: a negative outset leaves the element cut in by 0.91
/// of the radius in its own colour, with no black under it.
#[test]
fn a_negative_alpha_outset_erodes_the_element_and_draws_nothing_under_it() {
    let (items, _) = drawn(&dag(true, vec![DagEffect::AlphaOutset(-13.333)]));
    let prims = body_primitives(&items);
    assert!(prims.contains(&Primitive::Morphology {
        input: Input::SourceGraphic,
        op: MorphologyOp::Erode,
        radius_x: 12.13,
        radius_y: 12.13
    }));
    assert!(
        !prims
            .iter()
            .any(|p| matches!(p, Primitive::ColorMatrix { .. }))
    );
}

/// Each axis is scaled by its own factor and takes the other axis, unscaled, by
/// the tangent of its skew: the corners PowerPoint 16.113.4 for Mac drew for a
/// 200 by 100 px box (the feature document's `effects/transform`).
#[test]
fn a_transform_effect_skews_by_the_unscaled_other_axis() {
    let spec = dag(
        true,
        vec![DagEffect::Transform(TransformEffect {
            scale: (0.8, 0.6),
            skew: (20.0, -10.0),
            translate: (30.0, 20.0),
        })],
    );
    let at = transform_of(Some(&spec));
    for (from, drawn) in [
        ((0.0, 0.0), (30.0, 20.0)),
        ((200.0, 0.0), (190.0, -15.3)),
        ((0.0, 100.0), (66.4, 80.0)),
        ((200.0, 100.0), (226.4, 44.7)),
    ] {
        let p = at.apply(Point::new(from.0, from.1));
        assert!(
            (p.x - drawn.0).abs() < 0.05 && (p.y - drawn.1).abs() < 0.05,
            "{from:?}: {p:?}, PowerPoint {drawn:?}"
        );
    }
}

/// The identity and an absent graph move nothing, and a transform nested in
/// a container is found.
#[test]
fn an_identity_transform_and_no_graph_add_nothing() {
    let identity = dag(
        true,
        vec![DagEffect::Transform(TransformEffect {
            scale: (1.0, 1.0),
            skew: (0.0, 0.0),
            translate: (0.0, 0.0),
        })],
    );
    assert_eq!(transform_of(Some(&identity)), Affine::IDENTITY);
    assert_eq!(transform_of(None), Affine::IDENTITY);
    // A graph of transforms alone draws the body unfiltered.
    let (items, _) = drawn(&identity);
    assert!(matches!(items.as_slice(), [Item::Path(_)]));
    let nested = dag(
        true,
        vec![DagEffect::Container(Container {
            tree: false,
            name: Some("inner".to_owned()),
            effects: vec![DagEffect::Transform(TransformEffect {
                scale: (2.0, 1.0),
                skew: (0.0, 0.0),
                translate: (0.0, 0.0),
            })],
        })],
    );
    assert_eq!(transform_of(Some(&nested)), Affine::scale(2.0, 1.0));
}

/// PowerPoint 16.114 for Mac drew a blue rectangle whose graph is a fill red as a red
/// rectangle, the same after an outer shadow in a `tree`, and one whose fill paints nothing
/// as nothing (`testing/powerpoint-probes/unprobed-rows`, `effects` slides 7, 8 and 10).
#[test]
fn a_fill_effect_paints_the_elements_own_shape_whatever_it_is_handed() {
    // Green, apart from the test shadow's red.
    let green = rgb("00FF00");
    for tree in [
        vec![DagEffect::Fill(Some(FillSpec::Solid(green)))],
        vec![
            DagEffect::OuterShadow(shadow(true, "br")),
            DagEffect::Fill(Some(FillSpec::Solid(green))),
        ],
    ] {
        let (items, _) = drawn(&dag(true, tree));
        let prims = body_primitives(&items);
        let flood = prims
            .iter()
            .position(|p| *p == Primitive::Flood { color: green })
            .expect("a green flood");
        // The flood is cut by the element's own alpha, and that is what the graph ends on.
        let cut = Primitive::Composite {
            input: Input::Result(flood),
            input2: Input::SourceAlpha,
            op: CompositeOp::In,
        };
        let at = prims
            .iter()
            .position(|p| *p == cut)
            .expect("the flood cut to the element");
        assert_eq!(
            prims.last(),
            Some(&Primitive::Merge {
                inputs: vec![Input::Result(at)]
            })
        );
    }
    let (items, _) = drawn(&dag(true, vec![DagEffect::Fill(None)]));
    let prims = body_primitives(&items);
    assert!(floods(&prims).iter().all(|c| c.alpha == 0.0), "{prims:?}");
    assert!(!prims.iter().any(|p| matches!(
        p,
        Primitive::Composite {
            input2: Input::SourceAlpha,
            ..
        }
    )));
}
