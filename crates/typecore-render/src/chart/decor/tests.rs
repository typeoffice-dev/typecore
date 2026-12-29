//! SlideGlance 1's tests of the lines and bars between a chart's points.

use typecore_color::{ResolvedColor, Rgb};
use typecore_model::chart::{ChartData, ChartLines, ChartUpDownBars};

use super::{BarsAcross, drop_lines, hi_low_lines, up_down_bars};
use crate::chart::common::pt_px;
use crate::chart::rig::{Rig, fills, hex, near, segments};
use crate::chart::snap;

/// The distance between two lines of the grid the bars' sides stand on, px.
const GRID: f64 = 0.33;

fn points() -> Vec<Vec<Option<(f64, f64)>>> {
    vec![
        vec![Some((10.0, 50.0)), Some((30.0, 40.0))],
        vec![Some((10.0, 20.0)), Some((30.0, 70.0))],
    ]
}

fn black() -> ResolvedColor {
    ResolvedColor::opaque(Rgb::new(0, 0, 0))
}

#[test]
fn a_drop_line_runs_through_the_points_of_its_category_to_the_axis() {
    let ends = |axis_y: f64| {
        let items = Rig::default().with(&ChartData::default(), |c| {
            drop_lines(c, &ChartLines::default(), &points(), axis_y, black(), 1.0).expect("lines")
        });
        let lines = segments(&items);
        lines.iter().map(|l| (l.1, l.3)).collect::<Vec<_>>()
    };
    assert_eq!(ends(100.0), [(20.0, 100.0), (40.0, 100.0)]);
    assert_eq!(ends(60.0), [(20.0, 60.0), (40.0, 70.0)]);
}

/// The first category spans y 20 (high) to y 50 (low).
#[test]
fn hi_low_lines_join_the_extremes_of_each_category() {
    let items = Rig::default().with(&ChartData::default(), |c| {
        let plot = (0.0, 0.0, 40.0, 100.0);
        hi_low_lines(c, &ChartLines::default(), &points(), plot, black(), 1.0).expect("lines")
    });
    let lines = segments(&items);
    assert_eq!(lines.len(), 2);
    assert_eq!(
        (lines[0].0, lines[0].1, lines[0].2, lines[0].3),
        (10.0, 20.0, 10.0, 50.0)
    );
}

/// Category 0 rises (50 to 20), category 1 falls (40 to 70); the bar's width is the slot
/// over one plus the gap.
#[test]
fn up_down_bars_pick_their_fill_by_direction_and_their_width_by_the_gap() {
    let draw = |bars: &ChartUpDownBars<'_>| {
        Rig::default().with(&ChartData::default(), |c| {
            let across = BarsAcross {
                slot: 20.0,
                sides: (0.0, 200.0),
                middle: &|point| 10.0 + 20.0 * point as f64,
            };
            up_down_bars(c, bars, &points(), &across, black(), 1.0).expect("bars")
        })
    };
    let drawn = fills(&draw(&ChartUpDownBars::default()));
    assert_eq!(
        drawn.iter().map(hex).collect::<Vec<_>>(),
        ["F9F9F9", "3F3F3F"]
    );
    let wide = fills(&draw(&ChartUpDownBars {
        gap_width: Some(0.0),
        ..ChartUpDownBars::default()
    }));
    assert!(near(wide[0].bounds.width, 20.0, GRID));
    let narrow = fills(&draw(&ChartUpDownBars {
        gap_width: Some(100.0),
        ..ChartUpDownBars::default()
    }));
    assert!(near(narrow[0].bounds.width, 10.0, GRID));
}

/// The sides of the up bars and of the down bars, pt of the page, that PowerPoint 16.114 drew between a first
/// series of 30, 12, 28 and 16 and a last one of 14, 26, 10 and 32, on an axis from 0 to 40 up a plot that
/// stood 47 to 673 pt across the page and 47 to 358 down it, without the points numbered in `missing`.
fn sides_of_bars(missing: &[usize]) -> Vec<[f64; 4]> {
    const FRAME: f64 = 36.0;
    let (first, last) = ([30.0, 12.0, 28.0, 16.0], [14.0, 26.0, 10.0, 32.0]);
    let slot = pt_px(626.0) / 4.0;
    let middle = |point: usize| pt_px(11.0) + slot * (point as f64 + 0.5);
    let along = |values: [f64; 4]| -> Vec<Option<(f64, f64)>> {
        let place = |(i, v): (usize, f64)| {
            let y = pt_px(322.0 - v / 40.0 * 311.0);
            (!missing.contains(&i)).then(|| (middle(i), y))
        };
        values.into_iter().enumerate().map(place).collect()
    };
    let across = BarsAcross {
        slot,
        sides: (pt_px(11.0), pt_px(637.0)),
        middle: &middle,
    };
    let points = [along(first), along(last)];
    let items = Rig::default().with(&ChartData::default(), |c| {
        let _origin = snap::enter(pt_px(FRAME), pt_px(FRAME));
        let bars = ChartUpDownBars::default();
        up_down_bars(c, &bars, &points, &across, black(), 1.0).expect("bars")
    });
    fills(&items)
        .iter()
        .map(|bar| {
            let (at, size) = ((bar.bounds.x, bar.bounds.y), bar.bounds);
            [at.0, at.1, at.0 + size.width, at.1 + size.height].map(|px| px / pt_px(1.0) + FRAME)
        })
        .collect()
}

#[test]
fn the_sides_of_up_and_down_bars_stand_on_the_grid_but_for_the_furthest() {
    let whole = [
        [250.56, 155.76, 312.96, 264.7],
        [563.52, 109.2, 626.05, 233.52],
        [93.95, 124.8, 156.48, 249.12],
        [407.04, 140.4, 469.44, 280.25],
    ];
    let without_last = [
        [250.56, 155.76, 312.96, 264.7],
        [93.95, 124.75, 156.48, 249.12],
        [407.04, 140.4, 469.55, 280.25],
    ];
    let without_two = [
        [563.52, 109.2, 626.05, 233.6],
        [406.95, 140.4, 469.44, 280.25],
    ];
    let drawn = [&whole[..], &without_last, &without_two];
    for (missing, read) in [&[][..], &[3], &[0, 1]].into_iter().zip(drawn) {
        let sides = sides_of_bars(missing);
        assert_eq!(sides.len(), read.len(), "{sides:?}");
        for (side, of) in sides.iter().flatten().zip(read.iter().flatten()) {
            assert!(near(*side, *of, 0.006), "{side} for {of}");
        }
    }
}
