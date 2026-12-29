//! SlideGlance 1's tests of the data table.

use typecore_model::chart::{ChartAxis, ChartData, ChartDataTable, ChartSeries, TickMark};

use super::{data_table, table_metrics};
use crate::chart::cartesian::grid::CategorySlots;
use crate::chart::layout::chart_layout;
use crate::chart::rig::{Rig, line, near, segments};

fn chart<'a>(names: &[&str]) -> ChartData<'a> {
    ChartData {
        categories: vec!["A".into(), "B".into()],
        series: names
            .iter()
            .map(|n| ChartSeries {
                name: Some((*n).to_owned()),
                values: vec![1.0, 2.0],
                ..ChartSeries::default()
            })
            .collect(),
        ..ChartData::default()
    }
}

/// 10 pt Calibri: 20.7 px in PowerPoint.
#[test]
fn a_row_is_a_line_of_text_and_a_margin_tall() {
    let c = chart(&["S1", "S2"]);
    let m = Rig::default().with(&c, |c| {
        table_metrics(c, &ChartDataTable::default()).expect("metrics")
    });
    assert!(near(m.header_row, 20.505, 0.05), "{m:?}");
    assert!(near(m.row, 20.773, 0.05), "{m:?}");
    assert!(near(m.height(), m.header_row + 2.0 * m.row, 1e-9));
}

#[test]
fn the_key_column_grows_with_the_widest_name_and_with_a_key() {
    let keyed = ChartDataTable {
        show_legend_keys: Some(true),
        ..ChartDataTable::default()
    };
    let key = |c: &ChartData<'_>, t: &ChartDataTable<'_>| {
        Rig::default().with(c, |c| table_metrics(c, t).expect("metrics").key)
    };
    let short = key(&chart(&["S1"]), &keyed);
    let long = key(&chart(&["S1", "Quarterly revenue"]), &keyed);
    assert!(long > short + 60.0, "{short} {long}");
    let bare = key(&chart(&["S1"]), &ChartDataTable::default());
    assert!(short > bare + 10.0, "{short} {bare}");
}

/// PowerPoint 16.114 stood the category axis of a column chart with values on both sides of zero at zero over
/// a data table as without one, and drew none of the marks it states there.
#[test]
fn the_category_axis_stands_at_zero_over_a_table_and_has_no_marks() {
    let look =
        line(r#"<a:ln w="12700"><a:solidFill><a:srgbClr val="123456"/></a:solidFill></a:ln>"#);
    let mut c = chart(&["S1"]);
    c.series[0].values = vec![-10.0, 20.0];
    c.category_axis = Some(ChartAxis {
        delete: Some(false),
        major_tick_mark: Some(TickMark::Out),
        minor_tick_mark: Some(TickMark::None),
        line: Some(&look),
        ..ChartAxis::default()
    });
    c.value_axis = Some(ChartAxis {
        delete: Some(true),
        min: Some(-40.0),
        max: Some(40.0),
        ..ChartAxis::default()
    });
    let lines = |table: Option<ChartDataTable<'static>>| {
        let mut c = c.clone();
        c.data_table = table;
        let plot = Rig::default().with(&c, |chart| {
            chart_layout(chart, 960.0, 540.0).expect("a layout").plot
        });
        let drawn = segments(&Rig::default().draw(&c, 960.0, 540.0));
        let axis = drawn.into_iter().filter(|line| line.4 == "123456");
        let (across, marks): (Vec<_>, Vec<_>) = axis.partition(|line| near(line.1, line.3, 1e-9));
        assert_eq!(across.len(), 1);
        assert!(near(across[0].1, plot.y + plot.h / 2.0, 0.17), "{across:?}");
        marks.len()
    };
    assert_eq!(lines(None), 3);
    assert_eq!(lines(Some(ChartDataTable::default())), 0);
}

/// A table's cells are a document's to count: 300 series over 2 000 categories draw the rows
/// and columns the bounds keep, 256 rows of 1 024 columns, not 600 000 cells.
#[test]
fn a_table_of_a_hostile_chart_draws_a_bounded_number_of_cells() {
    let columns = 2_000_usize;
    let mut c = chart(&[]);
    c.categories = (0..columns).map(|i| i.to_string()).collect();
    c.series = (0..300)
        .map(|i| ChartSeries {
            name: Some("n".repeat(10_000) + &i.to_string()),
            values: vec![1.0; columns],
            ..ChartSeries::default()
        })
        .collect();
    let slots = CategorySlots::of(&c, 800.0, columns);
    let items = Rig::default().with(&c, |chart| {
        data_table(
            chart,
            &ChartDataTable::default(),
            (100.0, 0.0, 800.0, 300.0),
            columns,
            slots,
        )
        .expect("a table")
    });
    assert!(
        segments(&items).len() <= 300_000,
        "{}",
        segments(&items).len()
    );
}
