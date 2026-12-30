//! What the shapes of a series are drawn in where they state a part of it.

use typecore_color::Rgb;
use typecore_model::chart::ChartData;

use super::{Dress, Dresses};
use crate::chart::context::Chart;
use crate::chart::rig::Rig;
use crate::effects::spec::EffectsSpec;
use crate::spec::fill::Stop;
use crate::spec::line::LineFill;
use crate::spec::{FillSpec, PatternSpec};
use crate::test_support::{part as xml_part, png};
use crate::units::px;

/// The theme of Office 2007: a solid first fill style, gradients after it, a line of 9525 EMU first, and
/// a bevel in the last effect style.
const THEME: &str = include_str!("../tests/office-2007-theme.xml");

pub(super) const RED: &str = r#"<a:solidFill><a:srgbClr val="C00000"/></a:solidFill>"#;
pub(super) const HATCH: &str = r#"<a:pattFill prst="wdUpDiag"><a:fgClr><a:srgbClr val="C00000"/></a:fgClr><a:bgClr><a:srgbClr val="FFFF00"/></a:bgClr></a:pattFill>"#;

/// The rig's document under [`THEME`], its chart part relating `rId1` to a picture 32 px square at 96 dpi.
fn rig() -> Rig {
    let mut rig = Rig::with_picture(png(32, 32, 8, 2, Some(3_780)));
    rig.document.theme = xml_part(THEME);
    rig
}

/// A column chart part under `style`, its one series of 3 and -2 stating `own`: its `c:spPr`, its
/// `c:invertIfNegative` and its points.
fn part(style: u32, own: &str) -> String {
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><c:style val="{style}"/><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/>{own}<c:val><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>3</c:v></c:pt><c:pt idx="1"><c:v>-2</c:v></c:pt></c:numLit></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:delete val="1"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:delete val="1"/><c:crossAx val="1"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#
    )
}

/// What `read` makes of the dresses of the series of [`part`].
pub(super) fn dressed<R>(
    style: u32,
    own: &str,
    read: impl FnOnce(&Chart<'_, '_>, &Dresses<'_, '_, '_>) -> R,
) -> R {
    dressed_in(&rig(), style, own, read)
}

/// What `read` makes of the dresses of the series of [`part`] in the document of `rig`.
fn dressed_in<R>(
    rig: &Rig,
    style: u32,
    own: &str,
    read: impl FnOnce(&Chart<'_, '_>, &Dresses<'_, '_, '_>) -> R,
) -> R {
    let space = Rig::chart_space(&part(style, own));
    let data: ChartData<'_> = rig.read(&space);
    rig.with(&data, |chart| {
        let dresses = Dresses::of(chart, &chart.series[0]).expect("dresses");
        read(chart, &dresses)
    })
}

/// What a series that states the `c:spPr` of `look` under `style` is drawn in.
fn whole(style: u32, look: &str) -> Dress {
    let own = format!("<c:spPr>{look}</c:spPr>");
    dressed(style, &own, |_, dresses| dresses.whole().clone())
}

/// The colour of a solid `fill`.
fn plain(fill: &FillSpec) -> String {
    match fill {
        FillSpec::Solid(color) => rgb(color.rgb),
        other => panic!("not a solid fill: {other:?}"),
    }
}

pub(super) fn rgb(color: Rgb) -> String {
    format!("{:02X}{:02X}{:02X}", color.r, color.g, color.b)
}

/// The colour and the width of the border of `dress`, `None` where it has none.
fn border(dress: &Dress) -> Option<(String, f64)> {
    dress.border.as_ref().map(|line| match &line.fill {
        LineFill::Solid(color) => (rgb(color.rgb), line.width),
        other => panic!("not a solid line: {other:?}"),
    })
}

fn ruled(color: &str, width: f64) -> Option<(String, f64)> {
    Some((color.to_owned(), width))
}

/// The width of the bevel of `dress` where it stands in a scene, px: nought for one that raises nothing.
fn bevel(dress: &Dress) -> Option<f64> {
    let relief = dress.relief.as_ref()?;
    let bevel = relief.shape.bevel_top.as_ref();
    Some(bevel.map_or(0.0, |bevel| bevel.width))
}

/// Whether `dress` casts an outer shadow.
fn casts(dress: &Dress) -> bool {
    matches!(&dress.effects, Some(EffectsSpec::List(list)) if list.outer_shadow.is_some())
}

/// Style 34 rules each shape in its colour shaded by half, and style 26 fills it with a gradient, casts
/// a shadow and bevels it: a shape keeps what it does not state, and an empty `c:spPr` changes nothing.
#[test]
fn a_shape_takes_each_part_it_leaves_out_from_the_style() {
    for style in [34, 26] {
        let unstated = dressed(style, "", |_, dresses| dresses.whole().clone());
        assert_eq!(whole(style, ""), unstated, "style {style}");
        assert_eq!(
            whole(style, RED),
            Dress {
                fill: whole(1, RED).fill,
                ..unstated.clone()
            },
            "style {style}"
        );
    }
    assert_eq!(border(&whole(34, RED)), ruled("345B89", 1.0));
    let raised = whole(26, RED);
    assert!(casts(&raised) && bevel(&raised).is_some_and(|width| width > 0.0));

    let shadowless = whole(26, "<a:effectLst/>");
    assert!(!casts(&shadowless));
    assert_eq!(shadowless.relief, raised.relief);
    assert!(matches!(shadowless.fill, FillSpec::Gradient(_)));
}

/// In a drawing in black and white the shapes of a series take nothing of the chart's style.
#[test]
fn a_style_gives_the_shapes_of_a_drawing_in_black_and_white_nothing() {
    let mut rig = rig();
    rig.monochrome = true;
    let bare = dressed_in(&rig, 2, "", |_, dresses| dresses.whole().clone());
    assert!(matches!(bare.fill, FillSpec::Solid(_)));
    assert!(bare.border.is_none() && bare.effects.is_none() && bare.relief.is_none());
    for style in [10, 18, 26, 34, 42] {
        let dress = dressed_in(&rig, style, "", |_, dresses| dresses.whole().clone());
        assert_eq!(dress, bare, "style {style}");
        assert_ne!(whole(style, ""), bare, "style {style}");
    }
}

/// A line stands by its parts over the border of the style; where the style gives none, one without a
/// fill draws none and one without a width is 0.75 pt wide.
#[test]
fn a_line_stands_by_its_parts_over_the_border_of_the_style() {
    let line = |style, line: &str| border(&whole(style, line));
    assert_eq!(
        line(34, r#"<a:ln w="38100"/>"#),
        ruled("345B89", px(38_100))
    );
    assert_eq!(line(26, r#"<a:ln w="38100"/>"#), None);
    let red = format!("<a:ln>{RED}</a:ln>");
    assert_eq!(line(34, &red), ruled("C00000", px(9_525)));
    assert_eq!(line(26, &red), ruled("C00000", px(9_525)));
    let wide = format!(r#"<a:ln w="38100">{RED}</a:ln>"#);
    for style in [34, 26] {
        assert_eq!(line(style, &wide), ruled("C00000", px(38_100)));
        assert_eq!(line(style, r#"<a:ln w="38100"><a:noFill/></a:ln>"#), None);
    }
    let dashed = whole(34, r#"<a:ln><a:prstDash val="dash"/></a:ln>"#);
    assert_eq!(border(&dashed), ruled("345B89", 1.0));
    let dash = dashed.border.expect("a border").dash;
    assert_ne!(dash, whole(34, "").border.expect("a border").dash);
}

/// A point with a `c:spPr` of its own takes what it leaves out from the style, not from its series; one
/// without is drawn as one with the others.
#[test]
fn a_point_takes_what_it_leaves_out_from_the_style_and_not_from_its_series() {
    let series = format!(r#"<c:spPr>{RED}<a:ln w="38100">{HATCH}</a:ln></c:spPr>"#);
    let point = |look: &str| {
        format!(r#"{series}<c:dPt><c:idx val="0"/><c:invertIfNegative val="0"/>{look}</c:dPt>"#)
    };
    let own = point(r#"<c:spPr><a:ln w="19050"/></c:spPr>"#);
    dressed(34, &own, |_, dresses| {
        assert!(!dresses.shares(0) && dresses.shares(1));
        let own = dresses.point(0).expect("a dress");
        assert_eq!(plain(&own.fill), "4F81BD");
        assert_eq!(border(&own), ruled("345B89", px(19_050)));
        assert_eq!(*dresses.point(1).expect("a dress"), *dresses.whole());
        assert_eq!(plain(&dresses.whole().fill), "C00000");
    });
    dressed(34, &point(""), |_, dresses| {
        assert!(dresses.shares(0));
        assert_eq!(*dresses.point(0).expect("a dress"), *dresses.whole());
    });
}

/// `a:sp3d` takes the place of the bevel of the style, one that states none included, and is drawn under
/// a scene alone: that of the style, or one stated beside it.
#[test]
fn a_shapes_own_solid_takes_the_place_of_the_bevel_under_a_scene() {
    let solid = r#"<a:sp3d><a:bevelT w="127000" h="63500"/></a:sp3d>"#;
    let scene = r#"<a:scene3d><a:camera prst="orthographicFront"/><a:lightRig rig="threePt" dir="t"/></a:scene3d>"#;
    let width = |style, look: &str| bevel(&whole(style, look));
    assert_eq!(width(26, ""), Some(px(63_500)));
    assert_eq!(width(26, solid), Some(px(127_000)));
    assert_eq!(width(26, "<a:sp3d/>"), Some(0.0));
    assert_eq!(width(34, solid), None);
    assert_eq!(width(34, &format!("{scene}{solid}")), Some(px(127_000)));
}

/// A bar below nought that `c:invertIfNegative` turns is white, ruled in the theme's dark colour where the
/// style gives it no border; one in more than one colour is turned round, and a picture stays as it is.
#[test]
fn a_bar_below_nought_is_turned() {
    let turned = |style, look: &str| {
        let own = format!(r#"<c:spPr>{look}</c:spPr><c:invertIfNegative val="1"/>"#);
        dressed(style, &own, |_, dresses| {
            (dresses.whole().clone(), dresses.turned(1).expect("a dress"))
        })
    };
    let (_, bar) = turned(2, RED);
    assert_eq!(plain(&bar.fill), "FFFFFF");
    assert_eq!(border(&bar), ruled("000000", px(9_525)));
    let (_, bar) = turned(34, "");
    assert_eq!(plain(&bar.fill), "FFFFFF");
    assert_eq!(border(&bar), ruled("345B89", 1.0));

    let (whole, bar) = turned(26, "");
    let (FillSpec::Gradient(run), FillSpec::Gradient(back)) = (&whole.fill, &bar.fill) else {
        panic!("gradients");
    };
    let ends = |stops: &[Stop]| stops.iter().map(|s| rgb(s.color.rgb)).collect::<Vec<_>>();
    assert_eq!(
        ends(&back.stops),
        ends(&run.stops).into_iter().rev().collect::<Vec<_>>()
    );
    assert_eq!(
        (bar.border, bar.effects, bar.relief),
        (None, whole.effects, whole.relief)
    );

    let (whole, bar) = turned(2, HATCH);
    let colours = |fill: &FillSpec| match fill {
        FillSpec::Pattern(PatternSpec {
            foreground,
            background,
            ..
        }) => (rgb(foreground.rgb), rgb(background.rgb)),
        other => panic!("not a pattern: {other:?}"),
    };
    let (fore, back) = colours(&whole.fill);
    assert_eq!(colours(&bar.fill), (back, fore));

    let picture =
        r#"<a:blipFill><a:blip r:embed="rId1"/><a:stretch><a:fillRect/></a:stretch></a:blipFill>"#;
    let (whole, bar) = turned(2, picture);
    assert_eq!(bar, whole);
}
