//! The alpha modulation, the colour change, the step table and the group
//! a filter rides.

use slideglance_color::Rgb;
use slideglance_draw::{DisplayList, Fill, FillRule, Paint, Path, PathItem};

use super::*;
use crate::pixels::ColourChange;

fn quarter_mod(tx: f64, ty: f64) -> BlipEffects {
    blip(|e| {
        e.alpha_modulate = Some(Container {
            tree: true,
            name: None,
            effects: vec![DagEffect::RelativeOffset(tx, ty)],
        });
    })
}

#[test]
fn an_alpha_mod_keeps_the_picture_where_its_container_draws() {
    // Slide 37 of the effects probe: the picture kept only where it
    // overlapped a copy moved a quarter of its size.
    let (p, notes) = sampled(&quarter_mod(0.25, 0.25), None);
    assert!(notes.is_empty());
    assert_eq!(
        p,
        vec![
            Primitive::Offset {
                input: Input::SourceGraphic,
                dx: 50.0,
                dy: 50.0
            },
            Primitive::Composite {
                input: Input::SourceGraphic,
                input2: Input::Result(0),
                op: CompositeOp::In
            }
        ]
    );
}

/// effects.pptx slides 37, 56 and 57: an offset copy's alpha edge is one
/// source pixel wide, so its deviation follows the pixel's drawn size and a
/// picture whose source size is unknown keeps a step.
#[test]
fn an_alpha_mod_edge_is_as_soft_as_the_sources_pixels_are_large() {
    let eff = quarter_mod(0.25, 0.25);
    let blur = |p: &[Primitive]| {
        p.iter().find_map(|p| match p {
            Primitive::GaussianBlur {
                input,
                std_dev_x,
                std_dev_y,
            } => Some((*input, *std_dev_x, *std_dev_y)),
            _ => None,
        })
    };
    // A 64 px source drawn at 200 px: one source pixel is 3.125 px and the
    // deviation 0.31 of it.
    let coarse = sampled(&eff, Some((3.125, 3.125))).0;
    assert_eq!(blur(&coarse), Some((Input::Result(0), 0.969, 0.969)));
    assert_eq!(
        coarse.last(),
        Some(&Primitive::Composite {
            input: Input::SourceGraphic,
            input2: Input::Result(1),
            op: CompositeOp::In
        })
    );
    // A 16 px source is four times as coarse.
    let coarser = sampled(&eff, Some((12.5, 12.5))).0;
    assert_eq!(blur(&coarser), Some((Input::Result(0), 3.875, 3.875)));
    assert_eq!(blur(&sampled(&eff, None).0), None);
}

/// effects.pptx slides 59 and 64 to 70: whatever relative offsets the
/// container states, the copy is the picture moved a quarter down and
/// across.
#[test]
fn an_alpha_mod_of_offsets_is_the_same_quarter_copy_whatever_they_state() {
    let drawn = |tx, ty| sampled(&quarter_mod(tx, ty), Some((10.0, 10.0))).0;
    let quarter = drawn(0.25, 0.25);
    for (tx, ty) in [
        (0.25, 0.0),
        (0.0, 0.25),
        (0.25, -0.25),
        (-0.25, 0.0),
        (0.5, 0.5),
        (0.0, 0.0),
    ] {
        assert_eq!(drawn(tx, ty), quarter, "{tx} {ty}");
    }
}

#[test]
fn a_blip_without_an_alpha_mod_names_nothing() {
    let (p, notes) = sampled(&blip(|e| e.grayscale = true), None);
    assert!(notes.is_empty());
    assert!(!p.is_empty(), "the grayscale still draws");
}

#[test]
fn no_effects_draw_no_filter() {
    assert!(prims(&BlipEffects::default()).is_empty());
    let mut list = DisplayList::new(10.0, 10.0).expect("a list");
    let mut notes = Notes::new();
    let items = vec![Item::Path(PathItem::filled(
        Path::rect(Rect::new(0.0, 0.0, 4.0, 4.0)).expect("a rect"),
        Fill {
            paint: Paint::Solid(rgb("000000")),
            rule: FillRule::NonZero,
        },
    ))];
    let out = filtered(
        items.clone(),
        Some(&BlipEffects::default()),
        1.0,
        (4.0, 4.0),
        None,
        &mut list,
        &mut notes,
    )
    .expect("items");
    assert_eq!(out, items);
}

#[test]
fn grayscale_is_a_saturate_of_zero() {
    let p = prims(&blip(|e| e.grayscale = true));
    assert_eq!(
        p,
        vec![Primitive::ColorMatrix {
            input: Input::SourceGraphic,
            matrix: ColorMatrix::Saturate(0.0)
        }]
    );
}

#[test]
fn bi_level_inserts_a_grey_step_when_grayscale_is_off() {
    // biLevel expects a luminance-only input.
    let p = prims(&blip(|e| e.bi_level = Some(0.5)));
    assert_eq!(matrix(&p[0]), Some(&ColorMatrix::Saturate(0.0)));
    let (r, ..) = transfer(&p[1]).expect("a transfer");
    assert!(matches!(r, Transfer::Discrete(_)));
    let after_grey = prims(&blip(|e| {
        e.grayscale = true;
        e.bi_level = Some(0.5);
    }));
    assert_eq!(after_grey.len(), 2, "one grey step: {after_grey:?}");
}

#[test]
fn blur_uses_half_its_radius_as_its_deviation() {
    // 96 px of radius: a deviation of 48.
    let p = prims(&blip(|e| e.blur = Some(96.0)));
    assert_eq!(
        p,
        vec![Primitive::GaussianBlur {
            input: Input::SourceGraphic,
            std_dev_x: 48.0,
            std_dev_y: 48.0
        }]
    );
}

#[test]
fn lum_is_a_linear_transfer_of_its_contrast_and_brightness() {
    // slope = 1 + contrast; intercept = brightness - contrast / 2.
    let p = prims(&blip(|e| e.lum = Some((0.2, 0.4))));
    let (r, g, b, a) = transfer(&p[0]).expect("a transfer");
    let expected = Transfer::Linear {
        slope: 1.4,
        intercept: 0.0,
    };
    assert_eq!(
        (r, g, b, a),
        (&expected, &expected, &expected, &Transfer::Identity)
    );
}

#[test]
fn duotone_inserts_a_grey_step_when_off_and_maps_the_two_colours() {
    let eff = |grayscale| {
        blip(|e| {
            e.grayscale = grayscale;
            e.duotone = Some((rgb("000000"), rgb("FFFFFF")));
        })
    };
    let p = prims(&eff(false));
    assert_eq!(matrix(&p[0]), Some(&ColorMatrix::Saturate(0.0)));
    let (r, ..) = transfer(&p[1]).expect("a transfer");
    assert_eq!(*r, Transfer::Table(vec![0.0, 1.0]));
    assert_eq!(prims(&eff(true)).len(), 2);
}

fn change(to: ResolvedColor) -> BlipEffects {
    blip(|e| {
        e.clr_change = Some(ColourChange {
            from: rgb("FFFFFF"),
            to,
            use_alpha: true,
        });
    })
}

#[test]
fn a_clear_colour_change_keeps_what_differs_and_paints_nothing() {
    let p = prims(&change(ResolvedColor::new(Rgb::new(0, 0, 0), 0.0)));
    // The distance from white each way, steepened into the mask's alpha: a
    // dark pixel is far from white and keeps.
    let over = [
        1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0,
        0.0, 0.0, 1.0,
    ];
    assert_eq!(matrix(&p[0]), Some(&ColorMatrix::Matrix(Box::new(over))));
    let mut mask = [0.0; 20];
    mask[15] = 20.0;
    mask[16] = 20.0;
    mask[17] = 20.0;
    assert_eq!(matrix(&p[1]), Some(&ColorMatrix::Matrix(Box::new(mask))));
    assert!(!p.iter().any(|p| matches!(p, Primitive::Flood { .. })));
    assert_eq!(
        p.last(),
        Some(&Primitive::Composite {
            input: Input::SourceGraphic,
            input2: Input::Result(4),
            op: CompositeOp::In
        })
    );
}

#[test]
fn a_colour_change_paints_a_visible_target_where_the_source_colour_was() {
    // Slides 38 and 39: cyan at 100 % and 50 % in place of red.
    let half_cyan = ResolvedColor::new(Rgb::new(0, 255, 255), 0.5);
    let p = prims(&change(half_cyan));
    assert!(p.contains(&Primitive::Flood { color: half_cyan }));
    let n = p.len();
    assert_eq!(
        p.last(),
        Some(&Primitive::Merge {
            inputs: vec![Input::Result(5), Input::Result(n - 2)]
        })
    );
}

#[test]
fn a_colour_change_is_keyed_on_the_source_only_as_the_first_colour_stage() {
    let keyed = change(rgb("00FFFF"));
    assert!(keyed.source_keyed_change().is_some());
    let after_grey = BlipEffects {
        grayscale: true,
        ..keyed.clone()
    };
    assert!(after_grey.source_keyed_change().is_none());
    let after_hsl = BlipEffects {
        hsl: Some((10.0, 0.0, 0.0)),
        ..keyed
    };
    assert!(after_hsl.source_keyed_change().is_some());
}

// Threshold table: the step where i / 16 first reaches the threshold is the
// 0 to 1 boundary.
#[test]
fn threshold_table_quantises_at_threshold() {
    let t = threshold_table(0.5);
    assert_eq!(&t[..8], &[0.0; 8]);
    assert_eq!(&t[8..], &[1.0; 8]);
    assert!(threshold_table(0.0).iter().all(|v| *v == 1.0));
    assert!(threshold_table(1.0).iter().all(|v| *v == 0.0));
}

#[test]
fn the_filter_and_the_alpha_ride_one_group_round_the_picture() {
    let mut list = DisplayList::new(10.0, 10.0).expect("a list");
    let mut notes = Notes::new();
    let items = vec![Item::Path(PathItem::filled(
        Path::rect(Rect::new(0.0, 0.0, 10.0, 10.0)).expect("a rect"),
        Fill {
            paint: Paint::Solid(rgb("FF0000")),
            rule: FillRule::NonZero,
        },
    ))];
    let eff = blip(|e| e.grayscale = true);
    let out = filtered(
        items,
        Some(&eff),
        0.5,
        (10.0, 10.0),
        None,
        &mut list,
        &mut notes,
    )
    .expect("items");
    let [Item::Group(g)] = out.as_slice() else {
        panic!("one group: {out:?}");
    };
    assert_eq!(g.opacity.get(), 0.5);
    let filter = g.filter.as_ref().expect("a filter");
    assert_eq!(filter.space(), FilterSpace::Srgb);
    assert_eq!(filter.region(), Rect::new(-1.0, -1.0, 12.0, 12.0));
}
