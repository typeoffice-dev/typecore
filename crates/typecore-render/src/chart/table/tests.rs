//! SlideGlance 1's tests of the data table.

use typecore_model::chart::{ChartData, ChartDataTable, ChartSeries};

use super::{data_table, table_metrics};
use crate::chart::cartesian::grid::CategorySlots;
use crate::chart::rig::{Rig, near, segments};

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
