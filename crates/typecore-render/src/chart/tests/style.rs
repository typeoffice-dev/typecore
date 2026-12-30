//! The built-in chart styles (`c:style`) under the Office 2007 theme the probe documents were
//! saved under: SlideGlance 1's chart style tests.

use typecore_color::{ResolvedColor, Rgb};
use typecore_model::chart::ChartData;

use crate::chart::dress::{Dress, Dresses};
use crate::chart::paint::Outline;
use crate::chart::rig::Rig;
use crate::chart::style::{StyleLook, moved, row_and_place};
use crate::effects::spec::EffectsSpec;
use crate::spec::FillSpec;
use crate::spec::line::LineFill;
use crate::units::px;

/// The Office 2007 theme the probe documents were saved under.
const THEME: &str = include_str!("office-2007-theme.xml");

/// A three-series column chart part under `style`; the first series states a fill of its
/// own when `stated`.
fn part(style: u32, stated: bool) -> String {
    let ser = |i: u32| {
        let fill = if stated && i == 0 {
            r#"<c:spPr><a:solidFill><a:srgbClr val="123456"/></a:solidFill></c:spPr>"#
        } else {
            ""
        };
        format!(
            r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/>{fill}<c:cat><c:strLit><c:ptCount val="2"/><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>1</c:v></c:pt><c:pt idx="1"><c:v>2</c:v></c:pt></c:numLit></c:val></c:ser>"#
        )
    };
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:style val="{style}"/><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>{}{}{}<c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:crossAx val="1"/></c:valAx></c:plotArea></c:chart></c:chartSpace>"#,
        ser(0),
        ser(1),
        ser(2)
    )
}

/// The chart look of `style` under `theme` and what the columns of each series are drawn in.
fn styled(theme: &str, style: u32, stated: bool) -> (StyleLook, Vec<Dress>) {
    let rig = Rig::with_theme(theme);
    let space = Rig::chart_space(&part(style, stated));
    let data = rig.read(&space);
    rig.with(&data, |chart| {
        let paints = chart.env.paints();
        let theme = &chart.env.schemes;
        let look = StyleLook::read(chart, &paints, theme.formats).expect("a look");
        let series = chart
            .series
            .iter()
            .map(|s| Dresses::of(chart, s).expect("dresses").whole().clone())
            .collect();
        (look, series)
    })
}

fn hex(color: &ResolvedColor) -> String {
    format!("{:02X}{:02X}{:02X}", color.rgb.r, color.rgb.g, color.rgb.b)
}

/// Whether `color` is within `units` per channel of `drew`.
fn near(color: &ResolvedColor, drew: &str, units: u8) -> bool {
    let want = u32::from_str_radix(drew, 16).expect("hex");
    let [_, r, g, b] = want.to_be_bytes();
    color.rgb.r.abs_diff(r) <= units
        && color.rgb.g.abs_diff(g) <= units
        && color.rgb.b.abs_diff(b) <= units
}

/// The colour of the border of `dress`, `None` where it has none.
fn border_hex(dress: &Dress) -> Option<String> {
    dress.border.as_ref().map(|border| match &border.fill {
        LineFill::Solid(color) => hex(color),
        other => panic!("not a solid line: {other:?}"),
    })
}

fn solid_hex(fill: Option<&FillSpec>) -> String {
    match fill {
        Some(FillSpec::Solid(c)) => hex(c),
        other => panic!("not a solid fill: {other:?}"),
    }
}

fn line_hex(outline: Option<&Outline>) -> String {
    match outline.and_then(|o| o.fill.as_ref()) {
        Some(LineFill::Solid(c)) => hex(c),
        other => panic!("not a solid line: {other:?}"),
    }
}

/// The distance, px, and the colour of the outer shadow of `dress`.
fn shadow_of(dress: &Dress) -> Option<(f64, String)> {
    match dress.effects.as_ref()? {
        EffectsSpec::List(list) => list
            .outer_shadow
            .as_ref()
            .map(|s| ((s.distance * 100.0).round() / 100.0, hex(&s.color))),
        EffectsSpec::Dag(_) => None,
    }
}

#[test]
fn rows_and_places_run_in_eights() {
    assert_eq!(row_and_place(1), Some((1, 1)));
    assert_eq!(row_and_place(17), Some((3, 1)));
    assert_eq!(row_and_place(35), Some((5, 3)));
    assert_eq!(row_and_place(48), Some((6, 8)));
    assert_eq!(row_and_place(0), None);
    assert_eq!(row_and_place(49), None);
}

/// The colours the looks were measured in, from black `tx1`.
#[test]
fn tints_of_black_give_the_measured_greys() {
    let black = ResolvedColor::opaque(Rgb::new(0, 0, 0));
    assert_eq!(
        moved(black, Some(20_000), None).rgb,
        Rgb::new(0xE7, 0xE7, 0xE7)
    );
    assert_eq!(
        moved(black, Some(95_000), None).rgb,
        Rgb::new(0x3F, 0x3F, 0x3F)
    );
}

/// A minor gridline takes the first line style in `tx1` at a 50% tint with no style and in
/// rows 1 to 5, and at a 90% tint in row 6, as PowerPoint 16.113.2 drew them: B7B7B7 and
/// 575757 over black at 0.75 pt, C8B7B7 and 915555 over 7F0000 at 2 pt.
#[test]
fn a_minor_gridline_takes_the_first_line_style_in_tinted_text() {
    let red = THEME
        .replace(
            r#"<a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1>"#,
            r#"<a:dk1><a:srgbClr val="7F0000"/></a:dk1>"#,
        )
        .replacen(r#"<a:ln w="9525""#, r#"<a:ln w="25400""#, 1);
    assert_ne!(red, THEME, "the theme copy changed");
    for (theme, light, dark, width) in [
        (THEME, "B7B7B7", "575757", 1.0),
        (red.as_str(), "C8B7B7", "915555", 25_400.0 / 9_525.0),
    ] {
        for style in [1, 2, 3, 9, 17, 25, 33, 41, 48] {
            let (look, _) = styled(theme, style, false);
            let minor = look.minor_gridline.as_ref();
            let want = if style >= 41 { dark } else { light };
            assert_eq!(line_hex(minor), want, "style {style}");
            let got = minor.map_or(0.0, |o| o.width);
            assert!((got - width).abs() < 1e-6, "style {style}: {got}");
        }
    }
}

/// Styles 17 to 32 and 41 to 48 fill each automatic bar with the theme's third fill style in
/// its colour: under the Office 2007 theme style 18's first series (4F81BD) drew from
/// 3D81CE at the bottom to 9CC2FF at the top, and styles 26 and 42 draw the same gradient
/// under their bevel. Style 17 deals greys and fills them the same way.
#[test]
fn the_gradient_styles_fill_bars_with_the_third_fill_style() {
    for style in [18, 26, 42] {
        let (_, series) = styled(THEME, style, false);
        let FillSpec::Gradient(g) = &series[0].fill else {
            panic!("style {style}: not a gradient");
        };
        assert_eq!(g.stops.len(), 2, "style {style}");
        // PowerPoint states a gradient's colours as eight-bit linear light, which holds a
        // dark sRGB channel only to two units.
        assert!(
            near(&g.stops[0].color, "3D81CE", 2) && near(&g.stops[1].color, "9CC2FF", 2),
            "style {style}"
        );
        assert!(series[0].border.is_none(), "style {style}");
    }
    let (_, series) = styled(THEME, 17, false);
    let shaded = |dress: &&Dress| matches!(dress.fill, FillSpec::Gradient(_));
    assert_eq!(series.iter().filter(shaded).count(), 3);
}

/// A fill a series states takes the place of the style's fill alone: its columns keep the shadow and the
/// bevel of the others.
#[test]
fn a_stated_fill_takes_the_place_of_the_styles_fill_alone() {
    for style in [18, 26, 42] {
        let (_, series) = styled(THEME, style, true);
        assert_eq!(solid_hex(Some(&series[0].fill)), "123456", "style {style}");
        assert!(matches!(series[1].fill, FillSpec::Gradient(_)));
        assert!(shadow_of(&series[0]).is_some(), "style {style}");
        assert_eq!(series[0].effects, series[1].effects, "style {style}");
        assert_eq!(series[0].bevel, series[1].bevel, "style {style}");
    }
}

/// The first two rows leave the chart's boxes as they are and fill the columns in their colours; the
/// second rules them in `lt1` with the first line style of the theme, which shades it 5 %.
#[test]
fn the_flat_styles_fill_in_one_colour_and_the_second_row_rules_in_the_light_colour() {
    for style in [1, 2, 3, 8, 9, 10, 16] {
        let (look, series) = styled(THEME, style, false);
        assert!(look.look.is_none(), "style {style}");
        let ruled = (style > 8).then(|| "F9F9F9".to_owned());
        for dress in &series {
            assert!(matches!(dress.fill, FillSpec::Solid(_)), "style {style}");
            assert_eq!(border_hex(dress), ruled, "style {style}");
            let width = dress.border.as_ref().map(|border| border.width);
            assert!(width.is_none_or(|width| (width - 1.0).abs() < 1e-9));
        }
    }
}

/// Style 33 and 35 as PowerPoint drew them: a white frame bordered 868686 at 0.75 pt, the
/// plot E7E7E7 under the greys and 4F81BD under accent 1, and the bars outlined in black
/// and in 345B89. Style 34 deals the accent cycle and outlines each bar in its own colour
/// shaded.
#[test]
fn the_outlined_styles_frame_the_chart_and_outline_the_bars() {
    let (grey, series) = styled(THEME, 33, false);
    let look = grey.look.as_ref().expect("a look");
    assert_eq!(solid_hex(look.space_fill.as_ref()), "FFFFFF");
    assert_eq!(line_hex(look.space_outline.as_ref()), "868686");
    assert!(
        look.space_outline
            .as_ref()
            .is_some_and(|o| (o.width - 1.0).abs() < 1e-9)
    );
    assert_eq!(solid_hex(look.plot_area_fill.as_ref()), "E7E7E7");
    let ruled = |dress: &Dress, drew: &str| {
        assert_eq!(border_hex(dress).as_deref(), Some(drew));
        assert!(matches!(dress.fill, FillSpec::Solid(_)));
    };
    for dress in &series {
        ruled(dress, "000000");
    }
    let (blue, series) = styled(THEME, 35, false);
    assert_eq!(
        solid_hex(blue.look.as_ref().and_then(|l| l.plot_area_fill.as_ref())),
        "4F81BD"
    );
    for dress in &series {
        ruled(dress, "345B89");
    }
    let (_, cycle) = styled(THEME, 34, false);
    for (dress, drew) in cycle.iter().zip(["345B89", "8B3533", "6F873C"]) {
        ruled(dress, drew);
    }
}

/// Row 2 (9 to 16) draws the theme's first effect style, row 3 (17 to 24) its second and rows 4 and 6
/// (25 to 32, 41 to 48) the third with its bevel; the first and the fifth row draw none. A theme whose third
/// style is a red shadow with no 3D tells them apart, as PowerPoint's own export of it did:
/// styles 25, 41 and 45 drew the red shadow and no bevel, styles 17 and 20 kept their black
/// one.
#[test]
fn the_styles_draw_the_theme_effects_their_row_names() {
    // 23 000 EMU is 2.41 px.
    let black = Some((2.41, "000000".to_owned()));
    for style in [9, 10, 16] {
        for s in &styled(THEME, style, false).1 {
            // 20 000 EMU is 2.1 px.
            assert_eq!(
                shadow_of(s),
                Some((2.1, "000000".to_owned())),
                "style {style}"
            );
            assert!(s.bevel.is_none(), "style {style}");
        }
    }
    for style in [17, 20, 24] {
        for s in &styled(THEME, style, false).1 {
            assert_eq!(shadow_of(s), black, "style {style}");
            assert!(s.bevel.is_none(), "style {style}");
        }
    }
    for style in [25, 26, 32, 41, 48] {
        for s in &styled(THEME, style, false).1 {
            assert_eq!(shadow_of(s), black, "style {style}");
            let bevel = s.bevel.as_ref().expect("a top bevel");
            assert_eq!(bevel.width, px(63_500), "style {style}");
        }
    }
    for style in [2, 33, 40] {
        for s in &styled(THEME, style, false).1 {
            assert!(s.effects.is_none() && s.bevel.is_none(), "style {style}");
        }
    }
    let third = THEME
        .split("<a:effectStyle>")
        .nth(3)
        .and_then(|t| t.split("</a:effectStyleLst>").next())
        .expect("a third effect style");
    let red = THEME.replacen(
        third,
        r#"<a:effectLst><a:outerShdw blurRad="0" dist="190500" dir="2700000" rotWithShape="0"><a:srgbClr val="FF0000"/></a:outerShdw></a:effectLst></a:effectStyle>"#,
        1,
    );
    for style in [17, 20] {
        assert_eq!(
            shadow_of(&styled(&red, style, false).1[0]),
            black,
            "style {style}"
        );
    }
    for style in [25, 41, 45] {
        let s = &styled(&red, style, false).1[0];
        assert_eq!(
            shadow_of(s),
            Some((20.0, "FF0000".to_owned())),
            "style {style}"
        );
        assert!(s.bevel.is_none(), "style {style}");
    }
}

/// Styles 41 to 48: a black frame, a 3F3F3F plot and white text.
#[test]
fn the_dark_styles_draw_a_black_frame_and_white_text() {
    for style in [41, 48] {
        let (look, _) = styled(THEME, style, false);
        let look = look.look.as_ref().expect("a look");
        assert_eq!(solid_hex(look.space_fill.as_ref()), "000000");
        assert!(look.space_outline.is_none());
        assert_eq!(solid_hex(look.plot_area_fill.as_ref()), "3F3F3F");
        assert_eq!(look.text_color.as_ref().map(hex).as_deref(), Some("FFFFFF"));
    }
}

/// The parts read from a chart, for a check that the rig reads the style.
#[test]
fn the_chart_part_states_its_style() {
    let rig = Rig::with_theme(THEME);
    let space = Rig::chart_space(&part(26, false));
    let data: ChartData<'_> = rig.read(&space);
    assert_eq!(data.style, Some(26));
}
