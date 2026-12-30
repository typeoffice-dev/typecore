//! What a chart's shapes are filled with where one colour does not say it: the gradient or the
//! pattern a series or a point states, and the patterns that tell automatic fills apart in black
//! and white.

use typecore_color::Rgb;
use typecore_draw::{Item, Paint, PathItem};
use typecore_model::chart::ChartData;

use crate::chart::monochrome::state;
use crate::chart::rig::{Drawn, Rig, paths};

const NS: &str = r#"xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
const PATTERN: &str = r#"<c:spPr><a:pattFill prst="trellis"><a:fgClr><a:srgbClr val="000000"/></a:fgClr><a:bgClr><a:srgbClr val="FF0000"/></a:bgClr></a:pattFill></c:spPr>"#;
const GRADIENT: &str = r#"<c:spPr><a:gradFill><a:gsLst><a:gs pos="0"><a:srgbClr val="102030"/></a:gs><a:gs pos="100000"><a:srgbClr val="F0E0D0"/></a:gs></a:gsLst><a:lin ang="5400000"/></a:gradFill></c:spPr>"#;
const SOLID: &str = r#"<c:spPr><a:solidFill><a:srgbClr val="4472C4"/></a:solidFill></c:spPr>"#;
const AXES: &str = r#"<c:axId val="1"/><c:axId val="2"/>"#;

/// The chart space around `plot`, a chart element, with no axes drawn.
fn space(plot: &str, legend: bool) -> String {
    let axis = |name: &str, id: u32, other: u32, at: &str| {
        format!(
            r#"<c:{name}><c:axId val="{id}"/><c:scaling/><c:delete val="1"/><c:axPos val="{at}"/><c:crossAx val="{other}"/></c:{name}>"#
        )
    };
    let axes = if plot.contains("axId") {
        axis("catAx", 1, 2, "b") + &axis("valAx", 2, 1, "l")
    } else {
        String::new()
    };
    let legend = if legend {
        r#"<c:legend><c:legendPos val="r"/></c:legend>"#
    } else {
        ""
    };
    format!(
        r#"<c:chartSpace {NS}><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/>{plot}{axes}</c:plotArea>{legend}</c:chart></c:chartSpace>"#
    )
}

/// Three points in the element `tag`.
fn values(tag: &str) -> String {
    format!(
        r#"<c:{tag}><c:numLit><c:ptCount val="3"/><c:pt idx="0"><c:v>5</c:v></c:pt><c:pt idx="1"><c:v>8</c:v></c:pt><c:pt idx="2"><c:v>6</c:v></c:pt></c:numLit></c:{tag}>"#
    )
}

/// Series `i` with what it states between its number and its values.
fn ser(i: usize, stated: &str) -> String {
    format!(
        r#"<c:ser><c:idx val="{i}"/><c:order val="{i}"/>{stated}{}</c:ser>"#,
        values("val")
    )
}

/// The paths of `items` that are filled, in order.
fn filled(items: &[Item]) -> Vec<&PathItem> {
    items
        .iter()
        .flat_map(|item| match item {
            Item::Path(p) if p.fill.is_some() => vec![p],
            Item::Group(g) => filled(&g.items),
            _ => Vec::new(),
        })
        .collect()
}

/// `P` a pattern, `G` a gradient, else the red of the colour, of each filled path of `plot`.
fn paints(plot: &str, legend: bool, prepare: impl Fn(&mut ChartData<'_>)) -> Vec<String> {
    let rig = Rig::default();
    let chart = Rig::chart_space(&space(plot, legend));
    let mut data = rig.read(&chart);
    prepare(&mut data);
    filled(&rig.draw(&data, 400.0, 300.0))
        .into_iter()
        .filter_map(|p| p.fill.as_ref())
        .map(|f| match &f.paint {
            Paint::Solid(c) => format!("{:02X}", c.rgb.r),
            Paint::Pattern(_) => "P".to_owned(),
            Paint::Linear(_) => "G".to_owned(),
            _ => "other".to_owned(),
        })
        .collect()
}

fn columns(series: &str) -> String {
    format!(
        r#"<c:barChart><c:barDir val="col"/><c:varyColors val="0"/>{series}{AXES}</c:barChart>"#
    )
}

fn pie(points: &str) -> String {
    format!("<c:pieChart>{}</c:pieChart>", ser(0, points))
}

/// Bars, areas, slices and rings, and the keys of a legend, are filled with the
/// pattern or the gradient their series states.
#[test]
fn a_series_fills_its_shapes_with_its_pattern_or_its_gradient() {
    for (fill, name) in [(PATTERN, "P"), (GRADIENT, "G")] {
        let bars = paints(&columns(&(ser(0, fill) + &ser(1, SOLID))), true, |_| ());
        assert_eq!(bars.iter().filter(|p| *p == name).count(), 4, "{bars:?}");
        assert_eq!(bars.iter().filter(|p| *p == "44").count(), 4, "{bars:?}");
        let area = format!("<c:areaChart>{}{AXES}</c:areaChart>", ser(0, fill));
        assert_eq!(paints(&area, false, |_| ()), [name]);
        assert_eq!(paints(&pie(fill), false, |_| ()), [name; 3]);
        let rings = format!("<c:doughnutChart>{}</c:doughnutChart>", ser(0, fill));
        assert_eq!(paints(&rings, false, |_| ()), [name; 3]);
    }
}

/// A point's own fill takes the place of its series', a colour as well as a pattern.
#[test]
fn a_point_fills_with_what_it_states_itself() {
    let point = |fill: &str| format!(r#"<c:dPt><c:idx val="1"/>{fill}</c:dPt>"#);
    let slices = paints(&pie(&(SOLID.to_owned() + &point(PATTERN))), false, |_| ());
    assert_eq!(slices, ["44", "P", "44"]);
    let slices = paints(&pie(&(PATTERN.to_owned() + &point(SOLID))), false, |_| ());
    assert_eq!(slices, ["P", "44", "P"]);
}

/// In black and white the series that state no fill are black, white and then patterned, each
/// ruled in black, and a stated colour stays.
#[test]
fn automatic_fills_are_told_apart_by_patterns_in_black_and_white() {
    let stated: String = (0..4).map(|i| ser(i, "")).collect::<String>() + &ser(4, SOLID);
    let bars = paints(&columns(&stated), false, state);
    let group = ["00", "FF", "P", "P", "44"];
    assert_eq!(bars.len(), 15, "{bars:?}");
    for name in group {
        let expected = group.iter().filter(|g| **g == name).count() * 3;
        assert_eq!(bars.iter().filter(|b| *b == name).count(), expected);
    }
    assert_eq!(paints(&pie(""), false, state), ["00", "FF", "P"]);

    let rig = Rig::default();
    let chart = Rig::chart_space(&space(&columns(&stated), false));
    let mut data = rig.read(&chart);
    state(&mut data);
    let drawn = paths(&rig.draw(&data, 400.0, 300.0));
    let bars = drawn
        .iter()
        .filter(|d| d.fill.is_some() || d.pattern)
        .map(|d| d.bounds);
    for bar in bars {
        let ruled = |d: &&Drawn| d.fill.is_none() && !d.pattern && d.bounds == bar;
        let line = drawn.iter().find(ruled).and_then(|d| d.stroke);
        let (colour, width) = line.expect("a ruled bar");
        assert!((width - 1.0).abs() < 1e-9, "{width}");
        assert_eq!(colour.rgb.r, 0);
    }
}

/// The points of a chart whose colours vary by point are told apart in black and white, the ones the file
/// states anything of among them, in whichever order it states them.
#[test]
fn stated_points_keep_their_places_in_black_and_white() {
    let point = |idx: u32, look: &str| format!(r#"<c:dPt><c:idx val="{idx}"/>{look}</c:dPt>"#);
    let explosion = r#"<c:explosion val="10"/>"#;
    let drawn = |points: &str| paints(&pie(points), false, state);
    for stated in [
        point(1, explosion),
        point(2, explosion),
        point(2, explosion) + &point(0, explosion),
        point(2, "") + &point(1, explosion) + &point(0, ""),
    ] {
        assert_eq!(drawn(&stated), ["00", "FF", "P"], "{stated}");
    }
    assert_eq!(drawn(&point(2, SOLID)), ["00", "FF", "44"]);
    assert_eq!(
        drawn(&(point(5, SOLID) + &point(0, SOLID))),
        ["44", "FF", "P"]
    );
}

/// In black and white a point that states no fill in a `c:spPr` of its own is filled as its place is where
/// the points vary, else as its series would be that stated none. Such a bar is drawn before the others.
#[test]
fn a_point_with_a_shape_of_its_own_is_automatic_in_black_and_white() {
    let stated = SOLID.to_owned() + r#"<c:dPt><c:idx val="1"/><c:spPr/></c:dPt>"#;
    assert_eq!(paints(&pie(&stated), false, state), ["44", "FF", "44"]);
    let bars = paints(&columns(&ser(0, &stated)), false, state);
    assert_eq!(bars, ["00", "44", "44"]);
}

/// The lines of the series that state no colour are black.
#[test]
fn automatic_lines_are_black_in_black_and_white() {
    let plot = format!(
        "<c:lineChart>{}{}{AXES}</c:lineChart>",
        ser(0, ""),
        ser(1, "")
    );
    let rig = Rig::default();
    let chart = Rig::chart_space(&space(&plot, false));
    let mut data = rig.read(&chart);
    state(&mut data);
    assert!(
        data.series
            .iter()
            .all(|s| s.color.rgb.r == 0 && s.color.rgb.b == 0)
    );
}

/// The points of the only series of a line chart, which vary, keep their own symbols in black and white
/// but take no colours: the segments and the markers are black.
#[test]
fn varied_lines_are_black_in_black_and_white() {
    let plot = format!("<c:lineChart>{}{AXES}</c:lineChart>", ser(0, ""));
    let rig = Rig::default();
    let chart = Rig::chart_space(&space(&plot, false));
    let mut data = rig.read(&chart);
    let colours = |data: &ChartData<'_>| -> Vec<Rgb> {
        let drawn = paths(&rig.draw(data, 400.0, 300.0));
        let colour = |d: &Drawn| d.fill.or(d.stroke.map(|(colour, _)| colour));
        drawn.iter().filter_map(colour).map(|c| c.rgb).collect()
    };
    let coloured = colours(&data);
    state(&mut data);
    let black = colours(&data);
    assert_eq!(coloured.len(), black.len());
    assert!(coloured.iter().any(|c| *c != Rgb::new(0, 0, 0)));
    assert!(black.iter().all(|c| *c == Rgb::new(0, 0, 0)), "{black:?}");
}
