//! What the edges of a plot and of a chart's frame cut, and where.

use typecore_color::{ResolvedColor, Rgb};
use typecore_draw::{EdgeMode, Item, LineJoin, Paint, PathItem, Rect as Bounds, Stroke};

use super::{Plot, error_box, series_box, shows, within};
use crate::chart::common::pt_px;
use crate::chart::paint::rect_path;
use crate::chart::rig::{Drawn, Rig, colour, paths};
use crate::chart::scale::Rect;
use crate::fill::tight_bounds;

const PLOT: (f64, f64, f64, f64) = (10.0, 20.0, 100.0, 50.0);

/// The outline of the box at `(x, y, w, h)`, its line `width` px wide.
fn outline([x, y, w, h]: [f64; 4], width: f64) -> Item {
    let path = rect_path(Rect::new(x, y, w, h)).expect("path");
    let black = Paint::Solid(ResolvedColor::opaque(Rgb::new(0, 0, 0)));
    let mut line = Stroke::new(black, width).expect("a line");
    line.join = LineJoin::Round;
    Item::Path(PathItem::stroked(path, line))
}

/// The outlines of the boxes at `rects`, their line `width` px wide, as the plot shows what its series draw:
/// 0 for each that is left as it is, and how many each group cut at an edge holds.
fn shown(rects: &[[f64; 4]], width: f64) -> Vec<usize> {
    let items = rects.iter().map(|rect| outline(*rect, width)).collect();
    within(items, series_box(PLOT))
        .expect("within")
        .iter()
        .map(|item| match item {
            Item::Group(group) => {
                assert!(group.clip.is_some());
                group.items.len()
            }
            _ => 0,
        })
        .collect()
}

#[test]
fn what_reaches_past_the_plot_is_cut_at_its_edges_and_the_rest_left_alone() {
    let inside = [11.0, 40.0, 20.0, 29.0];
    let past = [40.0, 10.0, 20.0, 59.0];
    assert_eq!(shown(&[inside], 2.0), [0]);
    // Neighbours are cut together.
    assert_eq!(shown(&[inside, past, past, inside], 2.0), [0, 2, 0]);
    // The pixel a line on the plot's foot, or on its top, ends in may lie past the cut.
    for top in [40.0, 20.0] {
        assert_eq!(shown(&[[40.0, top, 20.0, 30.0]], 0.2), [1]);
    }
    assert!(shown(&[], 2.0).is_empty());
}

/// The box `cut` puts round a plot with its sides at `plot`, pt of the page, in whole units of what is drawn
/// on, `units` of them to a point: each side moved to the last one before it.
fn held(plot: [f64; 4], cut: impl Fn(Plot) -> Plot, units: f64) -> [f64; 4] {
    let [left, top, right, foot] = plot.map(pt_px);
    let (x, y, w, h) = cut((left, top, right - left, foot - top));
    [x, y, x + w, y + h].map(|px| (px / pt_px(1.0) * units + 1e-6).floor())
}

/// The boxes the pages PowerPoint 16.114 saved were cut at, which stand on whole points.
#[test]
fn a_page_shows_what_the_series_draw_as_far_as_powerpoint_did() {
    for (plot, series) in [
        ([242.55, 52.65, 542.25, 352.35], [242.0, 52.0, 543.0, 353.0]),
        (
            [276.75, 64.4267, 443.25, 230.9267],
            [276.0, 64.0, 444.0, 231.0],
        ),
        (
            [20.8458, 11.1025, 86.965, 45.2483],
            [20.0, 11.0, 87.0, 45.0],
        ),
        (
            [46.6641, 22.0875, 273.705, 105.2517],
            [46.0, 22.0, 274.0, 106.0],
        ),
        (
            [342.8917, 152.9917, 441.9083, 252.0083],
            [342.0, 152.0, 442.0, 252.0],
        ),
        ([47.0, 47.0, 673.0, 358.0], [47.0, 47.0, 673.0, 358.0]),
        ([47.2, 47.2, 673.65, 358.65], [47.0, 47.0, 674.0, 359.0]),
    ] {
        assert_eq!(held(plot, series_box, 1.0), series, "{plot:?}");
    }
    for (plot, across, errors) in [
        (
            [47.2, 47.2, 673.65, 358.65],
            false,
            [47.0, 47.0, 674.0, 358.0],
        ),
        (
            [58.88, 47.0, 663.875, 329.112],
            true,
            [58.0, 47.0, 663.0, 329.0],
        ),
        (
            [54.318, 51.983, 668.438, 329.112],
            true,
            [54.0, 51.0, 668.0, 329.0],
        ),
        (
            [54.318, 51.983, 668.438, 329.112],
            false,
            [54.0, 51.0, 669.0, 329.0],
        ),
    ] {
        let cut = |plot| error_box(plot, across);
        assert_eq!(held(plot, cut, 1.0), errors, "{plot:?}");
    }
}

/// The pictures PowerPoint 16.114 saved of charts with a plot 626 pt wide and 311 high that stood `past` a
/// whole point beside 11 were drawn at 330 pixels to the inch: the edges at which they cut the series, the
/// foot of the error bars that run up and the right of the trendlines.
#[test]
fn a_picture_shows_what_the_series_draw_as_far_as_powerpoint_did() {
    for (past, series, foot, right) in [
        (0.0, [50.0, 50.0, 2923.0, 1479.0], 1475.0, 2919.0),
        (0.15, [51.0, 51.0, 2923.0, 1479.0], 1476.0, 2920.0),
        (0.25, [51.0, 51.0, 2924.0, 1480.0], 1476.0, 2920.0),
        (0.6, [53.0, 53.0, 2925.0, 1482.0], 1478.0, 2922.0),
    ] {
        let plot = [11.0, 11.0, 637.0, 322.0].map(|at| at + past);
        let cut = |edges: fn(Plot) -> Plot| held(plot, edges, 330.0 / 72.0);
        assert_eq!(cut(series_box), series, "{past}");
        assert_eq!(cut(|plot| error_box(plot, false))[3], foot, "{past}");
        assert_eq!(cut(|plot| plot)[2], right, "{past}");
    }
}

/// On a page of 96 pixels to the inch a cut drawn on the nearest whole pixel stands at the last one before
/// the edge it is for.
#[test]
fn a_cut_stands_on_the_pixels_powerpoint_cuts_at() {
    for past in [0.0, 0.2, 0.4, 0.6, 0.8] {
        let plot = (10.0 + past, 20.0 + past, 100.0, 50.0);
        let wide = outline([0.0, 0.0, 200.0, 100.0], 1.0);
        let items = within(vec![wide], series_box(plot)).expect("within");
        let [Item::Group(group)] = &items[..] else {
            panic!("{items:?}");
        };
        let clip = group.clip.as_ref().expect("a cut");
        assert_eq!(clip.edges, EdgeMode::Crisp);
        let at = tight_bounds(&clip.path);
        let pixels = [at.x, at.y, at.right(), at.bottom()].map(|px| (px + 0.5).floor());
        assert_eq!(pixels, [10.0, 20.0, 111.0, 71.0], "{past}");
    }
}

#[test]
fn the_marker_of_a_point_on_an_edge_is_shown_and_of_one_past_it_not() {
    assert!(shows(PLOT, (10.0, 70.0)) && shows(PLOT, (110.0, 20.0)));
    assert!(!shows(PLOT, (9.9, 40.0)) && !shows(PLOT, (50.0, 70.1)));
    assert!(!shows(PLOT, (f64::NAN, 40.0)));
}

/// The frame the charts below are drawn in, px.
const FRAME: (f64, f64) = (300.0, 200.0);

/// A chart of the element `kind` with one series, whose shapes and markers cast a red shadow 400 px long, in a
/// yellow space with a blue border.
fn shadowed(kind: &str) -> String {
    let (head, tail) = match kind {
        "barChart" => (
            r#"<c:barDir val="col"/><c:grouping val="clustered"/>"#,
            AXES,
        ),
        "lineChart" | "areaChart" => (r#"<c:grouping val="standard"/>"#, AXES),
        "radarChart" => (r#"<c:radarStyle val="filled"/>"#, AXES),
        "bubbleChart" => ("", AXES),
        _ => ("", ""),
    };
    let look = |more: &str| {
        format!(
            r#"<c:spPr><a:solidFill><a:srgbClr val="00B050"/></a:solidFill>{more}<a:effectLst><a:outerShdw dist="3810000" dir="2700000"><a:srgbClr val="FF0000"/></a:outerShdw></a:effectLst></c:spPr>"#
        )
    };
    let bars = r#"<c:errBars><c:errDir val="y"/><c:errBarType val="both"/><c:errValType val="fixedVal"/><c:noEndCap val="0"/><c:val val="4"/></c:errBars>"#;
    let points = |tag: &str| {
        format!(
            r#"<c:{tag}><c:numLit><c:ptCount val="3"/><c:pt idx="0"><c:v>3</c:v></c:pt><c:pt idx="1"><c:v>2</c:v></c:pt><c:pt idx="2"><c:v>1</c:v></c:pt></c:numLit></c:{tag}>"#
        )
    };
    let (marker, values) = match kind {
        "lineChart" => (
            format!(
                r#"<c:marker><c:symbol val="square"/><c:size val="40"/>{}</c:marker>"#,
                look("")
            ),
            format!("{bars}{}", points("val")),
        ),
        "barChart" => (String::new(), format!("{bars}{}", points("val"))),
        "bubbleChart" => (
            String::new(),
            [points("xVal"), points("yVal"), points("bubbleSize")].concat(),
        ),
        _ => (String::new(), points("val")),
    };
    let own =
        look(r#"<a:ln w="38100"><a:solidFill><a:srgbClr val="7030A0"/></a:solidFill></a:ln>"#);
    let axes = if tail.is_empty() {
        String::new()
    } else {
        let deleted = r#"<c:delete val="1"/>"#;
        let first = if kind == "bubbleChart" {
            "valAx"
        } else {
            "catAx"
        };
        format!(
            r#"<c:{first}><c:axId val="1"/>{deleted}<c:crossAx val="2"/></c:{first}><c:valAx><c:axId val="2"/>{deleted}<c:crossAx val="1"/></c:valAx>"#
        )
    };
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:roundedCorners val="0"/><c:chart><c:plotArea><c:{kind}>{head}<c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/>{own}{marker}{values}</c:ser>{tail}</c:{kind}>{axes}</c:plotArea></c:chart><c:spPr><a:solidFill><a:srgbClr val="FFFF00"/></a:solidFill><a:ln w="38100"><a:solidFill><a:srgbClr val="0000FF"/></a:solidFill></a:ln></c:spPr></c:chartSpace>"#
    )
}

/// The axes a chart's element names.
const AXES: &str = r#"<c:axId val="1"/><c:axId val="2"/>"#;

const KINDS: [&str; 7] = [
    "barChart",
    "lineChart",
    "areaChart",
    "pieChart",
    "doughnutChart",
    "radarChart",
    "bubbleChart",
];

/// What the chart of `kind` draws in [`FRAME`], its points `apart` where a build shows them one by one.
fn drawn(kind: &str, apart: bool) -> Vec<Item> {
    let rig = Rig {
        apart,
        ..Rig::default()
    };
    let space = Rig::chart_space(&shadowed(kind));
    rig.draw(&rig.read(&space), FRAME.0, FRAME.1)
}

/// Whether nothing `path` shows stands past the right or the foot of [`FRAME`].
fn is_held(path: &Drawn) -> bool {
    let inside = |held: Bounds| held.right() <= FRAME.0 && held.bottom() <= FRAME.1;
    inside(path.bounds) || path.clip.is_some_and(inside)
}

/// The fill of the chart space comes first and its border last, neither cut, and nothing between them shows
/// past the frame.
#[test]
fn what_a_chart_holds_is_cut_at_its_frame_under_its_border() {
    for kind in KINDS {
        let drawn = paths(&drawn(kind, false));
        let [fill, held @ .., border] = &drawn[..] else {
            panic!("{kind}: {drawn:?}");
        };
        assert_eq!(fill.fill, Some(colour("FFFF00")));
        assert!(fill.stroke.is_none() && fill.clip.is_none(), "{kind}");
        assert_eq!(border.stroke, Some((colour("0000FF"), 4.0)));
        assert!(border.fill.is_none() && border.clip.is_none(), "{kind}");

        let past = |path: &Drawn| path.bounds.right() > FRAME.0;
        assert!(held.iter().any(past), "{kind}");
        for path in held {
            assert!(is_held(path), "{kind}: {path:?}");
        }
    }
}

/// A part of a chart that a build brings in by itself moves with all it is cut at: no cut stands round one.
#[test]
fn the_parts_of_a_built_chart_hold_their_own_cuts() {
    /// The parts among `items`, none of which stands in a group that is `cut`.
    fn parts(items: &[Item], cut: bool) -> usize {
        let mut count = 0;
        for item in items {
            let Item::Group(group) = item else {
                continue;
            };
            if group.key.is_some() {
                assert!(!cut, "a cut round {:?}", group.key);
                count += 1;
            } else {
                count += parts(&group.items, cut || group.clip.is_some());
            }
        }
        count
    }
    for kind in KINDS {
        let items = drawn(kind, true);
        assert!(parts(&items, false) > 0, "{kind}");
        let drawn = paths(&items);
        for path in &drawn[..drawn.len() - 1] {
            assert!(is_held(path), "{kind}: {path:?}");
        }
    }
}
