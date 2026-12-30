//! What each chart type draws, its titles and its legend.

use typecore_model::chart::{
    BarDirection, ChartAxis, ChartLegend, ChartMarker, ChartType, LegendPosition, MarkerSymbol,
};

use crate::chart::common::pt_px;
use crate::chart::rig::{
    Drawn, Leaf, Rig, chart_data, colour, filled, leaves, paths, runs_of, series, stroked, typed,
};

const W: f64 = 960.0;
const H: f64 = 540.0;

#[test]
fn an_empty_chart_draws_nothing() {
    let mut c = chart_data(ChartType::Bar, vec![]);
    c.categories.clear();
    // A space stating no `c:spPr` draws no frame.
    assert!(paths(&Rig::default().draw(&c, W, H)).is_empty());
}

#[test]
fn a_bar_chart_draws_a_bar_per_point() {
    let c = chart_data(ChartType::Bar, vec![series(&[10.0, 20.0, 30.0], "FF0000")]);
    assert_eq!(filled(&Rig::default().draw(&c, W, H), "FF0000").len(), 3);
}

#[test]
fn a_line_chart_draws_its_line_and_a_marker_per_point() {
    // The first series' automatic marker is a diamond in the series' colour.
    let c = chart_data(ChartType::Line, vec![series(&[1.0, 2.0, 3.0], "00FF00")]);
    let items = Rig::default().draw(&c, W, H);
    let line: Vec<_> = stroked(&items, "00FF00")
        .into_iter()
        .filter(|d| d.fill.is_none())
        .collect();
    assert_eq!(line.len(), 1);
    // An automatic marker takes the automatic colour of the series' place.
    let markers = filled(&items, "4472C4");
    assert_eq!(markers.len(), 3);
    assert!(markers.iter().all(|d| d.bounds.width < 12.0));
}

#[test]
fn a_pie_draws_a_slice_per_point() {
    let c = chart_data(ChartType::Pie, vec![series(&[25.0, 25.0, 50.0], "000000")]);
    let items = Rig::default().draw(&c, W, H);
    assert_eq!(paths(&items).iter().filter(|d| d.fill.is_some()).count(), 3);
}

#[test]
fn a_pie_of_one_point_is_a_disc() {
    let c = chart_data(ChartType::Pie, vec![series(&[100.0], "000000")]);
    let items = Rig::default().draw(&c, W, H);
    let discs: Vec<_> = paths(&items)
        .into_iter()
        .filter(|d| d.fill.is_some())
        .collect();
    assert_eq!(discs.len(), 1);
    let b = discs[0].bounds;
    assert!((b.width - b.height).abs() < 0.5, "{b:?}");
}

#[test]
fn a_doughnut_draws_a_slice_per_point() {
    let c = chart_data(
        ChartType::Doughnut,
        vec![series(&[1.0, 2.0, 3.0], "000000")],
    );
    let items = Rig::default().draw(&c, W, H);
    assert_eq!(paths(&items).iter().filter(|d| d.fill.is_some()).count(), 3);
}

/// `chart-look.pptx` slides 10 and 11: every series of a doughnut is a ring, the first
/// innermost, the rings sharing the band outside the hole.
#[test]
fn a_doughnut_draws_a_ring_per_series() {
    let mut c = chart_data(
        ChartType::Doughnut,
        vec![
            series(&[1.0, 2.0, 3.0], "000000"),
            series(&[3.0, 2.0, 1.0], "000000"),
        ],
    );
    c.hole_size = Some(50.0);
    let items = Rig::default().draw(&c, W, H);
    let slices: Vec<_> = paths(&items)
        .into_iter()
        .filter(|d| d.fill.is_some())
        .collect();
    assert_eq!(slices.len(), 6);
    // The outer ring's slices reach further out than the inner ring's.
    let reach = |s: &[Drawn]| {
        s.iter()
            .map(|d| d.bounds.width.max(d.bounds.height))
            .fold(0.0, f64::max)
    };
    assert!(reach(&slices[3..]) > reach(&slices[..3]) + 10.0);
}

#[test]
fn a_title_is_drawn() {
    let mut c = chart_data(ChartType::Bar, vec![series(&[1.0], "000000")]);
    c.title = Some("My Chart".to_owned());
    c.title_rich = typed("My Chart");
    assert_eq!(
        runs_of(&Rig::default().draw_text(&c, W, H), "My Chart").len(),
        1
    );
}

/// PowerPoint 16.114 for Mac drew the title of a chart after its plot and before its legend, over the
/// columns where it takes no room of its own (`testing/powerpoint-probes/chart-drawing`).
#[test]
fn a_title_stands_over_the_plot_and_under_the_legend() {
    let mut c = chart_data(ChartType::Bar, vec![series(&[1.0, 2.0], "00FF00")]);
    c.vary_colors = Some(false);
    c.title = Some("Revenue".to_owned());
    c.title_rich = typed("Revenue");
    c.title_overlay = Some(true);
    c.legend = Some(ChartLegend::default());
    let items = Rig::default().draw_text(&c, W, H);
    let green = Some(colour("00FF00"));
    let named = leaves(&items).into_iter().filter_map(|leaf| match leaf {
        Leaf::Path(path) => (path.fill == green).then_some("green"),
        Leaf::Run(run) => (run.text == "Revenue").then_some("title"),
    });
    let named: Vec<_> = named.collect();
    assert_eq!(named, ["green", "green", "title", "green"]);
}

/// PowerPoint 16.113 for Mac drew a typed title stating no colour and no face in black, with an
/// 18 pt title's baseline 24.48 pt below the frame's top.
#[test]
fn an_unstated_title_is_black_and_seated_as_powerpoint_seats_it() {
    let mut c = chart_data(ChartType::Bar, vec![series(&[1.0, 2.0], "000000")]);
    c.title = Some("Revenue".to_owned());
    c.title_rich = typed("Revenue");
    let items = Rig::default().draw_text(&c, W, H);
    let title = &runs_of(&items, "Revenue")[0];
    assert_eq!(title.fill.map(|f| f.rgb), Some(colour("000000").rgb));
    assert!((title.y - pt_px(24.48)).abs() < pt_px(0.4), "{}", title.y);
}

/// PowerPoint 16.113 for Mac set a typed chart title and axis titles whose runs state no size
/// at 18 pt, and a legend with no `c:txPr` at 10 pt.
#[test]
fn unstated_titles_draw_at_18_pt_and_an_unstated_legend_at_10_pt() {
    let mut c = chart_data(ChartType::Bar, vec![series(&[1.0, 2.0], "000000")]);
    c.vary_colors = Some(false);
    c.title = Some("Revenue".to_owned());
    c.title_rich = typed("Revenue");
    c.category_axis = Some(ChartAxis {
        delete: Some(false),
        title: Some("Quarter".to_owned()),
        title_rich: typed("Quarter"),
        ..ChartAxis::default()
    });
    c.value_axis = Some(ChartAxis {
        delete: Some(false),
        title: Some("Sales".to_owned()),
        title_rich: typed("Sales"),
        ..ChartAxis::default()
    });
    c.legend = Some(ChartLegend {
        position: LegendPosition::B,
        ..ChartLegend::default()
    });
    let items = Rig::default().draw_text(&c, W, H);
    for label in ["Revenue", "Quarter", "Sales"] {
        let run = &runs_of(&items, label)[0];
        assert!((run.size - 24.0).abs() < 1e-6, "{label}: {}", run.size);
    }
    let legend = &runs_of(&items, "S")[0];
    assert!((legend.size - pt_px(10.0)).abs() < 1e-6, "{}", legend.size);
}

/// PowerPoint 16.113 for Mac keyed a line series in its legend with a stroke carrying the
/// series marker, capped at 6 pt.
#[test]
fn a_line_series_legend_key_is_a_stroke_with_its_capped_marker() {
    let mut s = series(&[1.0, 2.0], "FF0000");
    s.marker = Some(ChartMarker {
        symbol: Some(MarkerSymbol::Circle),
        size: Some(9),
        ..ChartMarker::default()
    });
    let mut c = chart_data(ChartType::Line, vec![s]);
    c.legend = Some(ChartLegend {
        position: LegendPosition::B,
        ..ChartLegend::default()
    });
    let items = Rig::default().draw(&c, W, H);
    // The plot's markers are 9 pt (12 px) across and the key's 6 pt (8 px).
    let widths: Vec<f64> = filled(&items, "4472C4")
        .iter()
        .map(|d| d.bounds.width)
        .collect();
    assert!(widths.iter().any(|w| (w - 8.0).abs() < 0.1), "{widths:?}");
    assert!(widths.iter().any(|w| (w - 12.0).abs() < 0.1), "{widths:?}");
    // The key's stroke is short and level.
    assert!(
        stroked(&items, "FF0000")
            .iter()
            .any(|d| d.bounds.height < 1e-6 && d.bounds.width < 40.0)
    );
}

/// A bottom legend's entries follow one another by their own widths, so a long label never
/// runs under the next key.
#[test]
fn bottom_legend_entries_are_spaced_by_their_labels() {
    let mut long = series(&[1.0], "FF0000");
    long.name = Some("A rather long series name".to_owned());
    let mut c = chart_data(ChartType::Bar, vec![long, series(&[2.0], "00FF00")]);
    c.legend = Some(ChartLegend {
        position: LegendPosition::B,
        ..ChartLegend::default()
    });
    let items = Rig::default().draw(&c, W, H);
    let key_x = |hex: &str| {
        filled(&items, hex)
            .iter()
            .find(|d| d.bounds.width < 15.0)
            .map(|d| d.bounds.x)
            .expect("a key")
    };
    assert!(key_x("00FF00") - key_x("FF0000") > 150.0);
}

#[test]
fn a_right_legend_draws_a_swatch_per_series() {
    let mut c = chart_data(
        ChartType::Bar,
        vec![series(&[1.0], "FF0000"), series(&[2.0], "00FF00")],
    );
    c.legend = Some(ChartLegend {
        position: LegendPosition::R,
        ..ChartLegend::default()
    });
    let items = Rig::default().draw(&c, W, H);
    for hex in ["FF0000", "00FF00"] {
        assert!(
            filled(&items, hex).iter().any(|d| d.bounds.width < 15.0),
            "{hex}"
        );
    }
}

#[test]
fn a_category_axis_title_is_drawn() {
    let mut c = chart_data(ChartType::Bar, vec![series(&[1.0, 2.0], "000000")]);
    c.category_axis = Some(ChartAxis {
        delete: Some(false),
        title: Some("Categories".to_owned()),
        title_rich: typed("Categories"),
        ..ChartAxis::default()
    });
    assert_eq!(
        runs_of(&Rig::default().draw_text(&c, W, H), "Categories").len(),
        1
    );
}

/// Measured in PowerPoint for Mac 16.113: an unstated turn draws a title level on an axis
/// along the bottom and turned a quarter anticlockwise on one up the left, and a horizontal
/// bar chart puts its category axis up the left and its value axis along the bottom. A
/// stated turn is drawn as stated.
#[test]
fn an_axis_title_sits_by_its_axis_and_turns_with_its_side() {
    let axis = |title: &str, rotation: Option<f64>| ChartAxis {
        title: Some(title.to_owned()),
        title_rich: typed(title),
        title_rotation: rotation,
        ..ChartAxis::default()
    };
    let mut c = chart_data(ChartType::Bar, vec![series(&[1.0, 2.0], "000000")]);
    c.bar_direction = Some(BarDirection::Bar);
    c.category_axis = Some(axis("Quarter", None));
    c.value_axis = Some(axis("Sales", None));
    let items = Rig::default().draw_text(&c, W, H);
    let quarter = &runs_of(&items, "Quarter")[0];
    let sales = &runs_of(&items, "Sales")[0];
    assert!(quarter.turned && !sales.turned);
    assert!(sales.y > quarter.y, "Sales sits under the plot");

    c.bar_direction = Some(BarDirection::Col);
    c.category_axis = Some(axis("Quarter", Some(-90.0)));
    c.value_axis = Some(axis("Sales", Some(0.0)));
    let items = Rig::default().draw_text(&c, W, H);
    assert!(runs_of(&items, "Quarter")[0].turned);
    assert!(!runs_of(&items, "Sales")[0].turned);
}

/// PowerPoint 16.113 for Mac filled an area series of an opaque colour opaque, hiding the
/// series behind it.
#[test]
fn an_area_chart_fills_its_area_opaque() {
    let c = chart_data(ChartType::Area, vec![series(&[1.0, 2.0, 3.0], "FF0000")]);
    let areas = filled(&Rig::default().draw(&c, W, H), "FF0000");
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].fill.map(|f| f.alpha), Some(1.0));
}

#[test]
fn a_scatter_chart_draws_a_marker_per_point() {
    let mut s = series(&[10.0, 20.0, 30.0], "0000FF");
    s.x_values = Some(vec![1.0, 2.0, 3.0]);
    let c = chart_data(ChartType::Scatter, vec![s]);
    assert_eq!(filled(&Rig::default().draw(&c, W, H), "4472C4").len(), 3);
}

/// An opaque fill draws an opaque bubble (`chart-look.pptx` slide 23).
#[test]
fn a_bubble_chart_draws_a_bubble_per_point() {
    let mut s = series(&[10.0, 20.0], "FF8800");
    s.x_values = Some(vec![1.0, 2.0]);
    s.bubble_sizes = Some(vec![100.0, 400.0]);
    let c = chart_data(ChartType::Bubble, vec![s]);
    let bubbles = filled(&Rig::default().draw(&c, W, H), "FF8800");
    assert_eq!(bubbles.len(), 2);
    assert!(bubbles.iter().all(|d| d.fill.map(|f| f.alpha) == Some(1.0)));
    // The larger size draws the larger bubble, by the square root of the sizes.
    let ratio = bubbles[1].bounds.width / bubbles[0].bounds.width;
    assert!((ratio - 2.0).abs() < 0.05, "{ratio}");
}
