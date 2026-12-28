//! SlideGlance 1's tests of the lines and bars between a chart's points.

use typecore_color::{ResolvedColor, Rgb};
use typecore_model::chart::{ChartData, ChartLines, ChartUpDownBars};

use super::{drop_lines, hi_low_lines, up_down_bars};
use crate::chart::rig::{Rig, fills, hex, near, segments};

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
fn drop_lines_run_from_every_point_to_the_axis() {
    let items = Rig::default().with(&ChartData::default(), |c| {
        drop_lines(c, &ChartLines::default(), &points(), 100.0).expect("lines")
    });
    let lines = segments(&items);
    assert_eq!(lines.len(), 4);
    assert!(lines.iter().all(|l| near(l.3, 100.0, 1e-9)));
}

/// The first category spans y 20 (high) to y 50 (low).
#[test]
fn hi_low_lines_join_the_extremes_of_each_category() {
    let items = Rig::default().with(&ChartData::default(), |c| {
        hi_low_lines(c, &ChartLines::default(), &points(), black(), 1.0).expect("lines")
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
            up_down_bars(c, bars, &points(), 20.0, black(), 1.0).expect("bars")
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
    assert!(near(wide[0].bounds.width, 20.0, 1e-9));
    let narrow = fills(&draw(&ChartUpDownBars {
        gap_width: Some(100.0),
        ..ChartUpDownBars::default()
    }));
    assert!(near(narrow[0].bounds.width, 10.0, 1e-9));
}
