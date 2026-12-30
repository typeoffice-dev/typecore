//! SlideGlance 1's blip effect tests, asserting primitives where it
//! asserted filter markup.

use typecore_color::Rgb;
use typecore_draw::{BlendMode, DisplayList};
use typecore_model::resolve::SchemaColor;
use typecore_model::schema::a;

use super::*;
use crate::effects::spec::{Blend, FillOverlay};
use crate::spec::FillSpec;
use crate::test_support::{with_paints, xml};

fn rgb(hex: &str) -> ResolvedColor {
    ResolvedColor::new(Rgb::from_hex(hex).expect("a colour"), 1.0)
}

fn blip(f: impl FnOnce(&mut BlipEffects)) -> BlipEffects {
    let mut eff = BlipEffects::default();
    f(&mut eff);
    eff
}

fn sampled(eff: &BlipEffects, source_pixel: Option<(f64, f64)>) -> (Vec<Primitive>, Notes) {
    let mut list = DisplayList::new(200.0, 200.0).expect("a list");
    let mut notes = Notes::new();
    let mut cx = BlipCx {
        chain: ChainCx {
            size: (200.0, 200.0),
            outline: None,
            to_page: None,
            under: false,
            opacity: 1.0,
            list: &mut list,
            notes: &mut notes,
        },
        source_pixel,
    };
    let primitives = blip_primitives(eff, &mut cx).expect("primitives");
    (primitives, notes)
}

fn prims(eff: &BlipEffects) -> Vec<Primitive> {
    sampled(eff, None).0
}

fn transfer(p: &Primitive) -> Option<(&Transfer, &Transfer, &Transfer, &Transfer)> {
    match p {
        Primitive::ComponentTransfer { r, g, b, a, .. } => Some((r, g, b, a)),
        _ => None,
    }
}

fn matrix(p: &Primitive) -> Option<&ColorMatrix> {
    match p {
        Primitive::ColorMatrix { matrix, .. } => Some(matrix),
        _ => None,
    }
}

/// The effects of a theme format's picture name the colour of the reference that takes the format.
#[test]
fn the_effects_of_a_formats_picture_take_the_colour_of_the_reference() {
    let placeholder = r#"<a:schemeClr val="phClr"/>"#;
    let overlay = format!("<a:solidFill>{placeholder}</a:solidFill>");
    let blip: a::Blip = xml(&format!(
        r#"<a:blip><a:clrRepl>{placeholder}</a:clrRepl><a:duotone><a:prstClr val="black"/>{placeholder}</a:duotone><a:fillOverlay blend="mult">{overlay}</a:fillOverlay></a:blip>"#
    ));
    let reference: a::SRgbColor = xml(r#"<a:srgbClr val="4472C4"/>"#);
    let accent = rgb("4472C4");
    with_paints(|paints| {
        let (effects, _) = paints
            .blip_effects(&blip, Some(SchemaColor::Srgb(&reference)))
            .expect("effects");
        assert_eq!(effects.clr_replace, Some(accent));
        assert_eq!(effects.duotone, Some((rgb("000000"), accent)));
        let overlay = effects.fill_overlay.expect("an overlay");
        assert_eq!(overlay.fill, FillSpec::Solid(accent));
        // A picture no reference takes has no such colour.
        assert!(paints.blip_effects(&blip, None).is_err());
    });
}

/// A full tint towards red maps every pixel to its luminance in red: the
/// red row is the luma weights, the green and blue rows are zero, alpha
/// passes through.
#[test]
fn a_full_tint_towards_red_is_the_luma_row_in_red() {
    let p = prims(&blip(|e| e.tint = Some((0.0, 1.0))));
    let expected = [
        0.213, 0.715, 0.072, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0,
    ];
    assert_eq!(
        p,
        vec![Primitive::ColorMatrix {
            input: Input::SourceGraphic,
            matrix: ColorMatrix::Matrix(Box::new(expected)),
        }]
    );
}

/// Half way towards green mixes the identity and the luma rows, and no
/// amount draws nothing.
#[test]
fn a_partial_tint_mixes_the_identity_in_and_no_amount_draws_nothing() {
    let p = prims(&blip(|e| e.tint = Some((120.0, 0.5))));
    let expected = [
        0.5, 0.0, 0.0, 0.0, 0.0, 0.106, 0.858, 0.036, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0,
    ];
    assert_eq!(
        matrix(&p[0]),
        Some(&ColorMatrix::Matrix(Box::new(expected)))
    );
    assert!(prims(&blip(|e| e.tint = Some((120.0, 0.0)))).is_empty());
}

#[test]
fn the_hue_colour_walks_the_six_sectors() {
    assert_eq!(hue_color(0.0), [1.0, 0.0, 0.0]);
    assert_eq!(hue_color(120.0), [0.0, 1.0, 0.0]);
    assert_eq!(hue_color(240.0), [0.0, 0.0, 1.0]);
    assert_eq!(hue_color(60.0), [1.0, 1.0, 0.0]);
    assert_eq!(hue_color(300.0), [1.0, 0.0, 1.0]);
    assert_eq!(hue_color(360.0), [1.0, 0.0, 0.0]);
}

fn alpha_of(eff: &BlipEffects) -> Transfer {
    let p = prims(eff);
    let (r, _, _, a) = transfer(&p[0]).expect("a transfer");
    assert_eq!(*r, Transfer::Identity);
    a.clone()
}

#[test]
fn alpha_bi_level_steps_at_its_threshold() {
    // ECMA-376: every alpha below the threshold goes to zero and every alpha
    // at or above it to full. A linear transfer whose slope saturates within
    // one 8-bit step of the threshold is that step: -255 x 0.4 = -102.
    assert_eq!(
        alpha_of(&blip(|e| e.alpha_bi_level = Some(0.4))),
        Transfer::Linear {
            slope: 255.0,
            intercept: -102.0
        }
    );
}

#[test]
fn alpha_ceiling_and_floor_are_opposite_steps() {
    assert_eq!(
        alpha_of(&blip(|e| e.alpha_ceiling = true)),
        Transfer::Linear {
            slope: 255.0,
            intercept: 0.0
        }
    );
    assert_eq!(
        alpha_of(&blip(|e| e.alpha_floor = true)),
        Transfer::Linear {
            slope: 255.0,
            intercept: -254.0
        }
    );
}

#[test]
fn alpha_inv_subtracts_the_alpha_from_full() {
    assert_eq!(
        alpha_of(&blip(|e| e.alpha_inverse = true)),
        Transfer::Linear {
            slope: -1.0,
            intercept: 1.0
        }
    );
}

#[test]
fn alpha_repl_replaces_the_alpha_outright() {
    assert_eq!(
        alpha_of(&blip(|e| e.alpha_replace = Some(0.25))),
        Transfer::Linear {
            slope: 0.0,
            intercept: 0.25
        }
    );
}

#[test]
fn clr_repl_floods_the_colour_through_the_pictures_own_alpha() {
    let p = prims(&blip(|e| e.clr_replace = Some(rgb("FF8800"))));
    assert_eq!(
        p,
        vec![
            Primitive::Flood {
                color: rgb("FF8800")
            },
            Primitive::Composite {
                input: Input::Result(0),
                input2: Input::SourceGraphic,
                op: CompositeOp::In
            }
        ]
    );
}

#[test]
fn hsl_rotates_the_hue_and_offsets_saturation_and_luminance() {
    let p = prims(&blip(|e| e.hsl = Some((90.0, 0.5, 0.2))));
    assert_eq!(matrix(&p[0]), Some(&ColorMatrix::HueRotate(90.0)));
    // `@sat` is an offset, so 50 % more saturation is a saturate of 1.5.
    assert_eq!(matrix(&p[1]), Some(&ColorMatrix::Saturate(1.5)));
    let (r, _, _, a) = transfer(&p[2]).expect("a transfer");
    assert_eq!(
        *r,
        Transfer::Linear {
            slope: 1.0,
            intercept: 0.2
        }
    );
    assert_eq!(*a, Transfer::Identity);
}

#[test]
fn hsl_leaves_out_the_stages_its_attributes_do_not_ask_for() {
    let p = prims(&blip(|e| e.hsl = Some((45.0, 0.0, 0.0))));
    assert_eq!(p.len(), 1);
    assert_eq!(matrix(&p[0]), Some(&ColorMatrix::HueRotate(45.0)));
}

#[test]
fn a_solid_fill_overlay_floods_and_blends() {
    let p = prims(&blip(|e| {
        e.fill_overlay = Some(FillOverlay {
            blend: Blend::Multiply,
            fill: FillSpec::Solid(rgb("112233")),
        });
    }));
    assert!(p.contains(&Primitive::Flood {
        color: rgb("112233")
    }));
    assert!(p.iter().any(|p| matches!(
        p,
        Primitive::Blend {
            mode: BlendMode::Multiply,
            ..
        }
    )));
}

#[test]
fn an_overlay_that_paints_nothing_draws_nothing_and_reports_nothing() {
    let (p, notes) = sampled(
        &blip(|e| {
            e.fill_overlay = Some(FillOverlay {
                blend: Blend::Over,
                fill: FillSpec::None,
            });
        }),
        None,
    );
    assert!(p.is_empty(), "{p:?}");
    assert!(notes.is_empty(), "{notes:?}");
}

mod chain;
