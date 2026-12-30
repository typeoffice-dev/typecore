//! The stock chart rules measured in PowerPoint for Mac 16.113 on three- and four-series
//! stock charts, one case each (SlideGlance 1's specialty tests).

use typecore_color::Rgb;
use typecore_draw::Item;
use typecore_model::chart::{
    ChartAxis, ChartData, ChartLines, ChartMarker, ChartSeries, ChartType, ChartUpDownBars,
    MarkerSymbol, TickMark,
};
use typecore_model::schema::a;

use super::MAJOR_MARK;
use crate::chart::cartesian::line::line_chart;
use crate::chart::rig::{Rig, colour, dealt, fills, hex, line, near, paths, segments, stroked};

/// A plot 400 x 400 px over a fixed 30..70 axis, so a value `v` sits at
/// `y = 400 - (v - 30) * 10`.
fn stock<'a>(values: &[&[f64]], hidden: &'a a::LineProperties) -> ChartData<'a> {
    ChartData {
        chart_type: ChartType::Stock,
        categories: vec!["A".into(), "B".into(), "C".into(), "D".into()],
        series: values
            .iter()
            .map(|v| {
                let mut s = ChartSeries {
                    values: v.to_vec(),
                    color: colour("112233"),
                    ..ChartSeries::default()
                };
                s.look.line = Some(hidden);
                s
            })
            .collect(),
        value_axis: Some(ChartAxis {
            min: Some(30.0),
            max: Some(70.0),
            major_unit: Some(10.0),
            ..ChartAxis::default()
        }),
        ..ChartData::default()
    }
}

fn draw(c: &ChartData<'_>) -> Vec<Item> {
    Rig::default().with(c, |chart| {
        line_chart(chart, (0.0, 0.0, 400.0, 400.0), (400.0, 400.0)).expect("a stock chart")
    })
}

fn y(v: f64) -> f64 {
    400.0 - (v - 30.0) * 10.0
}

/// The upright lines standing at a category's centre (the value axis at x = 0 and the
/// category tick marks, which reach below the plot's bottom at y = 400, are left out).
fn verticals(items: &[Item]) -> Vec<(f64, f64)> {
    segments(items)
        .into_iter()
        .filter(|l| near(l.0, l.2, 1e-6) && l.0 > 1.0 && l.3.max(l.1) <= 400.0)
        .map(|l| (l.1.min(l.3), l.1.max(l.3)))
        .collect()
}

/// The category tick marks: the upright lines reaching below the plot.
fn category_ticks(items: &[Item]) -> Vec<(f64, f64, f64)> {
    segments(items)
        .into_iter()
        .filter(|l| near(l.0, l.2, 1e-6) && l.1.max(l.3) > 400.0)
        .map(|l| (l.0, l.1.min(l.3), l.1.max(l.3)))
        .collect()
}

// Category C of the open-high-low-close data holds its open (57) above its high series
// (54), which is what tells the extremes of a category apart from reading the high and low
// series by place.
const OHLC: [&[f64]; 4] = [
    &[42.0, 55.0, 57.0, 48.0],
    &[50.0, 58.0, 54.0, 60.0],
    &[40.0, 44.0, 42.0, 46.0],
    &[45.0, 50.0, 43.0, 52.0],
];
const HLC: [&[f64]; 3] = [
    &[50.0, 58.0, 54.0, 60.0],
    &[40.0, 44.0, 42.0, 46.0],
    &[45.0, 56.0, 43.0, 52.0],
];

/// PowerPoint 16.113 for Mac: a diamond, a square, a triangle and an x on the four series of
/// a stock chart stating no marker; a series stating `none` draws none.
#[test]
fn series_stating_no_marker_take_the_automatic_ones() {
    let hidden = line("<a:ln><a:noFill/></a:ln>");
    let mut chart = stock(&OHLC, &hidden);
    chart.theme_accents = vec![
        Rgb::new(0xAA, 0, 0),
        Rgb::new(0, 0xBB, 0),
        Rgb::new(0, 0, 0xCC),
        Rgb::new(0xDD, 0xDD, 0),
    ];
    let mut chart = dealt(chart);
    let items = draw(&chart);
    let filled = |colour: &str| fills(&items).iter().filter(|d| hex(d) == colour).count();
    assert_eq!(
        (filled("AA0000"), filled("00BB00"), filled("0000CC")),
        (4, 4, 4)
    );
    assert_eq!(
        stroked(&items, "DDDD00")
            .iter()
            .filter(|d| d.fill.is_none())
            .count(),
        4
    );
    chart.series[0].marker = Some(ChartMarker {
        symbol: Some(MarkerSymbol::None),
        ..ChartMarker::default()
    });
    assert_eq!(
        fills(&draw(&chart))
            .iter()
            .filter(|d| hex(d) == "AA0000")
            .count(),
        0
    );
}

/// PowerPoint drew five marks for four categories, at the plot's two edges and on the grid's
/// lines nearest the three boundaries between, pointing out of the plot for `out` and across it
/// for `cross`, and none for `none` or a deleted axis.
#[test]
fn category_tick_marks_stand_on_the_slot_boundaries() {
    let hidden = line("<a:ln><a:noFill/></a:ln>");
    let chart = stock(&[&[50.0; 4], &[40.0; 4], &[45.0; 4]], &hidden);
    let with = |mark: TickMark, delete: bool| {
        let mut c = chart.clone();
        c.category_axis = Some(ChartAxis {
            delete: Some(delete),
            major_tick_mark: Some(mark),
            minor_tick_mark: Some(TickMark::None),
            ..ChartAxis::default()
        });
        category_ticks(&draw(&c))
    };
    let out = with(TickMark::Out, false);
    let stands = [0.0, 100.0, 200.0, 300.0, 400.0];
    let half_a_cell = 0.16 + 1e-6;
    assert_eq!(out.len(), stands.len());
    assert!(
        out.iter()
            .zip(stands)
            .all(|(l, x)| near(l.0, x, half_a_cell)),
        "{out:?}"
    );
    assert!(
        out.iter()
            .all(|l| near(l.1, 400.0, 0.01) && near(l.2, 400.0 + MAJOR_MARK, 0.01)),
        "{out:?}"
    );
    let cross = with(TickMark::Cross, false);
    assert!(
        cross
            .iter()
            .all(|l| near(l.1, 400.0 - MAJOR_MARK, 0.01) && near(l.2, 400.0 + MAJOR_MARK, 0.01)),
        "{cross:?}"
    );
    assert!(with(TickMark::None, false).is_empty());
    assert!(with(TickMark::Out, true).is_empty());
}

#[test]
fn hi_low_lines_join_the_extremes_over_all_four_series() {
    let hidden = line("<a:ln><a:noFill/></a:ln>");
    let mut chart = stock(&OHLC, &hidden);
    chart.hi_low_lines = Some(ChartLines::default());
    assert_eq!(
        verticals(&draw(&chart)),
        vec![
            (y(50.0), y(40.0)),
            (y(58.0), y(44.0)),
            (y(57.0), y(42.0)),
            (y(60.0), y(46.0))
        ]
    );
}

#[test]
fn hi_low_lines_of_three_series_run_from_the_high_to_the_low() {
    let hidden = line("<a:ln><a:noFill/></a:ln>");
    let mut chart = stock(&HLC, &hidden);
    chart.hi_low_lines = Some(ChartLines::default());
    let items = draw(&chart);
    assert_eq!(
        verticals(&items),
        vec![
            (y(50.0), y(40.0)),
            (y(58.0), y(44.0)),
            (y(54.0), y(42.0)),
            (y(60.0), y(46.0))
        ]
    );
    assert!(
        stroked(&items, "000000")
            .iter()
            .all(|d| d.stroke.is_some_and(|(_, w)| near(w, 1.0, 1e-9)))
    );
}

/// No close tick either: the only level line is the category axis, which spans the plot.
#[test]
fn nothing_joins_the_points_when_no_hi_low_lines_are_stated() {
    let hidden = line("<a:ln><a:noFill/></a:ln>");
    for data in [&OHLC[..], &HLC[..]] {
        let items = draw(&stock(data, &hidden));
        assert!(verticals(&items).is_empty());
        let short = segments(&items)
            .into_iter()
            .filter(|l| near(l.1, l.3, 1e-6) && (l.2 - l.0).abs() < 399.0)
            .count();
        assert_eq!(short, 0);
    }
}

/// A (42 to 45) rises, B (55 to 50) and C (57 to 43) fall, D (48 to 52) rises; each bar spans
/// the open and the close, and the bars are drawn over the hi-low lines.
#[test]
fn up_down_bars_run_from_the_open_to_the_close_over_the_lines() {
    let hidden = line("<a:ln><a:noFill/></a:ln>");
    let mut chart = stock(&OHLC, &hidden);
    chart.up_down_bars = Some(ChartUpDownBars::default());
    let mut drawn = fills(&draw(&chart));
    drawn.retain(|d| hex(d) == "F9F9F9" || hex(d) == "3F3F3F");
    drawn.sort_by(|a, b| a.bounds.x.total_cmp(&b.bounds.x));
    let bars: Vec<(f64, f64)> = drawn
        .iter()
        .map(|d| (d.bounds.y, d.bounds.height))
        .collect();
    let want: Vec<(f64, f64)> = [(45.0, 42.0), (55.0, 50.0), (57.0, 43.0), (52.0, 48.0)]
        .iter()
        .map(|(hi, lo)| (y(*hi), y(*lo) - y(*hi)))
        .collect();
    assert_eq!(bars.len(), 4);
    // The sides stand on the 0.32 px grid.
    for (got, want) in bars.iter().zip(&want) {
        assert!(
            near(got.0, want.0, 0.165) && near(got.1, want.1, 0.33),
            "{bars:?}"
        );
    }
    chart.hi_low_lines = Some(ChartLines::default());
    let all = paths(&draw(&chart));
    let last_line = all
        .iter()
        .rposition(|d| {
            d.fill.is_none()
                && d.points.len() == 2
                && near(d.points[0].0, d.points[1].0, 1e-6)
                && d.points[0].0 > 1.0
                && d.points[0].1.max(d.points[1].1) <= 400.0
        })
        .expect("a hi-low line");
    let first_bar = all
        .iter()
        .position(|d| hex(d) == "F9F9F9" || hex(d) == "3F3F3F")
        .expect("a bar");
    assert!(last_line < first_bar);
}

#[test]
fn a_series_line_is_drawn_unless_its_line_is_hidden() {
    let hidden = line("<a:ln><a:noFill/></a:ln>");
    // The second series draws in the second accent, which it states no other colour than.
    let lines = |c: &ChartData<'_>| {
        stroked(&draw(c), "ED7D31")
            .into_iter()
            .filter(|d| d.fill.is_none() && d.points.len() > 2)
            .collect::<Vec<_>>()
    };
    let mut shown = dealt(stock(&HLC, &hidden));
    assert!(lines(&shown).is_empty());
    shown.series[1].look.line = None;
    let drawn = lines(&shown);
    assert_eq!(drawn.len(), 1);
    assert!(drawn[0].stroke.is_some_and(|(_, w)| near(w, 3.0, 1e-9)));
}
