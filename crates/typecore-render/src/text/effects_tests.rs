//! Glows and shadows of runs as filtered layers (SlideGlance 1's
//! `text/glow.rs` and `text/shadow.rs` tests).

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    CompositeOp, DrawError, FilterSpace, Group, Input, Item, MorphologyOp, Path, PathItem,
    Primitive, Rect, Transfer,
};
use typecore_model::schema::a;
use typecore_text::applied::{Glow, InnerShadow, OuterShadow, RunEffects};

use super::effects::{around, text_shadow_scale};
use super::paint::solid;
use crate::test_support::xml;

fn red(alpha: f64) -> ResolvedColor {
    ResolvedColor::new(Rgb::new(0xFF, 0, 0), alpha)
}

fn drawing() -> Result<Vec<Item>, DrawError> {
    Ok(vec![Item::Path(PathItem::filled(
        Path::rect(Rect::new(10.0, -20.0, 5.0, 30.0))?,
        solid(red(1.0)),
    ))])
}

fn layer(item: &Item) -> &Group {
    match item {
        Item::Group(g) if g.filter.is_some() => g,
        other => panic!("a filtered layer, got {other:?}"),
    }
}

/// A 10 pt glow on 96 pt glyphs is dilated by 0.64 of 13.333 px and blurred
/// by 0.21 of it, PowerPoint's glow round a glyph, in sRGB, its colour's
/// alpha kept; its region is the cell grown by the dilation and three
/// deviations, so a glow round a thin stem is never cut to the ink.
#[test]
fn a_ten_point_glow_reaches_as_far_as_powerpoints() -> Result<(), DrawError> {
    let effect: a::GlowEffect = xml(r#"<a:glow rad="127000"><a:srgbClr val="FF0000"/></a:glow>"#);
    let effects = RunEffects {
        glow: Some(Glow {
            effect: &effect,
            color: red(0.6),
        }),
        ..RunEffects::default()
    };
    let cell = Rect::new(10.0, -20.0, 5.0, 30.0);
    let out = around(drawing()?, &effects, 96.0, cell)?;
    assert_eq!(out.len(), 2, "the glow under the run");
    let filter = layer(&out[0]).filter.as_deref().expect("a filter");
    assert_eq!(filter.space(), FilterSpace::Srgb);
    let p = filter.primitives();
    assert_eq!(
        p[0],
        Primitive::Morphology {
            input: Input::SourceAlpha,
            op: MorphologyOp::Dilate,
            radius_x: 8.533,
            radius_y: 8.533,
        }
    );
    assert!(matches!(p[1], Primitive::GaussianBlur { std_dev_x, .. } if std_dev_x == 2.8));
    assert_eq!(p[2], Primitive::Flood { color: red(0.6) });
    let reach = 8.533 + 3.0 * 2.8;
    let region = filter.region();
    assert!(
        (region.x - (10.0 - reach)).abs() < 1e-9
            && (region.height - (30.0 + 2.0 * reach)).abs() < 1e-9
    );
    assert!(matches!(out[1], Item::Path(_)));
    Ok(())
}

/// PowerPoint's 10 pt glow reached 6 px beyond a 24 pt stem and 18 px beyond
/// a 160 pt one: the glow grows with the glyphs.
#[test]
fn a_glow_grows_with_the_glyphs_it_surrounds() -> Result<(), DrawError> {
    let effect: a::GlowEffect = xml(r#"<a:glow rad="127000"><a:srgbClr val="FF0000"/></a:glow>"#);
    let dilation = |size: f64| -> Result<f64, DrawError> {
        let effects = RunEffects {
            glow: Some(Glow {
                effect: &effect,
                color: red(1.0),
            }),
            ..RunEffects::default()
        };
        let out = around(drawing()?, &effects, size, Rect::new(0.0, 0.0, 1.0, 1.0))?;
        match layer(&out[0])
            .filter
            .as_deref()
            .expect("a filter")
            .primitives()[0]
        {
            Primitive::Morphology { radius_x, .. } => Ok(radius_x),
            _ => panic!("a dilation"),
        }
    };
    assert_eq!(dilation(24.0)?, 3.466);
    assert_eq!(dilation(160.0)?, 11.894);
    Ok(())
}

/// The shadow of small letters lies nearer to them than that of large ones.
#[test]
fn a_shadow_grows_with_the_root_of_the_size() {
    for (size, share) in [(12.0, 0.365), (14.0, 0.394), (40.0, 0.667), (48.0, 0.730)] {
        assert!((text_shadow_scale(size) - share).abs() < 1e-3, "{size}");
    }
}

/// An outer shadow blurs by a third of its radius and falls along its
/// direction, under the run, both by the share the size of the letters leaves
/// them; an inner shadow moves the outside of the glyphs
/// against its direction and keeps it where the glyphs are, over the run.
#[test]
fn the_outer_shadow_lies_under_the_run_and_the_inner_over_it() -> Result<(), DrawError> {
    let outer: a::OuterShadowEffect = xml(
        r#"<a:outerShdw blurRad="38100" dist="38100" dir="2700000"><a:srgbClr val="000000"/></a:outerShdw>"#,
    );
    let inner: a::InnerShadowEffect = xml(
        r#"<a:innerShdw blurRad="63500" dist="50800" dir="0"><a:srgbClr val="000000"/></a:innerShdw>"#,
    );
    let black = ResolvedColor::new(Rgb::new(0, 0, 0), 0.5);
    let effects = RunEffects {
        outer_shadow: Some(OuterShadow {
            effect: &outer,
            color: black,
        }),
        inner_shadow: Some(InnerShadow {
            effect: &inner,
            color: black,
        }),
        ..RunEffects::default()
    };
    let out = around(
        drawing()?,
        &effects,
        24.0,
        Rect::new(10.0, -20.0, 5.0, 30.0),
    )?;
    assert_eq!(out.len(), 3);
    assert!(matches!(out[1], Item::Path(_)));
    let share = (24.0_f64 / 90.0).sqrt();
    let o = layer(&out[0])
        .filter
        .as_deref()
        .expect("a filter")
        .primitives();
    assert!(
        matches!(o[0], Primitive::GaussianBlur { input: Input::SourceAlpha, std_dev_x, .. } if (std_dev_x - 4.0 / 3.0 * share).abs() < 1e-9)
    );
    match o[1] {
        Primitive::Offset { dx, dy, .. } => {
            let d = 4.0 / 2.0_f64.sqrt() * share;
            assert!((dx - d).abs() < 1e-9 && (dy - d).abs() < 1e-9, "{dx} {dy}");
        }
        _ => panic!("an offset"),
    }
    let i = layer(&out[2])
        .filter
        .as_deref()
        .expect("a filter")
        .primitives();
    assert!(
        matches!(&i[0], Primitive::ComponentTransfer { a: Transfer::Table(t), .. } if t == &[1.0, 0.0])
    );
    match i[2] {
        Primitive::Offset { dx, dy, .. } => {
            assert!(
                (dx + 50800.0 / 9525.0).abs() < 1e-9 && dy.abs() < 1e-9,
                "{dx} {dy}"
            );
        }
        _ => panic!("an offset"),
    }
    assert!(matches!(
        i.last(),
        Some(Primitive::Composite {
            input2: Input::SourceAlpha,
            op: CompositeOp::In,
            ..
        })
    ));
    Ok(())
}

/// The outer shadow of a glowing run is cast from the letters over their glow, as the shadow of a shape
/// is cast from its face with the glow; its region holds all the glow reaches, however narrow the letters.
#[test]
fn the_shadow_of_a_glowing_run_is_cast_from_its_glow_too() -> Result<(), DrawError> {
    let glow: a::GlowEffect = xml(r#"<a:glow rad="254000"><a:srgbClr val="FF0000"/></a:glow>"#);
    let shadow: a::OuterShadowEffect =
        xml(r#"<a:outerShdw dist="38100" dir="0"><a:srgbClr val="000000"/></a:outerShdw>"#);
    let glows = Some(Glow {
        effect: &glow,
        color: red(0.6),
    });
    let outer_shadow = Some(OuterShadow {
        effect: &shadow,
        color: ResolvedColor::new(Rgb::new(0, 0, 0), 0.5),
    });
    let cell = Rect::new(10.0, -20.0, 5.0, 30.0);
    let draw = |glow: Option<Glow<'_>>| {
        let effects = RunEffects {
            glow,
            outer_shadow,
            ..RunEffects::default()
        };
        around(drawing()?, &effects, 48.0, cell)
    };
    let both = draw(glows)?;
    assert_eq!(both.len(), 3, "the shadow, the glow and the run");
    let cast = layer(&both[0]);
    assert_eq!(cast.items, both[1..], "the run over its glow");

    let plain = draw(None)?;
    let alone = layer(&plain[0]);
    assert_eq!(alone.items, drawing()?, "the letters without a glow");
    let primitives = |group: &Group| {
        let filter = group.filter.as_deref().expect("a filter");
        (filter.primitives().to_vec(), filter.region())
    };
    let ((of_both, region), (of_letters, _)) = (primitives(cast), primitives(alone));
    assert_eq!(of_both, of_letters, "moved and blurred alike");
    let (_, reached) = primitives(layer(&both[1]));
    assert!(
        region.x <= reached.x && region.x + region.width >= reached.x + reached.width,
        "{region:?} holds {reached:?}"
    );
    Ok(())
}

/// A run with no glow or shadow is its drawing alone.
#[test]
fn a_run_without_effects_is_its_drawing() -> Result<(), DrawError> {
    let out = around(
        drawing()?,
        &RunEffects::default(),
        24.0,
        Rect::new(0.0, 0.0, 1.0, 1.0),
    )?;
    assert_eq!(out, drawing()?);
    Ok(())
}
