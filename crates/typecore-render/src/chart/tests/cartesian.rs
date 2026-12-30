//! The cartesian plots drawn on their own: how their value axes are divided, where an area's points
//! stand, and the style and series effects of bars, lines, pies and areas.

use typecore_color::Rgb;
use typecore_draw::Item;
use typecore_model::chart::{BarDirection, ChartAxis, ChartData, ChartType, CrossBetween};
use typecore_model::resolve::Effects;

use crate::chart::cartesian::area::area_chart;
use crate::chart::cartesian::bar::bar_chart;
use crate::chart::cartesian::grid::plot_scale;
use crate::chart::cartesian::line::line_chart;
use crate::chart::radial::pie::pie_chart;
use crate::chart::rig::{
    Drawn, Rig, chart_data, effects, fills, groups, hex, near, numbers, paths, series, stated_in,
    stroked,
};
use crate::chart::scale::ScaleRoom;

/// A line chart of one black series over `values`.
fn line_of<'a>(values: &[f64]) -> ChartData<'a> {
    let mut c = chart_data(ChartType::Line, vec![series(values, "000000")]);
    c.categories = Vec::new();
    c
}

/// PowerPoint scaled a line plot 323 px high over data reaching 30 to 35 in fives, and one 260 px high
/// over data reaching 50 to 60 in tens.
#[test]
fn the_value_axis_leaves_headroom_and_divides_as_powerpoint_does() {
    let scale = |values: &[f64], count: usize, up: f64| {
        let c = line_of(values);
        let room = ScaleRoom { across: 0.0, up };
        Rig::default().with(&c, |chart| {
            plot_scale(&chart.with_scales(room), count, false)
                .expect("a scale")
                .expect("a plot")
                .scale
        })
    };
    let plot = scale(&[18.0, 24.0, 21.0, 30.0], 4, 323.0);
    assert_eq!(plot.max, 35.0);
    assert_eq!(
        plot.ticks,
        vec![0.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0]
    );
    let tall = scale(&[30.0, 50.0], 2, 260.0);
    assert_eq!(tall.max, 60.0);
    assert_eq!(tall.ticks[1], 10.0);
}

/// The value axis of a horizontal bar chart is divided by the length it has across and by the width of
/// its labels, that of columns by the length up and by their height: data reaching 47 in tens along 400 px
/// and in fives up as many.
#[test]
fn a_horizontal_bar_chart_divides_its_value_axis_by_the_length_across() {
    let labels = |direction: BarDirection| {
        let mut c = line_of(&[14.1, 30.0, 47.0, 20.0]);
        c.chart_type = ChartType::Bar;
        c.bar_direction = Some(direction);
        c.value_axis = Some(ChartAxis {
            delete: Some(false),
            ..ChartAxis::default()
        });
        let items = Rig::default().with_fonts(&c, |chart| {
            let chart = &chart.with_scales(ScaleRoom {
                across: 400.0,
                up: 400.0,
            });
            bar_chart(chart, (0.0, 0.0, 400.0, 400.0), (420.0, 420.0)).expect("bars")
        });
        numbers(&items).iter().map(|n| n.0).collect::<Vec<_>>()
    };
    let across = labels(BarDirection::Bar);
    assert!(
        across.contains(&10.0) && !across.contains(&5.0),
        "{across:?}"
    );
    assert!(labels(BarDirection::Col).contains(&5.0));
}

/// The `x` of the area's four points along its top.
fn area_xs(cross: Option<CrossBetween>) -> Vec<f64> {
    let mut c = line_of(&[10.0, 20.0, 30.0, 40.0]);
    c.chart_type = ChartType::Area;
    c.categories = ["C0", "C1", "C2", "C3"].map(str::to_owned).to_vec();
    c.value_axis = Some(ChartAxis {
        min: Some(0.0),
        max: Some(50.0),
        cross_between: cross,
        ..ChartAxis::default()
    });
    let items = Rig::default().with(&c, |chart| {
        area_chart(chart, (0.0, 0.0, 800.0, 400.0), (800.0, 400.0)).expect("an area")
    });
    fills(&items)[0]
        .points
        .iter()
        .take(4)
        .map(|p| p.0)
        .collect()
}

/// PowerPoint for Mac 16.113 drew a four-category area chart stating `between` from the
/// first eighth of its plot to the seventh, and ones stating `midCat` or nothing from edge
/// to edge. The points between the ends stand on the 0.32 px grid.
#[test]
fn an_area_sits_where_the_value_axis_crosses() {
    let between = area_xs(Some(CrossBetween::Between));
    for (got, want) in between.iter().zip([100.0, 300.0, 500.0, 700.0]) {
        assert!(near(*got, want, 0.17), "{between:?}");
    }
    let third = 800.0_f64 / 3.0;
    for cross in [Some(CrossBetween::MidCat), None] {
        let mid = area_xs(cross);
        for (got, want) in mid.iter().zip([0.0, third, 2.0 * third, 800.0]) {
            assert!(near(*got, want, 0.17), "{cross:?}: {mid:?}");
        }
    }
}

const THEME: &str = include_str!("office-2007-theme.xml");

/// A column chart part of three series of two points under `style`, automatic but for the `own` of the first.
fn styled_part(style: u32, own: &str) -> String {
    let ser = |i: u32| {
        let own = if i == 0 { own } else { "" };
        format!(
            r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/>{own}<c:cat><c:strLit><c:ptCount val="2"/><c:pt idx="0"><c:v>A</c:v></c:pt><c:pt idx="1"><c:v>B</c:v></c:pt></c:strLit></c:cat><c:val><c:numLit><c:ptCount val="2"/><c:pt idx="0"><c:v>10</c:v></c:pt><c:pt idx="1"><c:v>20</c:v></c:pt></c:numLit></c:val></c:ser>"#
        )
    };
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:style val="{style}"/><c:chart><c:plotArea><c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>{}{}{}<c:axId val="1"/><c:axId val="2"/></c:barChart><c:catAx><c:axId val="1"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:crossAx val="1"/><c:scaling><c:max val="50"/><c:min val="0"/></c:scaling></c:valAx></c:plotArea></c:chart></c:chartSpace>"#,
        ser(0),
        ser(1),
        ser(2)
    )
}

/// The bars of a style's chart drawn in a 400 by 200 plot, its first series stating `own`.
fn styled_bars(style: u32, own: &str) -> Vec<Item> {
    let rig = Rig::with_theme(THEME);
    let space = Rig::chart_space(&styled_part(style, own));
    let data = rig.read(&space);
    rig.with(&data, |chart| {
        bar_chart(chart, (0.0, 0.0, 400.0, 200.0), (400.0, 200.0)).expect("bars")
    })
}

/// A bar of a series under a gradient style is drawn in its own gradient; a point that states a colour
/// keeps it.
#[test]
fn bars_draw_in_their_series_style_fill() {
    let items = styled_bars(18, "");
    let bars = paths(&items)
        .into_iter()
        .filter(|d| d.linear && d.bounds.width > 20.0)
        .count();
    assert_eq!(bars, 6);
    let own = r#"<c:dPt><c:idx val="0"/><c:spPr><a:solidFill><a:srgbClr val="123456"/></a:solidFill></c:spPr></c:dPt>"#;
    let items = styled_bars(18, own);
    assert_eq!(
        paths(&items)
            .into_iter()
            .filter(|d| d.linear && d.bounds.width > 20.0)
            .count(),
        5
    );
    assert_eq!(
        fills(&items).iter().filter(|d| hex(d) == "123456").count(),
        1
    );
}

/// A style's shadows go under every bar of the plot and inside it, cut at the plot, and a
/// style's top bevel lays strips along the sides of each bar, over its lit face.
#[test]
fn style_shadows_go_under_every_bar_and_bevels_over_each() {
    let items = styled_bars(26, "");
    let drawn = paths(&items);
    let first_bar = drawn
        .iter()
        .position(|d| d.linear && d.bounds.width > 20.0)
        .expect("a bar");
    let shadows = drawn
        .iter()
        .filter(|d| d.filtered && d.fill.is_some_and(|f| f.rgb == Rgb::new(0, 0, 0)))
        .count();
    assert!(shadows >= 6, "{shadows}");
    assert!(
        drawn.iter().take(first_bar).any(|d| d.filtered),
        "the shadows come first"
    );
    assert!(
        groups(&items).clipped >= 1,
        "the shadows are cut at the plot"
    );
    // The bevel of each of the six bars lies along its four sides.
    let edges = |d: &Drawn| {
        let b = d.bounds;
        [b.x, b.y, b.x + b.width, b.y + b.height]
    };
    let (faces, strips): (Vec<_>, Vec<_>) = drawn[first_bar..]
        .iter()
        .filter(|d| d.linear)
        .partition(|d| d.bounds.width.min(d.bounds.height) > 20.0);
    assert_eq!(faces.len(), 6);
    for face in faces {
        let face = edges(face);
        for (side, edge) in face.iter().enumerate() {
            let along = |strip: &&Drawn| {
                let [left, top, right, foot] = edges(strip);
                let within = left > face[0] - 0.5
                    && top > face[1] - 0.5
                    && right < face[2] + 0.5
                    && foot < face[3] + 0.5;
                within && near([left, top, right, foot][side], *edge, 0.5)
            };
            assert!(strips.iter().any(along), "{face:?} {side}");
        }
    }
}

/// A series' own effects, as PowerPoint 16.113.2 drew them: a column series' shadow and glow
/// go under every bar of the plot, its soft edge and inner shadow on each bar, and a series
/// stating none draws neither. A line series' shadow is cast from its line and lies under
/// it, and a pie's is cast from its slices and lies under the whole pie.
#[test]
fn a_series_own_effects_draw_under_every_bar_and_on_each() {
    let shadow_soft = effects(
        r#"<a:effectLst><a:outerShdw blurRad="101600" dist="127000" rotWithShape="0"><a:srgbClr val="000000"><a:alpha val="60000"/></a:srgbClr></a:outerShdw><a:softEdge rad="101600"/></a:effectLst>"#,
    );
    let glow_inner = effects(
        r#"<a:effectLst><a:glow rad="127000"><a:srgbClr val="FF0000"><a:alpha val="60000"/></a:srgbClr></a:glow><a:innerShdw blurRad="127000" dist="76200" dir="2700000"><a:srgbClr val="000000"/></a:innerShdw></a:effectLst>"#,
    );
    let mut c = chart_data(
        ChartType::Bar,
        vec![
            series(&[10.0, 20.0], "4472C4"),
            series(&[10.0, 20.0], "ED7D31"),
            series(&[10.0, 20.0], "70AD47"),
        ],
    );
    c.bar_direction = Some(BarDirection::Col);
    c.categories = vec!["A".into(), "B".into()];
    c.series[0].look.effects = Some(Effects::List(&shadow_soft));
    c.series[1].look.effects = Some(Effects::List(&glow_inner));
    let items = Rig::default().with(&c, |chart| {
        bar_chart(chart, (0.0, 0.0, 400.0, 200.0), (400.0, 200.0)).expect("bars")
    });
    let drawn = groups(&items);
    assert_eq!(
        drawn
            .floods
            .iter()
            .filter(|f| **f == Rgb::new(0xFF, 0, 0))
            .count(),
        2
    );
    let plain: Vec<_> = fills(&items)
        .into_iter()
        .filter(|d| hex(d) == "70AD47")
        .collect();
    assert!(plain.iter().all(|d| !d.filtered));

    let shadow = effects(
        r#"<a:effectLst><a:outerShdw blurRad="101600" dist="127000" rotWithShape="0"><a:srgbClr val="000000"><a:alpha val="60000"/></a:srgbClr></a:outerShdw></a:effectLst>"#,
    );
    let mut line = line_of(&[10.0, 20.0, 15.0]);
    line.series[0] = stated_in(series(&[10.0, 20.0, 15.0], "123456"), ChartType::Line);
    line.series[0].look.effects = Some(Effects::List(&shadow));
    let items = Rig::default().with(&line, |chart| {
        line_chart(chart, (0.0, 0.0, 400.0, 200.0), (400.0, 200.0)).expect("a line")
    });
    // The line is drawn once, over the shadow cast from it.
    let lines = stroked(&items, "123456");
    assert_eq!(lines.len(), 2);
    assert!(lines[0].filtered && !lines[1].filtered);

    let mut pie = line.clone();
    pie.chart_type = ChartType::Pie;
    let items = Rig::default().with(&pie, |chart| {
        pie_chart(chart, (0.0, 0.0, 200.0, 200.0), (200.0, 200.0), [None; 2]).expect("a pie")
    });
    assert_eq!(fills(&items).len(), 6);
}

/// An area series' own glow stops at the plot's top and bottom and runs past its sides.
#[test]
fn an_areas_own_effects_are_cut_at_the_plot() {
    let glow = effects(
        r#"<a:effectLst><a:glow rad="254000"><a:srgbClr val="FF0000"><a:alpha val="60000"/></a:srgbClr></a:glow></a:effectLst>"#,
    );
    let mut c = line_of(&[0.0, 50.0, 10.0]);
    c.chart_type = ChartType::Area;
    c.categories = ["C0", "C1", "C2"].map(str::to_owned).to_vec();
    c.value_axis = Some(ChartAxis {
        min: Some(0.0),
        max: Some(50.0),
        ..ChartAxis::default()
    });
    c.series[0].look.effects = Some(Effects::List(&glow));
    let items = Rig::default().with(&c, |chart| {
        area_chart(chart, (30.0, 20.0, 400.0, 200.0), (460.0, 240.0)).expect("an area")
    });
    let drawn = groups(&items);
    assert!(drawn.floods.contains(&Rgb::new(0xFF, 0, 0)));
    assert!(drawn.clipped >= 1);
}
