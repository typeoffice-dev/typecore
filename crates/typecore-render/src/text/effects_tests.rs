//! Glows and shadows of runs as filtered layers (SlideGlance 1's
//! `text/glow.rs` and `text/shadow.rs` tests).

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{
    Affine, CompositeOp, DrawError, FilterSpace, Group, Input, Item, MorphologyOp, Path, PathItem,
    Point, Primitive, Rect, Transfer,
};
use typecore_font::text_model::RunProperties;
use typecore_model::schema::a;
use typecore_text::applied::{Glow, InnerShadow, OuterShadow, RunEffects};
use typecore_text::drawn::{DrawnLine, DrawnPiece, PieceKind};

use super::effects::{LitRun, around, rise_pt, text_inner_shadow_scale, text_outer_shadow_px};
use super::paint::solid;
use super::runs::PX_PER_PT;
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

/// The share of the size over the baseline of a line of Arial Black, of Arial, of Wingdings, whose squares
/// PowerPoint's shadows were read from, and of the faces beside them.
const ARIAL_BLACK: f64 = 0.9365;
const ARIAL: f64 = 0.9723;
const WINGDINGS: f64 = 0.972;
const CALIBRI: f64 = 0.936;
const MALGUN_GOTHIC: f64 = 0.982;
const TIMES_NEW_ROMAN: f64 = 0.9659;

/// Letters of `size_pt` in `cell`, alone on a line of that box.
fn alone(size_pt: f64, cell: Rect) -> LitRun {
    LitRun {
        size_pt,
        cell,
        line: cell,
        rise_pt: rise_pt(size_pt, ARIAL),
    }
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
    let out = around(drawing()?, &effects, &alone(96.0, cell))?;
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
        let out = around(
            drawing()?,
            &effects,
            &alone(size, Rect::new(0.0, 0.0, 1.0, 1.0)),
        )?;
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

/// The outer shadow of small letters lies nearer to them than that of large ones, by where PowerPoint
/// 16.114 drew it (`testing/powerpoint-probes/effects-and-words` of the builder): the size of the largest
/// letters on the line, the share of it over the baseline, the distance stated and the distance drawn, in
/// points.
#[test]
fn an_outer_shadow_lies_where_powerpoint_draws_it() {
    let of_a_hundred = [
        (8.0, 21.039),
        (10.0, 25.411),
        (12.0, 27.813),
        (14.0, 31.736),
        (16.0, 33.929),
        (18.0, 37.552),
        (20.0, 39.597),
        (24.0, 46.291),
        (28.0, 51.305),
        (32.0, 56.116),
        (36.0, 60.754),
        (40.0, 65.244),
        (44.0, 69.605),
        (48.0, 73.851),
        (54.0, 80.562),
        (60.0, 86.01),
        (66.0, 92.318),
        (72.0, 98.445),
        (80.0, 105.74),
        (88.0, 112.824),
        (96.0, 119.721),
        (120.0, 140.313),
        (160.0, 171.525),
    ]
    .map(|(size, drawn)| (size, WINGDINGS, 100.0, drawn));
    let beside_other_faces = [
        (40.0, ARIAL_BLACK, 100.0, 62.898),
        (60.0, ARIAL_BLACK, 100.0, 83.933),
        (40.0, CALIBRI, 100.0, 62.898),
        (60.0, CALIBRI, 100.0, 83.933),
        (40.0, MALGUN_GOTHIC, 100.0, 65.244),
        (60.0, MALGUN_GOTHIC, 100.0, 87.041),
        (40.0, TIMES_NEW_ROMAN, 100.0, 65.244),
        (60.0, TIMES_NEW_ROMAN, 100.0, 86.01),
    ];
    let of_other_distances = [
        (18.0, WINGDINGS, 0.25, 0.0),
        (18.0, WINGDINGS, 0.5, 0.437),
        (18.0, WINGDINGS, 1.0, 0.624),
        (18.0, WINGDINGS, 2.0, 0.997),
        (18.0, WINGDINGS, 5.0, 2.116),
        (18.0, WINGDINGS, 10.0, 3.981),
        (18.0, WINGDINGS, 50.0, 18.901),
        (40.0, WINGDINGS, 0.0, 0.0),
        (40.0, WINGDINGS, 0.4, 0.0),
        (40.0, WINGDINGS, 0.41, 0.406),
        (40.0, WINGDINGS, 0.45, 0.432),
        (40.0, WINGDINGS, 0.5, 0.465),
        (40.0, WINGDINGS, 1.0, 0.791),
        (40.0, WINGDINGS, 2.0, 1.442),
        (40.0, WINGDINGS, 5.0, 3.395),
        (40.0, WINGDINGS, 10.0, 6.65),
        (40.0, WINGDINGS, 50.0, 32.692),
        (10.0, ARIAL_BLACK, 3.0, 1.006),
        (14.0, ARIAL_BLACK, 4.0, 1.468),
        (20.0, ARIAL_BLACK, 9.0, 3.777),
        (28.0, ARIAL_BLACK, 9.0, 4.687),
        (40.0, ARIAL_BLACK, 27.0, 17.092),
        (80.0, ARIAL_BLACK, 3.0, 3.076),
        (120.0, ARIAL_BLACK, 9.0, 12.12),
        (160.0, ARIAL_BLACK, 9.0, 14.775),
    ];
    for (size, ascender_ratio, stated, drawn) in of_a_hundred
        .into_iter()
        .chain(beside_other_faces)
        .chain(of_other_distances)
    {
        let rise = rise_pt(size, ascender_ratio);
        let ours = text_outer_shadow_px(stated * PX_PER_PT, rise) / PX_PER_PT;
        assert!(
            (ours - drawn).abs() < 0.01,
            "{size} {ascender_ratio} {stated}: {ours}, {drawn} in PowerPoint"
        );
    }
}

/// The inner shadow of letters lies as much nearer to the edge than it states as the baseline of their
/// line is less than 108 pt under its top, by the pixels of 0.24 pt PowerPoint 16.114 drew it in: the
/// size of the largest letters on the line, the share of it over the baseline, the distance stated and
/// the distance drawn, in points.
#[test]
fn an_inner_shadow_lies_where_powerpoint_draws_it() {
    for (size, ascender_ratio, stated, drawn) in [
        (60.0, WINGDINGS, 40.0, 21.6),
        (120.0, WINGDINGS, 40.0, 43.35),
        (160.0, WINGDINGS, 40.0, 57.86),
        (150.0, ARIAL, 40.0, 54.1),
        (150.0, CALIBRI, 40.0, 51.94),
        (150.0, MALGUN_GOTHIC, 40.0, 54.58),
        (10.0, ARIAL_BLACK, 9.0, 0.72),
        (28.0, ARIAL_BLACK, 9.0, 2.16),
        (40.0, ARIAL_BLACK, 9.0, 3.12),
        (40.0, ARIAL_BLACK, 27.0, 9.36),
        (80.0, ARIAL_BLACK, 9.0, 6.24),
        (120.0, ARIAL_BLACK, 9.0, 9.36),
        (160.0, ARIAL_BLACK, 27.0, 37.44),
    ] {
        let ours = stated * text_inner_shadow_scale(rise_pt(size, ascender_ratio));
        assert!(
            (ours - drawn).abs() < 0.16,
            "{size} {ascender_ratio} {stated}: {ours}, {drawn} in PowerPoint"
        );
    }
}

/// An outer shadow blurs by a third of its radius and falls along its
/// direction, under the run; an inner shadow moves the outside of the glyphs
/// against its direction and keeps it where the glyphs are, over the run.
/// Both are moved and blurred by what the size of the letters leaves them.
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
    let at = alone(24.0, Rect::new(10.0, -20.0, 5.0, 30.0));
    let out = around(drawing()?, &effects, &at)?;
    assert_eq!(out.len(), 3);
    assert!(matches!(out[1], Item::Path(_)));
    let drawn = text_outer_shadow_px(4.0, at.rise_pt);
    let o = layer(&out[0])
        .filter
        .as_deref()
        .expect("a filter")
        .primitives();
    assert!(
        matches!(o[0], Primitive::GaussianBlur { input: Input::SourceAlpha, std_dev_x, .. } if (std_dev_x - drawn / 3.0).abs() < 1e-9)
    );
    match o[1] {
        Primitive::Offset { dx, dy, .. } => {
            let d = drawn / 2.0_f64.sqrt();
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
    let share = text_inner_shadow_scale(at.rise_pt);
    let softened = 63500.0 / 9525.0 / 3.0 * share;
    assert!(
        matches!(i[1], Primitive::GaussianBlur { std_dev_x, .. } if (std_dev_x - softened).abs() < 1e-9)
    );
    match i[2] {
        Primitive::Offset { dx, dy, .. } => {
            assert!(
                (dx + 50800.0 / 9525.0 * share).abs() < 1e-9 && dy.abs() < 1e-9,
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

/// A line of words from `words.0` to `words.1` whose largest letters have `size_pt` and `ascender_ratio`
/// of it over the baseline, in points.
fn line(words: (f64, f64), baseline: f64, size_pt: f64, ascender_ratio: f64) -> DrawnLine {
    DrawnLine {
        paragraph: 0,
        baseline: baseline * PX_PER_PT,
        words: (words.0 * PX_PER_PT, words.1 * PX_PER_PT),
        size_pt,
        ascender_ratio,
        highlight_band: None,
        bullet: None,
        pieces: Vec::new(),
        trailing: Vec::new(),
        spread: 0.0,
    }
}

/// The 24 pt square of Wingdings whose shadows were read, at 137.75 pt on `line`.
fn square(line: &DrawnLine) -> DrawnPiece {
    DrawnPiece {
        run: 1,
        kind: PieceKind::Text,
        text: "n".to_owned(),
        props: RunProperties::default(),
        x: 137.75 * PX_PER_PT,
        width: 17.875 * PX_PER_PT,
        baseline: line.baseline,
        size_pt: 24.0,
        glyphs: Vec::new(),
    }
}

/// Where the ink of [`square`] stands, in px.
fn ink(square: &DrawnPiece) -> Rect {
    let em = square.size_pt * PX_PER_PT;
    let side = em * (1357.0 - 173.0) / 2048.0;
    Rect::new(
        square.x + em * 173.0 / 2048.0,
        square.baseline - em * 1332.0 / 2048.0,
        side,
        side,
    )
}

/// The outer shadow `attributes` state of [`square`] on `line`: the drawn items, the shadow first.
fn cast(line: &DrawnLine, attributes: &str) -> Result<Vec<Item>, DrawError> {
    let stated: a::OuterShadowEffect = xml(&format!(
        r#"<a:outerShdw {attributes}><a:srgbClr val="FF0000"/></a:outerShdw>"#
    ));
    let effects = RunEffects {
        outer_shadow: Some(OuterShadow {
            effect: &stated,
            color: red(1.0),
        }),
        ..RunEffects::default()
    };
    let piece = square(line);
    let letters = Item::Path(PathItem::filled(Path::rect(ink(&piece))?, solid(red(1.0))));
    around(vec![letters], &effects, &LitRun::of(line, &piece))
}

/// A shadow that is scaled and skewed leans about the point `@algn` names of the box of its line, from the
/// first word to the end of the last and from the top of the line down by the pitch of a single line of its
/// largest letters, whichever run casts it: the corners of the shadow of a square between 40 pt and larger
/// letters, from its top left one clockwise, less the way it lies from there, where PowerPoint 16.114 drew
/// them (`leaning-shadows`), in points.
#[test]
fn a_leaning_shadow_leans_about_the_box_of_its_line() -> Result<(), DrawError> {
    // 60 pt Arial on the line and 20 pt Calibri in the break that ends it, then 40 pt Arial alone.
    let first = line((80.0, 285.75), 107.0, 60.0, 0.94375);
    let second = line((80.0, 177.25), 161.0, 40.0, ARIAL);
    for (line, stated, theirs) in [
        (
            &first,
            r#"sy="-30000" kx="800400" algn="bl""#,
            [
                (132.519, 131.183),
                (146.394, 131.183),
                (149.684, 127.02),
                (135.809, 127.02),
            ],
        ),
        (
            &first,
            r#"sx="150000" sy="50000" kx="1800000" algn="bl""#,
            [
                (151.994, 106.695),
                (172.806, 106.695),
                (180.817, 113.633),
                (160.004, 113.633),
            ],
        ),
        (
            &first,
            r#"sx="50000" sy="150000" kx="-1200000" ky="600000" algn="br""#,
            [
                (223.905, 50.347),
                (230.842, 52.794),
                (225.792, 73.606),
                (218.855, 71.159),
            ],
        ),
        (
            &second,
            r#"sx="50000" sy="50000" algn="br""#,
            [
                (158.514, 157.696),
                (165.451, 157.696),
                (165.451, 164.633),
                (158.514, 164.633),
            ],
        ),
    ] {
        let out = cast(line, stated)?;
        let [shadow, Item::Path(_)] = out.as_slice() else {
            panic!("the shadow under the square, got {out:?}");
        };
        let shadow = layer(shadow);
        let [Item::Group(leaning)] = shadow.items.as_slice() else {
            panic!("the leaning square, got {:?}", shadow.items);
        };
        let from = ink(&square(line));
        let (right, foot) = (from.x + from.width, from.y + from.height);
        let corners = [
            (from.x, from.y),
            (right, from.y),
            (right, foot),
            (from.x, foot),
        ];
        let region = shadow.filter.as_deref().expect("a filter").region();
        for ((x, y), their) in corners.into_iter().zip(theirs) {
            let at = leaning.transform.apply(Point::new(x, y));
            let ours = (at.x / PX_PER_PT, at.y / PX_PER_PT);
            assert!(
                (ours.0 - their.0).abs() < 0.03 && (ours.1 - their.1).abs() < 0.03,
                "{stated}: {ours:?}, {their:?} in PowerPoint"
            );
            assert!(
                (region.x..=region.x + region.width).contains(&at.x)
                    && (region.y..=region.y + region.height).contains(&at.y),
                "{region:?} holds {at:?}"
            );
        }
    }
    Ok(())
}

/// A shadow keeps its own blur and its own distance whatever it is scaled by, one that states no scale
/// and no skew is not transformed, and one scaled to nothing is not drawn.
#[test]
fn a_scale_touches_neither_the_blur_nor_the_distance() -> Result<(), DrawError> {
    let line = line((80.0, 177.25), 161.0, 40.0, ARIAL);
    let of = |more: &str| cast(&line, &format!(r#"blurRad="152400" dist="127000" {more}"#));
    let plain = of("")?;
    let scaled = of(r#"sx="200000" sy="200000" algn="ctr""#)?;
    let primitives = |out: &[Item]| {
        let filter = layer(&out[0]).filter.as_deref().expect("a filter");
        filter.primitives().to_vec()
    };
    assert_eq!(primitives(&scaled), primitives(&plain));
    assert!(matches!(layer(&plain[0]).items.as_slice(), [Item::Path(_)]));
    let [Item::Group(grown)] = layer(&scaled[0]).items.as_slice() else {
        panic!("the scaled square");
    };
    assert_ne!(grown.transform, Affine::IDENTITY);

    let gone = of(r#"sx="0" sy="0""#)?;
    assert!(matches!(gone.as_slice(), [Item::Path(_)]), "{gone:?}");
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
        around(drawing()?, &effects, &alone(48.0, cell))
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
    let at = alone(24.0, Rect::new(0.0, 0.0, 1.0, 1.0));
    let out = around(drawing()?, &RunEffects::default(), &at)?;
    assert_eq!(out, drawing()?);
    Ok(())
}
