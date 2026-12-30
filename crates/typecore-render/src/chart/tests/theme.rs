//! The theme's text colour and line width on what a chart states nothing for, and the
//! effects a series or a point states.

use typecore_color::Rgb;
use typecore_model::chart::{
    BarDirection, ChartAxis, ChartData, ChartDataPoint, ChartType, ShapeLook, TickMark,
};
use typecore_model::resolve::Effects;
use typecore_model::schema::a;

use super::{named, shown_axis};
use crate::chart::rig::{
    Rig, chart_data, colour, effects, filled_in, fills, groups, hex, line, near, paths, runs_of,
};
use crate::test_support::xml;

const W: f64 = 960.0;
const H: f64 = 540.0;

/// The colours and widths of the straight lines `rig` draws of `c`.
fn lines(rig: &Rig, c: &ChartData<'_>) -> Vec<(String, f64)> {
    paths(&rig.draw(c, W, H))
        .iter()
        .filter(|d| d.fill.is_none() && d.points.len() == 2)
        .filter_map(|d| {
            d.stroke.map(|(c, w)| {
                (
                    format!("{:02X}{:02X}{:02X}", c.rgb.r, c.rgb.g, c.rgb.b),
                    (w * 100.0).round() / 100.0,
                )
            })
        })
        .collect()
}

/// Measured in PowerPoint 16.113 for Mac under a theme whose `dk1` was `C00000` and whose
/// minor font was Georgia: tick labels with no `c:txPr` drew 10 pt `C00000`, and the axis
/// lines, tick marks and gridlines stating no `c:spPr` drew `C00000`, 0.75 pt. A stated
/// size on the axis wins.
#[test]
fn unstated_tick_labels_and_axis_lines_take_the_theme_text() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[3.0], "FF0000")]);
    c.theme_text_color = Some(Rgb::new(0xC0, 0x00, 0x00));
    c.theme_minor_font = Some("Georgia".to_owned());
    c.value_axis = Some(ChartAxis {
        major_gridlines: true,
        ..shown_axis()
    });
    c.category_axis = Some(shown_axis());
    let rig = Rig::with_dark("C00000", 9_525);
    let items = rig.draw_text(&c, W, H);
    for label in ["A", "3"] {
        let run = &runs_of(&items, label)[0];
        assert_eq!(
            run.fill.map(|f| f.rgb),
            Some(Rgb::new(0xC0, 0, 0)),
            "{label}"
        );
        assert!(near(run.size, 13.33, 0.01), "{label}");
    }
    let drawn = lines(&rig, &c);
    assert!(
        !drawn.is_empty() && drawn.iter().all(|l| *l == ("C00000".to_owned(), 1.0)),
        "{drawn:?}"
    );
    let body: a::TextBody = xml(
        r#"<a:txBody><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1400"/></a:pPr><a:endParaRPr/></a:p></a:txBody>"#,
    );
    if let Some(axis) = c.value_axis.as_mut() {
        axis.text_properties = Some(&body);
    }
    let items = rig.draw_text(&c, W, H);
    let run = &runs_of(&items, "3")[0];
    assert!(near(run.size, 18.67, 0.01));
    assert_eq!(run.fill.map(|f| f.rgb), Some(Rgb::new(0xC0, 0, 0)));
}

/// Measured in PowerPoint 16.113.2 under a theme whose `dk1` was `7F0000` and whose first
/// line style was 2 pt: the gridlines, axis lines and tick marks stating no `c:spPr` drew
/// `7F0000` 2 pt under every `c:style` from 1 to 48, as under none, the minor tick marks too (16.114,
/// `testing/powerpoint-probes/chart-styles`, `left`).
#[test]
fn every_chart_style_draws_unstated_lines_in_the_theme_text() {
    for style in [
        None,
        Some(1),
        Some(9),
        Some(17),
        Some(25),
        Some(33),
        Some(41),
        Some(48),
    ] {
        let mut c = chart_data(ChartType::Bar, vec![named("One", &[3.0], "FF0000")]);
        c.style = style;
        c.value_axis = Some(ChartAxis {
            major_gridlines: true,
            ..shown_axis()
        });
        c.category_axis = Some(shown_axis());
        let drawn = lines(&Rig::with_dark("7F0000", 25_400), &c);
        assert!(
            drawn.len() > 5 && drawn.iter().all(|l| *l == ("7F0000".to_owned(), 2.67)),
            "{style:?}: {drawn:?}"
        );
    }
}

/// A minor gridline stating no outline in a chart whose theme states no format scheme is a line one pixel
/// wide in the text colour at a 50% tint; the major gridlines stay in the text colour.
#[test]
fn an_unstated_minor_gridline_is_half_as_dark_as_a_major_one() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[3.0], "FF0000")]);
    c.value_axis = Some(ChartAxis {
        major_gridlines: true,
        minor_gridlines: true,
        major_tick_mark: Some(TickMark::None),
        minor_tick_mark: Some(TickMark::None),
        ..shown_axis()
    });
    c.category_axis = Some(shown_axis());
    let drawn = lines(&Rig::default(), &c);
    let minor: Vec<_> = drawn.into_iter().filter(|l| l.0 != "000000").collect();
    assert!(
        minor.len() > 3 && minor.iter().all(|l| l.0 == "BCBCBC" && l.1 == 1.0),
        "{minor:?}"
    );
}

const RED_GLOW: &str = r#"<a:effectLst><a:glow rad="127000"><a:srgbClr val="FF0000"><a:alpha val="60000"/></a:srgbClr></a:glow></a:effectLst>"#;
const DROP_SHADOW: &str = r#"<a:effectLst><a:outerShdw blurRad="101600" dist="127000" dir="16200000" algn="ctr" rotWithShape="0"><a:srgbClr val="000000"><a:alpha val="60000"/></a:srgbClr></a:outerShdw></a:effectLst>"#;
const LEANING_CTR: &str = r#"<a:effectLst><a:outerShdw blurRad="101600" sy="50000" kx="-1200000" algn="ctr" rotWithShape="0"><a:srgbClr val="000000"><a:alpha val="60000"/></a:srgbClr></a:outerShdw></a:effectLst>"#;
const LEANING_BL: &str = r#"<a:effectLst><a:outerShdw blurRad="101600" sy="50000" kx="-1200000" algn="bl" rotWithShape="0"><a:srgbClr val="000000"><a:alpha val="60000"/></a:srgbClr></a:outerShdw></a:effectLst>"#;

/// A data point's own effects, measured in PowerPoint 16.113.2 on a column series: the
/// second point's glow around its bar alone, and the third point, coloured apart, casting
/// its own shadow.
#[test]
fn a_data_points_own_effects_draw_around_its_bar_alone() {
    let glow = effects(RED_GLOW);
    let shadow = effects(DROP_SHADOW);
    let mut c = chart_data(
        ChartType::Bar,
        vec![named("One", &[30.0, 42.0, 18.0], "4472C4")],
    );
    c.bar_direction = Some(BarDirection::Col);
    let look = |list| ShapeLook {
        effects: Some(Effects::List(list)),
        ..ShapeLook::default()
    };
    let glowing = ChartDataPoint {
        idx: 1,
        look: Some(look(&glow)),
        ..ChartDataPoint::default()
    };
    let shadowed = ChartDataPoint {
        idx: 2,
        color: Some(colour("70AD47")),
        look: Some(ShapeLook {
            effects: Some(Effects::List(&shadow)),
            ..filled_in(colour("70AD47"))
        }),
        ..ChartDataPoint::default()
    };
    c.series[0].data_points = vec![glowing, shadowed];
    let items = Rig::default().draw(&c, W, H);
    let drawn = groups(&items);
    assert_eq!(
        drawn
            .floods
            .iter()
            .filter(|f| **f == Rgb::new(0xFF, 0, 0))
            .count(),
        1
    );
    assert!(fills(&items).iter().any(|d| hex(d) == "70AD47"));
    // The shadow is a copy of its bar; the glow is the only filter flooding red.
    assert!(paths(&items).iter().filter(|d| d.filtered).count() >= 2);
}

/// A doughnut series' own shadow goes under the whole ring, as a pie's goes under the pie,
/// and an area series' own glow under its area, kept above the plot's bottom: PowerPoint
/// 16.113.2 drew both.
#[test]
fn doughnut_and_area_series_draw_their_own_effects() {
    let shadow = effects(DROP_SHADOW);
    let mut ring = chart_data(
        ChartType::Doughnut,
        vec![named("One", &[30.0, 42.0, 18.0], "4472C4")],
    );
    ring.series[0].look.effects = Some(Effects::List(&shadow));
    let items = Rig::default().draw(&ring, W, H);
    let all = paths(&items);
    // The shadow is cast under the ring, whose slices are drawn once.
    let first_plain = all.iter().position(|d| !d.filtered).expect("the ring");
    assert!(all.iter().take(first_plain).any(|d| d.filtered));
    let slices = fills(&items).iter().filter(|d| !d.filtered).count();
    assert_eq!(slices, 3);

    let glow = effects(RED_GLOW);
    let mut area = chart_data(
        ChartType::Area,
        vec![
            named("One", &[30.0, 42.0, 18.0], "4472C4"),
            named("Two", &[10.0, 12.0, 8.0], "ED7D31"),
        ],
    );
    area.series[1].look.effects = Some(Effects::List(&glow));
    let items = Rig::default().draw(&area, W, H);
    let drawn = groups(&items);
    assert!(drawn.floods.contains(&Rgb::new(0xFF, 0, 0)));
    assert!(drawn.clipped >= 1);
    let order: Vec<String> = fills(&items)
        .iter()
        .filter(|d| !d.filtered)
        .map(hex)
        .collect();
    assert_eq!(order, ["4472C4", "ED7D31"]);
}

/// PowerPoint 16.113.2 drew a doughnut's and a pie's scaled or skewed shadow as one copy
/// per slice, cut at the chart's frame, and an area's and a line's as one copy of the
/// whole series, cut at the plot. A shadow that neither scales nor skews draws no copy.
#[test]
fn a_series_draws_its_scaled_or_skewed_shadow_as_copies() {
    let ctr = effects(LEANING_CTR);
    let bl = effects(LEANING_BL);
    let plain = effects(DROP_SHADOW);
    let copies = |chart_type: ChartType, list: &a::EffectList| {
        let mut c = chart_data(
            chart_type,
            vec![named("One", &[30.0, 42.0, 18.0], "4472C4")],
        );
        c.series[0].look.effects = Some(Effects::List(list));
        groups(&Rig::default().draw(&c, W, H)).leaning
    };
    assert_eq!(copies(ChartType::Doughnut, &ctr), 3);
    assert_eq!(copies(ChartType::Pie, &ctr), 3);
    assert_eq!(copies(ChartType::Area, &bl), 1);
    assert_eq!(copies(ChartType::Line, &bl), 1);
    for chart_type in [
        ChartType::Doughnut,
        ChartType::Pie,
        ChartType::Area,
        ChartType::Line,
    ] {
        assert_eq!(copies(chart_type, &plain), 0, "{chart_type:?}");
    }
}

/// PowerPoint 16.113.2 stroked an area series only where its `a:ln` states a colour: at
/// the stated width, or 0.75 pt where it states none. No `a:ln`, `a:noFill`, or a width
/// alone drew the fill only. A stroked area is cut at the plot's edges.
#[test]
fn an_area_strokes_only_the_line_it_states() {
    let width_only = line(r#"<a:ln w="76200"/>"#);
    let hidden = line("<a:ln><a:noFill/></a:ln>");
    let navy = line(r#"<a:ln><a:solidFill><a:srgbClr val="203864"/></a:solidFill></a:ln>"#);
    let wide_navy =
        line(r#"<a:ln w="76200"><a:solidFill><a:srgbClr val="203864"/></a:solidFill></a:ln>"#);
    let stroke = |ln: Option<&a::LineProperties>| {
        let mut c = chart_data(
            ChartType::Area,
            vec![named("One", &[30.0, 42.0, 18.0], "ED7D31")],
        );
        c.value_axis = Some(ChartAxis {
            delete: Some(true),
            ..ChartAxis::default()
        });
        c.category_axis = c.value_axis.clone();
        c.series[0].look.line = ln;
        let items = Rig::default().draw(&c, W, H);
        let area = fills(&items).into_iter().next().expect("the area");
        (
            area.stroke.map(|(c, w)| {
                (
                    format!("{:02X}{:02X}{:02X}", c.rgb.r, c.rgb.g, c.rgb.b),
                    (w * 100.0).round() / 100.0,
                )
            }),
            groups(&items).clipped,
        )
    };
    assert_eq!(stroke(None), (None, 0));
    assert_eq!(stroke(Some(&width_only)).0, None);
    assert_eq!(stroke(Some(&hidden)).0, None);
    let looks = |px: f64| Some(("203864".to_owned(), px));
    assert_eq!(stroke(Some(&navy)), (looks(1.0), 1));
    assert_eq!(stroke(Some(&wide_navy)), (looks(8.0), 1));
}
