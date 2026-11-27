//! Manual layouts: a plot, a legend and a title placed by `c:manualLayout` in edge and factor
//! mode, overlays, and the room a manual plot leaves its labels.

use typecore_model::chart::{
    AxisCrosses, AxisGroup, BarDirection, ChartAxis, ChartData, ChartType, CrossBetween,
    LayoutMode, LayoutTarget, LegendPosition, ManualLayout,
};

use crate::chart::common::pt_px;
use crate::chart::layout::legend::manual_legend_places;
use crate::chart::layout::sides::axis_sides;
use crate::chart::layout_metrics::{LEGEND_ROW_LINE, LEGEND_ROW_PAD};
use crate::chart::rig::{Rig, sized};
use crate::chart::scale::Rect;

use super::{at, axis, close, in_frame, probe, series};

fn edge_layout(target: Option<LayoutTarget>) -> ManualLayout {
    let edge = Some(LayoutMode::Edge);
    ManualLayout {
        target,
        x: Some(0.1),
        y: Some(0.2),
        width: Some(0.6),
        height: Some(0.5),
        x_mode: edge,
        y_mode: edge,
        width_mode: edge,
        height_mode: edge,
    }
}

#[test]
fn a_legend_stating_no_overlay_lies_over_the_plot() {
    let mut c = probe(ChartType::Bar, Some(LegendPosition::B), true, true, false);
    if let Some(legend) = c.legend.as_mut() {
        legend.overlay = None;
    }
    let l = at(&c);
    close(l.plot, [46.2, 54.2, 899.1, 439.5], "plot");
    close(
        l.legend.expect("a legend"),
        [402.0, 507.9, 155.9, 24.1],
        "legend",
    );
    if let Some(legend) = c.legend.as_mut() {
        legend.overlay = Some(true);
    }
    close(at(&c).plot, [46.2, 54.2, 899.1, 439.5], "overlay plot");
}

#[test]
fn a_manual_plot_layout_bounds_the_labels_unless_it_targets_the_inner_plot() {
    let mut c = probe(ChartType::Bar, Some(LegendPosition::R), true, true, true);
    c.plot_area_layout = Some(edge_layout(Some(LayoutTarget::Inner)));
    close(at(&c).plot, [96.0, 108.0, 480.0, 162.0], "inner");
    for target in [Some(LayoutTarget::Outer), None] {
        c.plot_area_layout = Some(edge_layout(target));
        let l = at(&c);
        close(l.plot, [123.9, 116.1, 452.1, 127.1], &format!("{target:?}"));
        close(
            l.left_title.expect("a title"),
            [64.4, 145.7, 31.6, 68.0],
            "axis title outside it",
        );
    }
}

/// A layout whose position is in edge mode and whose size is a factor, as the second probe
/// stated them.
fn fractions(target: Option<LayoutTarget>, x: f64, y: f64, w: f64, h: f64) -> ManualLayout {
    ManualLayout {
        target,
        x: Some(x),
        y: Some(y),
        width: Some(w),
        height: Some(h),
        x_mode: Some(LayoutMode::Edge),
        y_mode: Some(LayoutMode::Edge),
        ..ManualLayout::default()
    }
}

/// A plot area in `factor` mode, every value a fraction of the 960 x 540 px frame.
fn factor(target: LayoutTarget, x: f64, y: f64, w: f64, h: f64) -> ManualLayout {
    ManualLayout {
        target: Some(target),
        x: Some(x),
        y: Some(y),
        width: Some(w),
        height: Some(h),
        ..ManualLayout::default()
    }
}

/// PowerPoint for Mac 16.113 on a titled column chart with a right legend: a `factor` plot
/// of 0.6 x 0.5 starts centred in the room the title and legend leave and `x`, `y` move it
/// from there; a plot too wide to centre keeps its labels in the frame, and one pushed down
/// stops with its labels at the frame's foot.
#[test]
fn a_factor_plot_layout_centres_its_box_then_offsets_it() {
    let placed = |target, x, y, w, h, legend| {
        let mut c = probe(ChartType::Bar, legend, true, false, true);
        c.plot_area_layout = Some(factor(target, x, y, w, h));
        at(&c).plot
    };
    let r = Some(LegendPosition::R);
    let inner = LayoutTarget::Inner;
    close(
        placed(inner, 0.0, 0.0, 0.6, 0.5, r),
        [159.6, 154.8, 576.0, 270.0],
        "centred",
    );
    close(
        placed(inner, 0.1, 0.05, 0.6, 0.5, r),
        [255.6, 181.8, 576.0, 270.0],
        "moved",
    );
    close(
        placed(inner, 0.0, 0.0, 0.6, 0.5, None),
        [192.0, 154.8, 576.0, 270.0],
        "no legend",
    );
    close(
        placed(LayoutTarget::Outer, 0.0, 0.0, 0.6, 0.5, r),
        [188.8, 162.4, 546.8, 237.1],
        "outer",
    );
    close(
        placed(inner, 0.0, 0.0, 0.9, 0.8, r),
        [29.2, 73.8, 864.0, 432.0],
        "wide",
    );
    close(
        placed(inner, 0.1, 0.2, 0.6, 0.5, r),
        [255.6, 244.7, 576.0, 270.0],
        "low",
    );
}

/// PowerPoint 16.113 for Mac: an untitled outer layout keeps the label-title gap beside its
/// labels.
#[test]
fn an_untitled_outer_plot_keeps_the_label_title_gap() {
    let mut c = probe(ChartType::Bar, Some(LegendPosition::R), true, false, true);
    c.plot_area_layout = Some(fractions(Some(LayoutTarget::Inner), 0.1, 0.2, 0.6, 0.5));
    close(at(&c).plot, [96.0, 108.0, 576.0, 270.0], "inner");
    c.plot_area_layout = Some(fractions(Some(LayoutTarget::Outer), 0.1, 0.2, 0.6, 0.5));
    close(at(&c).plot, [125.2, 115.6, 546.8, 237.1], "outer");
}

/// PowerPoint 16.113 for Mac: a title stating `c:overlay val="1"` left the plot and the
/// legend where no title left them.
#[test]
fn an_overlaid_title_takes_no_room() {
    let mut c = probe(ChartType::Bar, Some(LegendPosition::R), true, false, true);
    let titled = at(&c);
    c.title_overlay = Some(true);
    let overlaid = at(&c);
    let untitled = at(&probe(
        ChartType::Bar,
        Some(LegendPosition::R),
        false,
        false,
        true,
    ));
    close(
        overlaid.plot,
        [
            untitled.plot.x,
            untitled.plot.y,
            untitled.plot.w,
            untitled.plot.h,
        ],
        "plot",
    );
    assert!(titled.plot.y > overlaid.plot.y + 20.0);
    assert!(overlaid.title.is_some());
}

/// PowerPoint 16.113 for Mac ended the plot of a column-and-line chart at 802.2 px with
/// secondary labels up to 1600000 and at 843.2 px with labels up to 35: five more digits
/// take roughly five digits' room more.
#[test]
fn a_secondary_axis_keeps_room_for_its_own_labels() {
    let with = |top: f64| {
        let mut c = probe(ChartType::Bar, None, false, false, true);
        c.is_combo = true;
        c.series.truncate(2);
        c.series[1].axis_group = Some(AxisGroup::Secondary);
        c.series[1].values = vec![12.0 * top, 9.0 * top, 15.0 * top, 11.0 * top];
        c.secondary_value_axis = Some(axis(None, true));
        at(&c).plot
    };
    let small = with(1.0);
    let large = with(100_000.0);
    let lost = (small.x + small.w) - (large.x + large.w);
    assert!((25.0..50.0).contains(&lost), "{lost}");
}

/// PowerPoint 16.113 for Mac: three entries in a 240 x 162 px box ran in one row, the slack
/// split into four equal gaps, the row centred down the box; in a 96 x 324 px box they
/// stacked, each centred in a third of its height.
#[test]
fn a_sized_legend_box_spreads_its_entries() {
    let mut c = probe(ChartType::Bar, Some(LegendPosition::R), false, false, true);
    if let Some(legend) = c.legend.as_mut() {
        legend.layout = Some(fractions(None, 0.7, 0.1, 0.25, 0.3));
    }
    let places = |c: &ChartData<'_>, r: Rect| {
        Rig::default().with(c, |chart| manual_legend_places(chart, r).expect("places"))
    };
    let wide = Rect::new(672.0, 54.0, 240.0, 162.0);
    let row = places(&c, wide).expect("a sized box");
    assert!((row[0].1 - row[2].1).abs() < 1e-9, "{row:?}");
    let pitch = row[1].0 - row[0].0;
    assert!((row[2].0 - row[1].0 - pitch).abs() < 1e-9, "{row:?}");
    // PowerPoint's pitch was 74.5 px.
    assert!((pitch - 74.5).abs() < 4.0, "{pitch}");
    assert!(
        (row[0].1 + f64::midpoint(LEGEND_ROW_LINE * pt_px(10.0), LEGEND_ROW_PAD) - 135.0).abs()
            < 1e-6
    );
    let tall = Rect::new(816.0, 54.0, 96.0, 324.0);
    let column = places(&c, tall).expect("a sized box");
    assert!((column[0].0 - column[2].0).abs() < 1e-9, "{column:?}");
    assert!(
        (column[1].1 - column[0].1 - 108.0).abs() < 1e-6,
        "{column:?}"
    );
    if let Some(legend) = c.legend.as_mut() {
        legend.layout = None;
    }
    assert!(places(&c, wide).is_none());
}

/// A chart of one series over `categories` in the 864 x 468 pt frame the midCat probe document
/// drew (1152 x 624 px), its value axis crossing `cross`.
fn edge_probe(kind: ChartType, categories: &[&str], cross: Option<CrossBetween>) -> Rect {
    let c = ChartData {
        chart_type: kind,
        series: vec![series("S0", vec![10.0; categories.len()])],
        categories: categories.iter().map(|c| (*c).to_owned()).collect(),
        category_axis: Some(axis(None, true)),
        value_axis: Some(ChartAxis {
            cross_between: cross,
            max: Some(50.0),
            min: Some(0.0),
            ..axis(None, true)
        }),
        ..ChartData::default()
    };
    in_frame(&c, 1152.0, 624.0).plot
}

/// Within 1.5 px of what PowerPoint drew, `drew_pt` points from the frame's left.
fn edge(got: f64, drew_pt: f64, what: &str) {
    let drew = drew_pt * 4.0 / 3.0;
    assert!(
        (got - drew).abs() <= 1.5,
        "{what}: got {got}, PowerPoint drew {drew}"
    );
}

/// PowerPoint's plot edges, read from the probe document's axis lines: categories on the ticks
/// leave room for half the end labels.
#[test]
fn categories_on_the_ticks_leave_room_for_half_the_end_labels() {
    let short = ["C0", "C1", "C2", "C3"];
    let (between, mid) = (Some(CrossBetween::Between), Some(CrossBetween::MidCat));
    for kind in [ChartType::Bar, ChartType::Line, ChartType::Area] {
        let b = edge_probe(kind, &short, between);
        edge(b.x + b.w, 853.0, "between, right");
        let m = edge_probe(kind, &short, mid);
        edge(m.x + m.w, 847.80, "midCat C3, right");
        edge(m.x, 25.92, "midCat C0, left");
    }
    // An area states neither and sits on the ticks; a column and a line stating neither
    // sit between them.
    let area = edge_probe(ChartType::Area, &short, None);
    edge(area.x + area.w, 847.80, "an area stating no crossBetween");
    for kind in [ChartType::Bar, ChartType::Line] {
        let plain = edge_probe(kind, &short, None);
        edge(plain.x + plain.w, 853.0, "no crossBetween");
    }
    let long_last = edge_probe(ChartType::Bar, &["C0", "C1", "C2", "Last label here"], mid);
    edge(long_last.x + long_last.w, 823.46, "a long last label");
    let narrow = edge_probe(ChartType::Bar, &["C0", "C1", "C2", "i"], mid);
    edge(narrow.x + narrow.w, 851.85, "a narrow last label");
    let long_first = edge_probe(ChartType::Bar, &["First label here", "C1", "C2", "C3"], mid);
    edge(long_first.x, 41.23, "a long first label");
    let b = edge_probe(
        ChartType::Bar,
        &["C0", "C1", "C2", "Last label here"],
        between,
    );
    edge(b.x + b.w, 853.0, "a long last label between");
}

/// PowerPoint's plot bottom under category labels from 8 to 44 pt, read from the probe
/// document's axis line: 6.5 pt plus 1.855 times the size above the frame's 468 pt bottom,
/// under `midCat` and `between` alike.
#[test]
fn category_labels_take_a_band_that_grows_by_their_size() {
    for (size, drew) in [
        (8, 21.34),
        (10, 25.05),
        (14, 32.47),
        (18, 39.89),
        (32, 65.86),
        (44, 88.13),
    ] {
        for cross in [CrossBetween::MidCat, CrossBetween::Between] {
            let body = sized(size);
            let c = ChartData {
                chart_type: ChartType::Bar,
                series: vec![series("S0", vec![10.0; 4])],
                categories: ["C0", "C1", "C2", "C3"].map(str::to_owned).to_vec(),
                category_axis: Some(ChartAxis {
                    text_properties: Some(&body),
                    ..axis(None, true)
                }),
                value_axis: Some(ChartAxis {
                    cross_between: Some(cross),
                    max: Some(50.0),
                    min: Some(0.0),
                    ..axis(None, true)
                }),
                ..ChartData::default()
            };
            let plot = in_frame(&c, 1152.0, 624.0).plot;
            edge(plot.y + plot.h, 468.0 - drew, &format!("{size} pt labels"));
        }
    }
}

/// `chart-look.pptx` slides 1 and 4: a crossing at max puts the axis at the far end of the
/// one it crosses, and a reversed axis turns that end back.
#[test]
fn an_axis_crossing_at_max_stands_at_the_far_end() {
    let mut chart = ChartData {
        chart_type: ChartType::Bar,
        bar_direction: Some(BarDirection::Col),
        category_axis: Some(axis(None, true)),
        value_axis: Some(axis(None, true)),
        ..ChartData::default()
    };
    let plain = axis_sides(&chart);
    assert!(!plain.vertical_right && !plain.horizontal_top);
    if let Some(a) = chart.category_axis.as_mut() {
        a.reverse_order = Some(true);
    }
    assert!(axis_sides(&chart).vertical_right);
    if let Some(a) = chart.value_axis.as_mut() {
        a.crosses = Some(AxisCrosses::Max);
    }
    assert!(!axis_sides(&chart).vertical_right);
    if let Some(a) = chart.category_axis.as_mut() {
        a.reverse_order = None;
        a.crosses = Some(AxisCrosses::Max);
    }
    let sides = axis_sides(&chart);
    assert!(sides.horizontal_top && sides.vertical_right);
}
