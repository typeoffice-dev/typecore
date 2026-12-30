//! Series lines' width, dash and cap, where data labels stand and how their size and format
//! draw them, a trendline's legend entry, a filled point's border, and where the axes cross.

use typecore_color::Rgb;
use typecore_draw::{Item, LineCap};
use typecore_model::chart::{
    AxisCrosses, BarDirection, ChartAxis, ChartData, ChartDataLabels, ChartLegend,
    ChartLegendEntry, ChartTrendline, ChartType, NumberFormat, ScatterStyle,
};
use typecore_model::schema::a;

use super::marks::value_label;
use super::{named, shown_axis};
use crate::chart::common::legend::legend_entries;
use crate::chart::layout::chart_layout;
use crate::chart::rig::{Rig, chart_data, fills, line, near, paths, runs_of, sized, stroked};

const W: f64 = 960.0;
const H: f64 = 540.0;

/// The advance of the glyphs of the run saying `text`.
pub(super) fn run_width(items: &[Item], text: &str) -> f64 {
    fn walk(items: &[Item], text: &str) -> Option<f64> {
        items.iter().find_map(|item| match item {
            Item::Glyphs(run) if run.text() == text => {
                Some(run.glyphs().iter().map(|g| g.advance).sum())
            }
            Item::Group(g) => walk(&g.items, text),
            _ => None,
        })
    }
    walk(items, text).unwrap_or(0.0)
}

/// The advance of the glyphs of the last run saying `text`.
fn run_width_last(items: &[Item], text: &str) -> f64 {
    fn walk(items: &[Item], text: &str, last: &mut f64) {
        for item in items {
            match item {
                Item::Glyphs(run) if run.text() == text => {
                    *last = run.glyphs().iter().map(|g| g.advance).sum();
                }
                Item::Group(g) => walk(&g.items, text, last),
                _ => {}
            }
        }
    }
    let mut last = 0.0;
    walk(items, text, &mut last);
    last
}

/// PowerPoint for Mac 16.113 drew a line series with no width of its own 3 px (2.25 pt) wide
/// and one stating `w="38100"` (3 pt) 4 px wide, in line and scatter charts alike.
#[test]
fn a_series_line_draws_at_its_stated_width() {
    let three_pt =
        line(r#"<a:ln w="38100"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:ln>"#);
    for chart_type in [ChartType::Line, ChartType::Scatter] {
        let width = |stated: bool| {
            let mut c = chart_data(chart_type, vec![named("One", &[3.0, 5.0, 4.0], "FF0000")]);
            c.series[0].x_values = Some(vec![1.0, 2.0, 3.0]);
            c.scatter_style = Some(ScatterStyle::LineMarker);
            if stated {
                c.series[0].look.line = Some(&three_pt);
            }
            stroked(&Rig::default().draw(&c, W, H), "FF0000")
                .iter()
                .find(|d| d.fill.is_none())
                .and_then(|d| d.stroke.map(|s| s.1))
                .expect("the line")
        };
        assert!(near(width(false), 3.0, 1e-9), "{chart_type:?}");
        assert!(near(width(true), 4.0, 1e-9), "{chart_type:?}");
    }
}

/// `chart-layout.pptx` slide 7: a value label with no position stands 8.9 px over its
/// column, centred, and right of a line's point.
#[test]
fn default_value_labels_stand_where_powerpoint_puts_them() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[7.5], "FF0000")]);
    c.value_axis = Some(ChartAxis {
        min: Some(0.0),
        max: Some(10.0),
        ..shown_axis()
    });
    c.data_labels = Some(ChartDataLabels {
        show_value: Some(true),
        ..ChartDataLabels::default()
    });
    let plot = Rig::default().with(&c, |chart| {
        chart_layout(chart, W, H).expect("a layout").plot
    });
    let column = fills(&Rig::default().draw(&c, W, H))[0].bounds;
    assert!(
        near(column.y, plot.y + plot.h * 0.25, 0.33),
        "{column:?} in {plot:?}"
    );
    // The label stands over the column's top, centred on it: drawn with fonts, its run
    // straddles the column's middle and sits above its top.
    let items = Rig::default().draw_text(&c, W, H);
    // Laid out in DejaVu Sans the plot moves, so the column is read off the same drawing.
    let column = fills(&items)[0].bounds;
    // The value axis labels 7.5 too; the data label is drawn after it.
    let run = runs_of(&items, "7.5").last().cloned().expect("the label");
    let width = run_width_last(&items, "7.5");
    assert!(near(
        run.x + width / 2.0,
        column.x + column.width / 2.0,
        0.5
    ));
    assert!(
        run.y < column.y && column.y - run.y < 20.0,
        "{} over {}",
        run.y,
        column.y
    );
    c.chart_type = ChartType::Line;
    let items = Rig::default().draw_text(&c, W, H);
    let marker = fills(&items)[0].bounds;
    assert!(
        runs_of(&items, "7.5")
            .last()
            .is_some_and(|r| r.x > marker.x + marker.width / 2.0)
    );
}

/// PowerPoint drew the labels of a `c:dLbls` stating `a:defRPr sz="1400"` at 14 pt, whether
/// the `c:dLbls` sat on the chart or on the series.
#[test]
fn a_data_label_text_size_draws_the_labels() {
    let fourteen = sized(14);
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[7.0], "FF0000")]);
    c.data_labels = Some(ChartDataLabels {
        show_value: Some(true),
        text_properties: Some(&fourteen),
        ..ChartDataLabels::default()
    });
    // The value axis labels 7 too, after the data label.
    let size = |c: &ChartData<'_>| {
        runs_of(&Rig::default().draw_text(c, W, H), "7")
            .first()
            .map_or(0.0, |r| r.size)
    };
    assert!(near(size(&c), 18.67, 0.01));
    c.data_labels = Some(ChartDataLabels {
        show_value: Some(true),
        ..ChartDataLabels::default()
    });
    c.series[0].data_labels = Some(ChartDataLabels {
        text_properties: Some(&fourteen),
        ..ChartDataLabels::default()
    });
    assert!(near(size(&c), 18.67, 0.01));
}

/// General draws the value as it is; a format code draws it through the code.
#[test]
fn a_data_label_format_code_draws_the_value_through_it() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[0.125], "FF0000")]);
    c.data_labels = Some(ChartDataLabels {
        show_value: Some(true),
        ..ChartDataLabels::default()
    });
    assert_eq!(value_label(&c, "0.125"), 1);
    if let Some(labels) = c.data_labels.as_mut() {
        labels.number_format = Some(NumberFormat {
            format_code: "0.0%".to_owned(),
            source_linked: Some(false),
        });
    }
    assert_eq!(value_label(&c, "12.5%"), 1);
}

/// `chart-look.pptx` slides 7 and 8: a trendline has its own legend entry after the
/// series', named by its `c:name` or after its kind and series.
#[test]
fn a_trendline_has_its_own_legend_entry() {
    let mut s = named("Sales", &[2.0, 4.0, 5.0], "4472C4");
    s.trendlines = vec![ChartTrendline::default()];
    let mut c = chart_data(ChartType::Line, vec![s]);
    let labels = |c: &ChartData<'_>| -> Vec<String> {
        Rig::default().with(c, |chart| {
            legend_entries(chart)
                .expect("entries")
                .into_iter()
                .map(|e| e.label)
                .collect()
        })
    };
    assert_eq!(labels(&c), ["Sales", "Linear (Sales)"]);
    c.series[0].trendlines[0].name = Some("Least-squares fit".into());
    assert_eq!(labels(&c), ["Sales", "Least-squares fit"]);
    c.legend = Some(ChartLegend {
        entries: vec![ChartLegendEntry {
            idx: 1,
            delete: Some(true),
            ..ChartLegendEntry::default()
        }],
        ..ChartLegend::default()
    });
    assert_eq!(labels(&c), ["Sales"]);
}

/// `chart-look.pptx` slides 15 to 17: a series line's dash is a multiple of its width, its
/// unstated cap is round and `flat` is square-ended.
#[test]
fn a_series_line_keeps_its_dash_and_cap() {
    let dotted = line(r#"<a:ln w="38100"><a:prstDash val="sysDot"/></a:ln>"#);
    let flat = line(r#"<a:ln w="38100" cap="flat"><a:prstDash val="sysDot"/></a:ln>"#);
    let drawn = |ln: &a::LineProperties| {
        let mut s = named("One", &[2.0, 4.0, 3.0], "4472C4");
        s.look.line = Some(ln);
        let c = chart_data(ChartType::Line, vec![s]);
        stroked(&Rig::default().draw(&c, W, H), "4472C4")
            .into_iter()
            .find(|d| d.fill.is_none())
            .expect("the line")
    };
    let dots = drawn(&dotted);
    assert!(!dots.dash.is_empty());
    assert_eq!(dots.cap, Some(LineCap::Round));
    assert_eq!(drawn(&flat).cap, Some(LineCap::Butt));
}

/// `chart-look.pptx` slides 21 to 24: a bar, a slice and a doughnut slice are drawn with the
/// series' stated line as their border.
#[test]
fn a_filled_point_is_bordered_by_the_series_line() {
    let black =
        line(r#"<a:ln w="25400"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#);
    for kind in [ChartType::Bar, ChartType::Pie, ChartType::Doughnut] {
        let bordered = |stated: bool| {
            let mut s = named("One", &[2.0, 4.0, 3.0], "4472C4");
            if stated {
                s.look.line = Some(&black);
            }
            let mut c = chart_data(kind, vec![s]);
            c.bar_direction = Some(BarDirection::Col);
            paths(&Rig::default().draw(&c, W, H))
                .iter()
                .filter(|d| d.stroke.is_some_and(|(c, _)| c.rgb == Rgb::new(0, 0, 0)))
                .count()
        };
        assert_eq!(bordered(true), bordered(false) + 3, "{kind:?}");
    }
}

/// With the axes crossing at zero the negative bar hangs below the middle; crossing at the
/// minimum makes every bar grow from the floor; crossing at the maximum moves it again.
#[test]
fn crosses_at_moves_the_bar_baseline() {
    let mut c = chart_data(ChartType::Bar, vec![named("One", &[10.0, -10.0], "FF0000")]);
    c.value_axis = Some(ChartAxis {
        min: Some(-20.0),
        max: Some(20.0),
        ..shown_axis()
    });
    c.category_axis = Some(shown_axis());
    let heights = |c: &ChartData<'_>| -> Vec<f64> {
        fills(&Rig::default().draw(c, W, H))
            .iter()
            .map(|d| d.bounds.height)
            .collect()
    };
    let plain = heights(&c);
    assert!(near(plain[0], plain[1], 0.33), "{plain:?}");
    let mut moved = c.clone();
    if let Some(axis) = moved.category_axis.as_mut() {
        axis.crosses_at = Some(-20.0);
    }
    let shifted = heights(&moved);
    assert!(shifted[0] > shifted[1], "{shifted:?}");
    let mut maxed = c.clone();
    if let Some(axis) = maxed.category_axis.as_mut() {
        axis.crosses = Some(AxisCrosses::Max);
    }
    let first = |c: &ChartData<'_>| fills(&Rig::default().draw(c, W, H))[0].bounds;
    assert_ne!(first(&maxed), first(&c));
}
