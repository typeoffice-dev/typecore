//! The layout rules SlideGlance 1 measured in PowerPoint: squarified treemap rows, the
//! category hierarchy, the automatic value axis and histogram bin labels.

use typecore_model::chartex::{BinRange, SeriesPoints};

use crate::chart::chartex::axes::{most_intervals, value_ticks};
use crate::chart::chartex::hierarchy::hierarchy;
use crate::chart::chartex::histogram::bin_label;
use crate::chart::chartex::look::Area;
use crate::chart::chartex::squarify::squarify;
use crate::chart::common::numbers::Numbers;

fn area(w: f64, h: f64) -> Area {
    Area {
        x: 0.0,
        y: 0.0,
        w,
        h,
    }
}

#[test]
fn squarify_lays_the_dashboard_treemap_out_as_drawn() {
    // `sales-dashboard#1`: Hardware 675, Software 510 and Services 235 in a 372.8 x 217.7
    // plot; Hardware took a full-height column 177 px wide and Software the top 149 px of
    // the rest.
    let tiles = squarify(&[675.0, 510.0, 235.0], area(372.8, 217.7));
    assert!((tiles[0].w - 177.2).abs() < 0.2, "{tiles:?}");
    assert!((tiles[0].h - 217.7).abs() < 1e-6);
    assert!((tiles[1].h - 149.0).abs() < 0.2, "{tiles:?}");
    assert!((tiles[2].y - tiles[1].bottom()).abs() < 1e-6);
}

#[test]
fn a_row_takes_a_tile_that_worsens_it_up_to_the_aspect_limit() {
    // `chartex-treemap#1`: six leaves in a 607 x 316 plot drew Licences and Laptops as
    // full-height columns, then Monitors and Support side by side over Training and Docks.
    let tiles = squarify(
        &[510.0, 420.0, 180.0, 140.0, 95.0, 75.0],
        area(607.0, 316.0),
    );
    assert!((tiles[2].y - tiles[3].y).abs() < 1e-6, "{tiles:?}");
    assert!((tiles[2].h - 206.8).abs() < 1.0, "{tiles:?}");
    assert!((tiles[4].y - tiles[2].bottom()).abs() < 1e-6, "{tiles:?}");
    assert!((tiles[4].h - 109.2).abs() < 1.0, "{tiles:?}");
}

#[test]
fn the_hierarchy_reads_leaf_levels_first() {
    let points = SeriesPoints {
        levels: vec![
            vec!["Laptops".into(), "Docks".into(), "Licences".into()],
            vec!["Hardware".into(), "Hardware".into(), "Software".into()],
        ],
        values: vec![Some(420.0), Some(75.0), Some(510.0)],
        format_code: None,
    };
    let roots = hierarchy(&points);
    let names: Vec<&str> = roots.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(names, ["Hardware", "Software"]);
    assert_eq!(roots[0].value, 495.0);
    assert_eq!(roots[0].children.len(), 2);
    assert_eq!(roots[1].children[0].slot, 1);
}

#[test]
fn the_value_axis_rounds_out_as_drawn() {
    let unstated = (None, None, None);
    assert_eq!(
        value_ticks((0.0, 333.0), 152.6, 10.56, unstated),
        (0.0, 350.0, 50.0)
    );
    assert_eq!(
        value_ticks((0.0, 14.0), 191.1, 10.56, unstated),
        (0.0, 16.0, 2.0)
    );
    assert_eq!(value_ticks((8.0, 58.0), 163.6, 10.56, unstated).1, 70.0);
    assert_eq!(
        value_ticks((0.0, 333.0), 152.6, 10.56, (Some(-50.0), None, Some(25.0))),
        (-50.0, 350.0, 25.0),
        "a stated minimum and unit stand"
    );
}

/// Axes 67, 144 and 163 px long under 10 pt labels took 3, 7 and 9 intervals, one of 233 px under 18 pt
/// labels 6, and none more than 10.
#[test]
fn an_axis_has_an_interval_for_about_each_line_of_its_labels() {
    let intervals = |length, size| most_intervals(length, size * 96.0 / 72.0);
    assert_eq!(intervals(67.2, 10.0), 3);
    assert_eq!(intervals(144.0, 10.0), 7);
    assert_eq!(intervals(163.2, 10.0), 9);
    assert_eq!(intervals(480.0, 10.0), 10);
    assert_eq!(intervals(233.3, 18.0), 6);
}

#[test]
fn bins_are_labelled_by_their_closed_ends() {
    let label = |range: &BinRange| bin_label(range, &Numbers::extended(None), None);
    let between = |from, to, from_closed, to_closed| BinRange::Between {
        from,
        to,
        from_closed,
        to_closed,
    };
    assert_eq!(label(&between(6.0, 24.0, true, true)), "[6, 24]");
    assert_eq!(label(&between(24.0, 42.0, false, true)), "(24, 42]");
    assert_eq!(label(&between(0.1 + 0.2, 1.0, true, false)), "[0.3, 1)");
    assert_eq!(
        label(&BinRange::Below {
            bound: 20.0,
            inclusive: false
        }),
        "<20"
    );
    assert_eq!(
        label(&BinRange::Below {
            bound: 20.0,
            inclusive: true
        }),
        "\u{2264}20"
    );
    assert_eq!(
        label(&BinRange::Above {
            bound: 60.0,
            inclusive: true
        }),
        "\u{2265}60"
    );
    assert_eq!(
        label(&BinRange::Above {
            bound: 60.0,
            inclusive: false
        }),
        ">60"
    );
    let coded = |code| {
        bin_label(
            &between(0.25, 2.75, true, true),
            &Numbers::extended(None),
            code,
        )
    };
    assert_eq!(coded(Some("0.0\"s\"")), "[0.3s, 2.8s]");
    assert_eq!(coded(Some("General")), "[0.25, 2.75]");
}
