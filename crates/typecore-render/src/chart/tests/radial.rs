//! SlideGlance 1's of-pie tests.

use std::f64::consts::PI;

use typecore_model::chart::{
    ChartData, ChartDataPoint, ChartLines, ChartSeries, ChartType, OfPieSplitType, OfPieType,
};

use crate::chart::common::colors::pie_slice_color;
use crate::chart::radial::of_pie::{of_pie_chart, of_pie_geometry, of_pie_split};
use crate::chart::rig::{Rig, colour, filled_in, fills, hex, near, segments};

fn of_pie<'a>(values: &[f64]) -> ChartData<'a> {
    ChartData {
        chart_type: ChartType::OfPie,
        of_pie_type: Some(OfPieType::Pie),
        series: vec![ChartSeries {
            values: values.to_vec(),
            ..ChartSeries::default()
        }],
        ..ChartData::default()
    }
}

fn second(chart: &ChartData<'_>) -> Vec<usize> {
    of_pie_split(chart, &chart.series[0].values)
        .iter()
        .enumerate()
        .filter(|(_, moved)| **moved)
        .map(|(i, _)| i)
        .collect()
}

const SEVEN: [f64; 7] = [30.0, 22.0, 6.0, 18.0, 4.0, 12.0, 8.0];

#[test]
fn each_split_type_chooses_its_points() {
    let mut c = of_pie(&SEVEN);
    c.split_type = Some(OfPieSplitType::Position);
    c.split_pos = Some(3.0);
    assert_eq!(second(&c), [4, 5, 6]);
    c.split_type = Some(OfPieSplitType::Value);
    c.split_pos = Some(10.0);
    assert_eq!(second(&c), [2, 4, 6]);
    c.split_type = Some(OfPieSplitType::Percent);
    c.split_pos = Some(10.0);
    assert_eq!(second(&c), [2, 4, 6]);
    c.split_type = Some(OfPieSplitType::Custom);
    c.custom_split = vec![1, 3, 5, 40];
    assert_eq!(second(&c), [1, 3, 5]);
}

#[test]
fn an_unstated_position_moves_the_last_third() {
    assert_eq!(second(&of_pie(&[30.0, 22.0, 18.0, 12.0])), [2, 3]);
    assert_eq!(second(&of_pie(&SEVEN)), [4, 5, 6]);
    assert_eq!(second(&of_pie(&[1.0; 12])), [8, 9, 10, 11]);
}

/// Seven slices and the other slice: the first pie holds four points and the other slice,
/// the second three, each point in its own colour.
#[test]
fn a_custom_split_colours_points_by_their_own_index() {
    let mut c = of_pie(&SEVEN);
    c.split_type = Some(OfPieSplitType::Custom);
    c.custom_split = vec![1, 3, 5];
    c.series[0].data_points = (0..7u8)
        .map(|i| {
            let color = colour(&format!("{:02X}0000", 0x10 * (i + 1)));
            ChartDataPoint {
                idx: u32::from(i),
                color: Some(color),
                look: Some(filled_in(color)),
                ..ChartDataPoint::default()
            }
        })
        .collect();
    let slices = Rig::default().with(&c, |chart| {
        of_pie_chart(chart, (0.0, 0.0, 900.0, 400.0)).expect("an of-pie")
    });
    let drawn: Vec<String> = fills(&slices).iter().map(hex).collect();
    assert_eq!(drawn.len(), 8);
    for i in [1, 3, 5] {
        let want = pie_slice_color(i, &c);
        let want = format!("{:02X}{:02X}{:02X}", want.rgb.r, want.rgb.g, want.rgb.b);
        assert_eq!(drawn.iter().filter(|d| **d == want).count(), 1, "point {i}");
    }
}

/// The other slice is 24 of 100: its corners stand 43.2 degrees either side of three
/// o'clock, and the series line from the upper one touches the second pie above its centre.
#[test]
fn series_lines_run_from_the_other_slice_to_the_second_pie() {
    let mut c = of_pie(&SEVEN);
    c.split_type = Some(OfPieSplitType::Position);
    c.split_pos = Some(3.0);
    c.series_lines = Some(ChartLines::default());
    let items = Rig::default().with(&c, |chart| {
        of_pie_chart(chart, (0.0, 0.0, 900.0, 400.0)).expect("an of-pie")
    });
    let g = of_pie_geometry(&c, (0.0, 0.0, 900.0, 400.0));
    let half = 0.24 * PI;
    let corner = (
        g.cx + g.radius * libm::cos(half),
        g.cy - g.radius * libm::sin(half),
    );
    let lines = segments(&items);
    let first = &lines[0];
    assert!(
        near(first.0, corner.0, 0.01) && near(first.1, corner.1, 0.01),
        "{first:?}"
    );
    let (cx2, r2) = (g.second_x + g.second_w / 2.0, g.second_w / 2.0);
    let (dx, dy) = (first.2 - corner.0, first.3 - corner.1);
    let distance = ((cx2 - corner.0) * dy - (g.cy - corner.1) * dx).abs() / libm::hypot(dx, dy);
    assert!(near(distance, r2, 0.05), "{distance} vs {r2}");
    assert!(first.3 < g.cy);
}
