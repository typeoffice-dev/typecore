//! SlideGlance 1's layout tests: each figure is what PowerPoint 16.113 for Mac drew for the
//! same chart (the probe document's plot area, legend and title fills read back from its PDF),
//! the text measured by the heuristic measurer SlideGlance 1 measured with.

use std::sync::LazyLock;

use typecore_color::{ResolvedColor, Rgb};
use typecore_model::chart::{
    AxisGroup, BarDirection, ChartAxis, ChartCategoryLabel, ChartData, ChartDataTable, ChartLegend,
    ChartSeries, ChartType, LegendPosition,
};
use typecore_model::schema::c;

use super::{ChartLayout, chart_layout};
use crate::chart::rig::{Rig, category_source, typed};
use crate::chart::scale::Rect;

/// Text is measured here by ratio, so a box may differ by a few px.
const TOLERANCE: f64 = 4.0;

/// What the series of the probe document name their categories by.
static QUARTERS: LazyLock<c::AxDataSource> =
    LazyLock::new(|| category_source(&["Q1", "Q2", "Q3", "Q4"]));

fn series<'a>(name: &str, values: Vec<f64>) -> ChartSeries<'a> {
    ChartSeries {
        name: Some(name.to_owned()),
        values,
        across: Some(&*QUARTERS),
        color: ResolvedColor::opaque(Rgb::new(0x44, 0x72, 0xC4)),
        smooth: Some(false),
        // The probe document states each series' colour; a pie's series states none, so its
        // slices vary.
        color_stated: false,
        ..ChartSeries::default()
    }
}

fn axis<'a>(title: Option<&str>, shown: bool) -> ChartAxis<'a> {
    ChartAxis {
        title: title.map(str::to_owned),
        title_rich: title.and_then(typed),
        delete: Some(!shown),
        ..ChartAxis::default()
    }
}

/// Three series over four quarters, as the probe document states them.
fn probe<'a>(
    kind: ChartType,
    legend: Option<LegendPosition>,
    title: bool,
    axis_titles: bool,
    shown: bool,
) -> ChartData<'a> {
    let pie = kind == ChartType::Pie;
    let all = vec![
        series("North", vec![18.0, 24.0, 21.0, 30.0]),
        series("South", vec![12.0, 9.0, 15.0, 11.0]),
        series("East", vec![6.0, 8.0, 5.0, 9.0]),
    ];
    ChartData {
        chart_type: kind,
        series: if pie { all[..1].to_vec() } else { all },
        categories: ["Q1", "Q2", "Q3", "Q4"].map(str::to_owned).to_vec(),
        vary_colors: Some(pie),
        title: title.then(|| "Chart Title Here".to_owned()),
        title_rich: title.then_some("Chart Title Here").and_then(typed),
        legend: legend.map(|position| ChartLegend {
            position,
            overlay: Some(false),
            ..ChartLegend::default()
        }),
        category_axis: (!pie).then(|| axis(axis_titles.then_some("Quarter"), shown)),
        value_axis: (!pie).then(|| axis(axis_titles.then_some("Sales"), shown)),
        ..ChartData::default()
    }
}

fn close(got: Rect, want: [f64; 4], what: &str) {
    let got_v = [got.x, got.y, got.w, got.h];
    for (g, w) in got_v.iter().zip(want) {
        assert!(
            (g - w).abs() <= TOLERANCE,
            "{what}: got {got_v:?}, PowerPoint drew {want:?}"
        );
    }
}

fn in_frame(c: &ChartData<'_>, w: f64, h: f64) -> ChartLayout {
    Rig::default().with(c, |chart| chart_layout(chart, w, h).expect("a layout"))
}

fn at(c: &ChartData<'_>) -> ChartLayout {
    in_frame(c, 960.0, 540.0)
}

/// `chart-combo.pptx` slides 3, 11, 13, 17 and 36: what a drawn second category axis, outer
/// category levels and a data table take from the plot's height under 10 pt labels.
#[test]
fn rows_under_the_plot_take_their_room_from_its_height() {
    let plain = probe(ChartType::Bar, None, false, false, true);
    let base = at(&plain).plot;
    let mut second = plain.clone();
    second.is_combo = true;
    second.series[2].sub_chart_type = Some(ChartType::Line);
    second.series[2].axis_group = Some(AxisGroup::Secondary);
    second.secondary_value_axis = Some(axis(None, true));
    second.secondary_category_axis = Some(axis(None, true));
    let shrink = base.h - at(&second).plot.h;
    assert!(
        (shrink - 26.0).abs() < 1.5,
        "second category axis: {shrink}"
    );

    let label = |idx, text: &str| ChartCategoryLabel {
        idx,
        label: text.to_owned(),
    };
    let mut levels = plain.clone();
    levels.category_levels = vec![vec![label(0, "H1"), label(2, "H2")]];
    let shrink = base.h - at(&levels).plot.h;
    assert!((shrink - 25.3).abs() < 1.5, "one outer level: {shrink}");
    if let Some(a) = levels.category_axis.as_mut() {
        a.no_multi_level_labels = Some(true);
    }
    let shrink = base.h - at(&levels).plot.h;
    assert!((shrink - 15.0).abs() < 1.5, "flattened level: {shrink}");

    let mut table = plain.clone();
    table.data_table = Some(ChartDataTable {
        show_legend_keys: Some(true),
        ..ChartDataTable::default()
    });
    let with_table = at(&table).plot;
    // Header and three series rows of 20.7 px, ending 7.35 px above the frame's foot.
    let foot = with_table.y + with_table.h + 4.0 * 20.7;
    assert!((foot - (540.0 - 7.35)).abs() < 1.5, "table foot: {foot}");
    // And the plot starts where the key column ends.
    assert!(
        with_table.x > base.x + 8.0,
        "{} vs {}",
        with_table.x,
        base.x
    );
}

/// `chart-look.pptx` slides 5 and 6, a 1184 x 624 px chart: an X axis stating `crossesAt 50`
/// over a 0 to 10 Y axis stood at the top with its labels inside the plot and the plot ran
/// to the bottom inset; a Y axis stating `crossesAt 5` over a 0 to 100 X axis left no band
/// at the left and the plot began 3.3 px (half the label `0`) past the inset. An axis
/// stating `crossesAt 0` stays on the low edge and keeps its band.
#[test]
fn a_scatter_axis_crossing_inside_the_plot_leaves_no_label_band() {
    let scatter = |x_cross: Option<f64>, y_cross: Option<f64>| {
        let mut s = series("S", vec![2.0, 3.5, 4.0, 6.5, 7.0, 9.0]);
        s.x_values = Some(vec![10.0, 30.0, 45.0, 60.0, 80.0, 95.0]);
        ChartData {
            chart_type: ChartType::Scatter,
            series: vec![s],
            category_axis: Some(ChartAxis {
                min: Some(0.0),
                max: Some(100.0),
                crosses_at: x_cross,
                ..axis(None, true)
            }),
            value_axis: Some(ChartAxis {
                min: Some(0.0),
                max: Some(10.0),
                crosses_at: y_cross,
                ..axis(None, true)
            }),
            ..ChartData::default()
        }
    };
    let plot = |c: &ChartData<'_>| in_frame(c, 1184.0, 624.0).plot;
    let plain = plot(&scatter(None, None));
    assert!(
        plain.x > 30.0 && plain.y + plain.h < 624.0 - 30.0,
        "{plain:?}"
    );
    let top = plot(&scatter(Some(50.0), None));
    assert!(
        (top.y - 14.7).abs() < 1.0 && (top.y + top.h - (624.0 - 14.7)).abs() < 1.0,
        "{top:?}"
    );
    assert!((top.x - plain.x).abs() < 1.0, "{top:?} vs {plain:?}");
    let inside = plot(&scatter(None, Some(5.0)));
    assert!((inside.x - 18.0).abs() < 1.0, "{inside:?}");
    assert!((inside.y + inside.h - plain.y - plain.h).abs() < 1.0);
    let low = plot(&scatter(Some(0.0), Some(0.0)));
    assert!(
        (low.x - plain.x).abs() < 0.01 && (low.h - plain.h).abs() < 0.01,
        "{low:?}"
    );
}

/// `chart-look.pptx` slide 3: a category axis crossing at 10 over 0 to 30 stood inside the
/// plot with its labels, and the plot ran to the bottom inset where an axis on the low edge
/// keeps a label band.
#[test]
fn a_category_axis_inside_the_plot_leaves_no_label_band_below_it() {
    let mut c = probe(ChartType::Bar, None, false, false, true);
    c.bar_direction = Some(BarDirection::Col);
    let on_edge = at(&c).plot;
    assert!(on_edge.y + on_edge.h < 540.0 - 30.0, "{on_edge:?}");
    let mut crossing = c.clone();
    crossing.value_axis = Some(ChartAxis {
        min: Some(0.0),
        max: Some(30.0),
        ..axis(None, true)
    });
    crossing.category_axis = Some(ChartAxis {
        crosses_at: Some(10.0),
        ..axis(None, true)
    });
    let inside = at(&crossing).plot;
    assert!(
        (inside.y + inside.h - (540.0 - 14.7)).abs() < 1.0,
        "{inside:?}"
    );
    if let Some(a) = crossing.category_axis.as_mut() {
        a.crosses_at = Some(0.0);
    }
    assert!((at(&crossing).plot.h - on_edge.h).abs() < 1.0);
}

/// `chart-cross.pptx` slide 14: a horizontal bar chart whose category axis crosses at 10
/// over 0 to 30 has no label band at the left, and its plot begins at the inset plus half
/// the first value label.
#[test]
fn a_bar_chart_with_its_category_axis_inside_starts_at_the_inset() {
    let mut c = probe(ChartType::Bar, None, false, false, true);
    c.bar_direction = Some(BarDirection::Bar);
    let on_edge = at(&c).plot;
    c.value_axis = Some(ChartAxis {
        min: Some(0.0),
        max: Some(30.0),
        ..axis(None, true)
    });
    c.category_axis = Some(ChartAxis {
        crosses_at: Some(10.0),
        ..axis(None, true)
    });
    let inside = at(&c).plot;
    assert!(on_edge.x > 25.0, "{on_edge:?}");
    assert!(inside.x > 14.7 && inside.x < 14.7 + 8.0, "{inside:?}");
}

#[test]
fn a_plot_with_deleted_axes_takes_its_titles_and_the_legend_out_of_the_frame() {
    let l = at(&probe(
        ChartType::Bar,
        Some(LegendPosition::R),
        true,
        true,
        false,
    ));
    close(l.plot, [46.2, 54.2, 836.7, 439.5], "plot");
    close(
        l.legend.expect("a legend").area,
        [897.6, 253.6, 54.4, 72.3],
        "legend",
    );
    close(
        l.title.expect("a title"),
        [391.3, 8.0, 177.4, 31.6],
        "title",
    );
    close(
        l.left_title.expect("a title"),
        [14.7, 240.0, 31.6, 68.0],
        "value axis title",
    );
    close(
        l.bottom_title.expect("a title"),
        [419.9, 493.8, 89.4, 31.6],
        "category axis title",
    );
}

#[test]
fn nothing_but_the_plot_leaves_an_eleven_point_inset() {
    close(
        at(&probe(ChartType::Bar, None, false, false, false)).plot,
        [14.7, 14.7, 930.7, 510.7],
        "plot",
    );
}

#[test]
fn shown_axes_make_room_for_their_labels() {
    close(
        at(&probe(ChartType::Bar, None, false, false, true)).plot,
        [34.6, 14.8, 910.8, 491.8],
        "plot",
    );
    let l = at(&probe(
        ChartType::Bar,
        Some(LegendPosition::B),
        true,
        true,
        true,
    ));
    close(l.plot, [74.1, 54.4, 871.2, 380.5], "plot");
    close(
        l.legend.expect("a legend").area,
        [402.0, 507.9, 155.9, 24.1],
        "legend",
    );
    close(
        l.bottom_title.expect("a title"),
        [465.1, 461.6, 89.4, 31.6],
        "category axis title",
    );
}

#[test]
fn a_horizontal_bar_chart_gives_up_half_its_last_value_label() {
    let mut c = probe(ChartType::Bar, None, false, true, true);
    c.bar_direction = Some(BarDirection::Bar);
    close(at(&c).plot, [76.3, 14.7, 862.2, 452.4], "plot");
}

#[test]
fn each_legend_position_takes_its_own_side() {
    for (position, plot, legend) in [
        (
            LegendPosition::L,
            [77.1, 54.2, 868.3, 471.1],
            [8.0, 253.6, 54.4, 72.3],
        ),
        (
            LegendPosition::T,
            [14.7, 86.4, 930.7, 439.0],
            [402.0, 47.6, 155.9, 24.1],
        ),
        (
            LegendPosition::Tr,
            [14.7, 126.6, 868.3, 390.8],
            [897.6, 47.6, 54.4, 72.3],
        ),
    ] {
        let l = at(&probe(ChartType::Bar, Some(position), true, false, false));
        close(l.plot, plot, &format!("{position:?} plot"));
        close(
            l.legend.expect("a legend").area,
            legend,
            &format!("{position:?} legend"),
        );
    }
}

#[test]
fn a_line_legend_is_wider_by_its_longer_keys() {
    close(
        at(&probe(
            ChartType::Line,
            Some(LegendPosition::R),
            false,
            false,
            false,
        ))
        .legend
        .expect("a legend")
        .area,
        [880.2, 233.8, 71.8, 72.3],
        "legend",
    );
    close(
        at(&probe(
            ChartType::Line,
            Some(LegendPosition::B),
            false,
            false,
            false,
        ))
        .legend
        .expect("a legend")
        .area,
        [370.8, 507.9, 218.4, 24.1],
        "legend",
    );
}

#[test]
fn a_pie_draws_in_the_largest_centred_square() {
    let l = at(&probe(
        ChartType::Pie,
        Some(LegendPosition::R),
        false,
        false,
        false,
    ));
    close(l.plot, [201.5, 14.7, 510.7, 510.7], "plot");
    close(
        l.legend.expect("a legend").area,
        [913.6, 221.8, 38.4, 96.4],
        "legend",
    );
    close(
        at(&probe(
            ChartType::Pie,
            Some(LegendPosition::Tr),
            false,
            false,
            false,
        ))
        .plot,
        [253.7, 111.1, 406.2, 406.2],
        "tr plot",
    );
}

mod crossed;
mod crossed_inside;
mod letters;
mod manual;
mod names;
mod probe;
mod right;
mod seats;
mod second;
mod turned;
mod turned_names;
mod under;
