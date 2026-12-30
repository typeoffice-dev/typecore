//! SlideGlance 1's combination chart tests.

use typecore_draw::Item;
use typecore_model::chart::{
    AxisGroup, ChartAxis, ChartData, ChartGrouping, ChartSeries, ChartSubChart, ChartType,
    CrossBetween, SecondCategories,
};

use super::{combo_chart, groups_of, layer};
use crate::chart::common::within::{cut_box, series_box};
use crate::chart::layout::{SecondAxisPlace, chart_layout};
use crate::chart::rig::{
    Rig, colour, fills, hex, line, near, paths, runs_of, segments, series, stated_in,
};

fn of_kind<'a>(chart_type: ChartType, axis: AxisGroup) -> ChartSeries<'a> {
    ChartSeries {
        values: vec![1.0, 2.0],
        sub_chart_type: Some(chart_type),
        axis_group: Some(axis),
        ..ChartSeries::default()
    }
}

#[test]
fn sub_charts_are_layered_by_type_then_by_pair() {
    let chart = ChartData {
        chart_type: ChartType::Line,
        is_combo: true,
        series: vec![
            of_kind(ChartType::Line, AxisGroup::Primary),
            of_kind(ChartType::Bar, AxisGroup::Secondary),
            of_kind(ChartType::Area, AxisGroup::Secondary),
            of_kind(ChartType::Bar, AxisGroup::Primary),
            of_kind(ChartType::Bar, AxisGroup::Primary),
        ],
        ..ChartData::default()
    };
    let order: Vec<(ChartType, AxisGroup, usize)> = groups_of(&chart)
        .iter()
        .map(|g| (g.chart_type, g.axis, g.series.len()))
        .collect();
    assert_eq!(
        order,
        vec![
            (ChartType::Area, AxisGroup::Secondary, 1),
            (ChartType::Bar, AxisGroup::Primary, 2),
            (ChartType::Bar, AxisGroup::Secondary, 1),
            (ChartType::Line, AxisGroup::Primary, 1),
        ]
    );
    assert!(layer(ChartType::Area) < layer(ChartType::Bar));
}

/// A column-and-line combo over four categories, its value axis crossing `cross`, drawn in
/// an 800 x 400 px plot.
fn crossing(cross: CrossBetween) -> Vec<Item> {
    let kind = |values: &[f64], chart_type: ChartType, hex: &str| {
        let mut s = stated_in(series(values, hex), chart_type);
        s.sub_chart_type = Some(chart_type);
        s.axis_group = Some(AxisGroup::Primary);
        s
    };
    let chart = ChartData {
        chart_type: ChartType::Bar,
        categories: ["C0", "C1", "C2", "C3"].map(str::to_owned).to_vec(),
        series: vec![
            kind(&[10.0, 20.0, 30.0, 40.0], ChartType::Bar, "110000"),
            kind(&[5.0, 15.0, 25.0, 35.0], ChartType::Line, "220000"),
        ],
        value_axis: Some(ChartAxis {
            min: Some(0.0),
            max: Some(50.0),
            cross_between: Some(cross),
            ..ChartAxis::default()
        }),
        ..ChartData::default()
    };
    Rig::default().with(&chart, |c| {
        combo_chart(
            c,
            (0.0, 0.0, 800.0, 400.0),
            (800.0, 400.0),
            SecondAxisPlace::default(),
        )
        .expect("a combo")
    })
}

fn close(got: &[f64], want: &[f64], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: {got:?}");
    for (g, w) in got.iter().zip(want) {
        // Interior positions stand on the 0.32 px grid.
        assert!(near(*g, *w, 0.17), "{what}: got {got:?}, want {want:?}");
    }
}

/// PowerPoint for Mac 16.113 put a combo's categories between the ticks, and under `midCat`
/// on them: bars of the slot over 2.5 at the default gap, centred on the ticks at thirds of
/// the plot, the end bars cut in half where the plot cuts its series, and the line's points on
/// the ticks.
#[test]
fn a_combo_puts_its_categories_where_the_value_axis_crosses() {
    let bars = |items: &[Item]| -> Vec<(f64, f64)> {
        fills(items)
            .iter()
            .filter(|d| hex(d) == "110000")
            .map(|d| (d.shown().x, d.shown().width))
            .collect()
    };
    let line_xs = |items: &[Item]| -> Vec<f64> {
        paths(items)
            .into_iter()
            .find(|d| {
                d.fill.is_none() && d.stroke.is_some_and(|(c, _)| c.rgb == colour("220000").rgb)
            })
            .map(|d| d.points.iter().map(|p| p.0).collect())
            .expect("the line")
    };
    let between = crossing(CrossBetween::Between);
    close(
        &line_xs(&between),
        &[100.0, 300.0, 500.0, 700.0],
        "line between",
    );
    let middles: Vec<f64> = bars(&between).iter().map(|b| b.0 + b.1 / 2.0).collect();
    close(
        &middles,
        &[100.0, 300.0, 500.0, 700.0],
        "bar middles between",
    );

    let mid = crossing(CrossBetween::MidCat);
    let third = 800.0 / 3.0;
    close(
        &line_xs(&mid),
        &[0.0, third, 2.0 * third, 800.0],
        "line on the ticks",
    );
    let bar = third / 2.5;
    let (from, _, shown, _) = cut_box(series_box((0.0, 0.0, 800.0, 400.0)));
    let want = [
        (from, bar / 2.0 - from),
        (third - bar / 2.0, bar),
        (2.0 * third - bar / 2.0, bar),
        (800.0 - bar / 2.0, from + shown - 800.0 + bar / 2.0),
    ];
    close(
        &bars(&mid)
            .iter()
            .flat_map(|b| [b.0, b.1])
            .collect::<Vec<_>>(),
        &want.iter().flat_map(|b| [b.0, b.1]).collect::<Vec<_>>(),
        "bars on the ticks, cut at the plot",
    );
}

/// A combination chart over categories A to D: `kinds` give each series' type and pair of
/// axes.
fn combo_of<'a>(kinds: &[(ChartType, AxisGroup, Vec<f64>)]) -> ChartData<'a> {
    let shown = || {
        Some(ChartAxis {
            delete: Some(false),
            ..ChartAxis::default()
        })
    };
    ChartData {
        chart_type: kinds[0].0,
        is_combo: true,
        categories: ["A", "B", "C", "D"].map(str::to_owned).to_vec(),
        series: kinds
            .iter()
            .map(|(kind, axis, values)| {
                let mut s = stated_in(series(values, "110000"), *kind);
                s.sub_chart_type = Some(*kind);
                s.axis_group = Some(*axis);
                s
            })
            .collect(),
        value_axis: shown(),
        secondary_value_axis: shown(),
        category_axis: shown(),
        ..ChartData::default()
    }
}

fn drawn(chart: &ChartData<'_>) -> Vec<Item> {
    Rig::default().with_fonts(chart, |c| {
        let layout = chart_layout(c, 1000.0, 500.0).expect("a layout");
        combo_chart(
            &c.with_names(layout.names.as_ref()),
            (100.0, 50.0, 800.0, 400.0),
            (1000.0, 500.0),
            SecondAxisPlace::default(),
        )
        .expect("a combo")
    })
}

/// `chart-combo.pptx` slide 5: a stacked column sums its series, so the first axis runs to
/// the stack's top (0 to 10 over stacks of 5, 9, 5 and 9) and not to the tallest series'
/// (6), and the line's own axis stands on the right.
#[test]
fn a_stacked_group_sets_its_axis_by_its_stacks() {
    let mut chart = combo_of(&[
        (ChartType::Bar, AxisGroup::Primary, vec![3.0, 5.0, 2.0, 4.0]),
        (ChartType::Bar, AxisGroup::Primary, vec![2.0, 4.0, 3.0, 5.0]),
        (
            ChartType::Line,
            AxisGroup::Secondary,
            vec![200.0, 400.0, 300.0, 500.0],
        ),
    ]);
    chart.sub_charts = vec![
        ChartSubChart {
            grouping: Some(ChartGrouping::Stacked),
            ..ChartSubChart::of(ChartType::Bar, AxisGroup::Primary)
        },
        ChartSubChart {
            grouping: Some(ChartGrouping::Standard),
            ..ChartSubChart::of(ChartType::Line, AxisGroup::Secondary)
        },
    ];
    let items = drawn(&chart);
    assert!(!runs_of(&items, "10").is_empty());
    assert!(!runs_of(&items, "600").is_empty());
}

/// `chart-combo.pptx` slides 4 and 7: an area sub-chart is an area, not a line, and lies
/// under the columns and the lines whichever is listed first.
#[test]
fn an_area_is_filled_and_lies_under_the_lines_and_columns() {
    let chart = combo_of(&[
        (
            ChartType::Line,
            AxisGroup::Primary,
            vec![2.0, 4.0, 3.0, 5.0],
        ),
        (ChartType::Bar, AxisGroup::Primary, vec![3.0, 5.0, 2.0, 4.0]),
        (
            ChartType::Area,
            AxisGroup::Secondary,
            vec![20.0, 40.0, 30.0, 50.0],
        ),
    ]);
    let all = paths(&drawn(&chart));
    let red = colour("110000").rgb;
    let area = all
        .iter()
        .position(|d| d.fill.is_some_and(|f| f.rgb == red) && d.points.len() > 5)
        .expect("an area");
    let column = all
        .iter()
        .position(|d| d.fill.is_some_and(|f| f.rgb == red) && d.points.len() <= 5)
        .expect("a column");
    let line = all
        .iter()
        .position(|d| d.fill.is_none() && d.stroke.is_some_and(|(c, _)| c.rgb == red))
        .expect("a line");
    assert!(area < column && column < line, "{area} {column} {line}");
}

/// `chart-combo.pptx` slide 8: a scatter on the second pair whose X axis is deleted stands
/// on the first pair's category axis, which holds a slot for each whole number up to the
/// scatter's largest X, the columns and the markers in the middle of their slots.
#[test]
fn a_scatter_with_no_x_axis_of_its_own_stretches_the_category_axis() {
    let mut chart = combo_of(&[
        (ChartType::Bar, AxisGroup::Primary, vec![3.0, 5.0, 2.0, 4.0]),
        (
            ChartType::Scatter,
            AxisGroup::Secondary,
            vec![20.0, 40.0, 30.0, 50.0],
        ),
    ]);
    chart.series[1].x_values = Some(vec![10.0, 35.0, 60.0, 85.0]);
    let columns = |items: &[Item]| -> Vec<(f64, f64)> {
        fills(items)
            .iter()
            .filter(|d| hex(d) == "110000" && d.bounds.height > 10.0)
            .map(|d| (d.bounds.x, d.bounds.width))
            .collect()
    };
    let alone = columns(&drawn(&chart));
    chart.secondary_category_axis = Some(ChartAxis {
        delete: Some(true),
        ..ChartAxis::default()
    });
    let items = drawn(&chart);
    let shared = columns(&items);
    assert_eq!(alone.len(), shared.len());
    let widest = |c: &[(f64, f64)]| c.iter().map(|b| b.1).fold(0.0_f64, f64::max);
    assert!(
        widest(&shared) * 10.0 < widest(&alone),
        "{} {}",
        widest(&shared),
        widest(&alone)
    );
    // The first column stands inside its slot, off the value axis line.
    let axis_x = segments(&items)
        .iter()
        .filter(|l| l.0 == l.2)
        .map(|l| l.0)
        .fold(f64::MAX, f64::min);
    assert!(shared[0].0 > axis_x + 0.4, "{shared:?} {axis_x}");
}

/// `chart-combo.pptx` slide 3: the second pair's category axis, drawn, has labels of its own
/// under the first one's.
#[test]
fn a_drawn_second_category_axis_labels_the_categories_again() {
    let mut chart = combo_of(&[
        (ChartType::Bar, AxisGroup::Primary, vec![3.0, 5.0, 2.0, 4.0]),
        (
            ChartType::Line,
            AxisGroup::Secondary,
            vec![20.0, 40.0, 30.0, 50.0],
        ),
    ]);
    assert_eq!(runs_of(&drawn(&chart), "A").len(), 1);
    chart.secondary_category_axis = Some(ChartAxis {
        delete: Some(true),
        ..ChartAxis::default()
    });
    assert_eq!(runs_of(&drawn(&chart), "A").len(), 1);
    chart.secondary_category_axis = Some(ChartAxis {
        delete: Some(false),
        ..ChartAxis::default()
    });
    assert_eq!(runs_of(&drawn(&chart), "A").len(), 2);
}

/// Where the series of the second pair name categories of their own, its axis is labelled with those.
#[test]
fn a_second_pair_is_labelled_with_the_categories_of_its_own_series() {
    let mut chart = combo_of(&[
        (ChartType::Bar, AxisGroup::Primary, vec![3.0, 5.0, 2.0, 4.0]),
        (
            ChartType::Line,
            AxisGroup::Secondary,
            vec![20.0, 40.0, 30.0, 50.0],
        ),
    ]);
    chart.second_categories = Some(SecondCategories {
        labels: ["P", "Q", "R", "S"].map(str::to_owned).to_vec(),
        numbers: None,
    });
    let whole = |chart: &ChartData<'_>| Rig::default().draw_text(chart, 1000.0, 500.0);
    assert_eq!(runs_of(&whole(&chart), "P").len(), 0);
    chart.secondary_category_axis = Some(ChartAxis {
        delete: Some(false),
        ..ChartAxis::default()
    });
    let items = whole(&chart);
    assert_eq!(runs_of(&items, "A").len(), 1);
    assert_eq!(runs_of(&items, "P").len(), 1);
}

/// Columns on axes 1 and 2 (0 to 40) and a line on the second pair (0 to 80), the category
/// axis crossing at 10 on the value axis `crossed` names, drawn in an 800 x 400 px plot.
fn crossed_on(crossed: i64) -> Vec<Item> {
    let black = line(
        r#"<a:ln xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" w="12700"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#,
    );
    let kind = |values: &[f64], chart_type: ChartType, axis: AxisGroup, hex: &str| {
        let mut s = series(values, hex);
        s.sub_chart_type = Some(chart_type);
        s.axis_group = Some(axis);
        s
    };
    let chart = ChartData {
        chart_type: ChartType::Bar,
        is_combo: true,
        categories: ["C0", "C1"].map(str::to_owned).to_vec(),
        series: vec![
            kind(&[18.0, 30.0], ChartType::Bar, AxisGroup::Primary, "110000"),
            kind(
                &[60.0, 20.0],
                ChartType::Line,
                AxisGroup::Secondary,
                "220000",
            ),
        ],
        category_axis: Some(ChartAxis {
            id: Some(1),
            crossed: Some(crossed),
            crosses_at: Some(10.0),
            delete: Some(false),
            line: Some(&black),
            ..ChartAxis::default()
        }),
        value_axis: Some(ChartAxis {
            id: Some(2),
            crossed: Some(1),
            delete: Some(false),
            min: Some(0.0),
            max: Some(40.0),
            ..ChartAxis::default()
        }),
        secondary_value_axis: Some(ChartAxis {
            id: Some(4),
            crossed: Some(3),
            delete: Some(false),
            min: Some(0.0),
            max: Some(80.0),
            ..ChartAxis::default()
        }),
        ..ChartData::default()
    };
    Rig::default().with(&chart, |c| {
        combo_chart(
            c,
            (0.0, 0.0, 800.0, 400.0),
            (800.0, 400.0),
            SecondAxisPlace::default(),
        )
        .expect("a combo")
    })
}

/// PowerPoint 16.114 for Mac stood a category axis crossing at 10 at 10 on the 0 to 80 value
/// axis its `c:crossAx` named, while the columns grew from 10 on their own 0 to 40 axis
/// (`testing/powerpoint-probes/unprobed-rows`, `charts` slides 1 and 2).
#[test]
fn a_category_axis_crosses_the_value_axis_its_cross_axis_names() {
    let axis_line = |items: &[Item]| -> Vec<f64> {
        segments(items)
            .into_iter()
            .filter(|s| near(s.1, s.3, 1e-6) && near((s.2 - s.0).abs(), 800.0, 0.5))
            .map(|s| s.1)
            .collect()
    };
    let column_base = |items: &[Item]| -> Vec<f64> {
        fills(items)
            .iter()
            .filter(|d| hex(d) == "110000")
            .map(|d| d.bounds.y + d.bounds.height)
            .collect()
    };
    let own = crossed_on(2);
    close(&axis_line(&own), &[300.0], "on its own pair's axis");
    let other = crossed_on(4);
    close(&axis_line(&other), &[350.0], "on the second pair's axis");
    assert_eq!(
        column_base(&own),
        column_base(&other),
        "the columns keep their base"
    );
}
