use super::*;
use typecore_model::chart::{AxisCrosses, BuiltInUnit, DisplayUnits, LayoutMode, ManualLayout};

fn axis() -> ChartAxis<'static> {
    ChartAxis::default()
}

/// An automatic scale over `lo..hi`, for the cases about what an axis
/// states.
fn stated_scale(axis: Option<&ChartAxis<'_>>, lo: f64, hi: f64) -> AxisScale {
    build_scale(
        axis,
        lo,
        hi,
        AutoRange::Fitted {
            budget: 5,
            padding: Padding::Category,
        },
    )
}

/// The bounds and unit an automatic axis takes over `lo..hi` data.
fn fitted(lo: f64, hi: f64, budget: u32, padding: Padding) -> (f64, f64, f64) {
    let scale = build_scale(None, lo, hi, AutoRange::Fitted { budget, padding });
    (scale.min, scale.max, scale.ticks[1] - scale.ticks[0])
}

/// Data low, data high, interval budget, and the axis low, high and
/// unit PowerPoint drew.
type Case = (f64, f64, u32, (f64, f64, f64));

#[test]
fn fitted_axes_match_powerpoint() {
    // (data low, data high, interval budget) -> (axis low, axis high,
    // unit), each read off a column chart PowerPoint for Mac 16.113
    // exported to PDF; budget 7 is a 10 pt axis of 144 px, budget 10
    // one of 288 px.
    let cases: &[Case] = &[
        (87.0, 290.0, 7, (0.0, 350.0, 50.0)),
        (0.3, 1.0, 7, (0.0, 1.2, 0.2)),
        (2.1, 7.0, 7, (0.0, 8.0, 2.0)),
        (5.1, 17.0, 7, (0.0, 20.0, 5.0)),
        (405.0, 1350.0, 7, (0.0, 1500.0, 500.0)),
        (0.111, 0.37, 7, (0.0, 0.4, 0.1)),
        (15600.0, 52000.0, 7, (0.0, 60000.0, 10000.0)),
        (1.35, 4.5, 10, (0.0, 5.0, 0.5)),
        (29.7, 99.0, 10, (0.0, 120.0, 20.0)),
        (405.0, 1350.0, 10, (0.0, 1600.0, 200.0)),
        (120.0, 290.0, 10, (0.0, 350.0, 50.0)),
        (240.0, 290.0, 10, (0.0, 350.0, 50.0)),
        (250.0, 290.0, 10, (230.0, 300.0, 10.0)),
        (280.0, 290.0, 10, (274.0, 292.0, 2.0)),
        (95.0, 100.0, 10, (92.0, 101.0, 1.0)),
        (1000.0, 1100.0, 10, (940.0, 1120.0, 20.0)),
        (-10.0, 30.0, 10, (-15.0, 35.0, 5.0)),
        (-47.0, -5.0, 10, (-50.0, 0.0, 5.0)),
        (-290.0, -270.0, 10, (-295.0, -260.0, 5.0)),
        (-1.0, 1.0, 10, (-1.5, 1.5, 0.5)),
        (-60.0, 290.0, 10, (-100.0, 350.0, 50.0)),
    ];
    for &(lo, hi, budget, want) in cases {
        let got = fitted(lo, hi, budget, Padding::Category);
        assert!(
            (got.0 - want.0).abs() < 1e-9
                && (got.1 - want.1).abs() < 1e-9
                && (got.2 - want.2).abs() < 1e-9,
            "{lo}..{hi} over {budget}: {got:?}, PowerPoint {want:?}"
        );
    }
}

/// PowerPoint for Mac 16.113 drew minor tick marks a fifth of the
/// major unit apart on value axes that stated no `<c:minorTickMark>`
/// (100 under 500, 0.2 under 1), and none on an axis stating `none`.
#[test]
fn an_unstated_minor_unit_is_a_fifth_of_the_major() {
    let auto = AutoRange::Fitted {
        budget: 10,
        padding: Padding::Category,
    };
    let axis = ChartAxis::default();
    let scale = build_scale(Some(&axis), 1.2, 4.0, auto);
    assert_eq!((scale.max, scale.ticks[1]), (4.5, 0.5));
    assert_eq!(scale.minor_ticks[..4], [0.1, 0.2, 0.3, 0.4]);
    let scale = build_scale(Some(&axis), 1234.5, 3456.13, auto);
    assert_eq!((scale.max, scale.ticks[1]), (4000.0, 500.0));
    assert_eq!(scale.minor_ticks[..4], [100.0, 200.0, 300.0, 400.0]);
    let quiet = ChartAxis {
        minor_tick_mark: Some(TickMark::None),
        ..ChartAxis::default()
    };
    assert!(
        build_scale(Some(&quiet), 1.2, 4.0, auto)
            .minor_ticks
            .is_empty()
    );
}

#[test]
fn fitted_scatter_axes_pad_both_ends_alike() {
    // The same data as scatter points in PowerPoint for Mac 16.113.
    assert_eq!(
        fitted(250.0, 290.0, 10, Padding::Scatter),
        (245.0, 295.0, 5.0)
    );
    assert_eq!(
        fitted(280.0, 290.0, 10, Padding::Scatter),
        (278.0, 292.0, 2.0)
    );
    assert_eq!(
        fitted(-290.0, -270.0, 10, Padding::Scatter),
        (-295.0, -265.0, 5.0)
    );
    assert_eq!(
        fitted(2000.0, 2025.0, 10, Padding::Scatter),
        (1995.0, 2030.0, 5.0)
    );
}

/// Bubbles over each of these ranges as PowerPoint 16.114 for Mac scaled their axes
/// (`testing/powerpoint-probes/chart-drawing`, `scales`): a sixth of what the axis covers is left clear at both
/// ends, and none under zero where the first bubble stands past that. An axis whose ends are rounded out to
/// whole steps can have one interval more than its budget.
#[test]
fn fitted_bubble_axes_leave_a_share_of_their_range_at_both_ends() {
    let cases: &[Case] = &[
        (1.0, 4.2, 10, (0.0, 5.0, 0.5)),
        (1.0, 4.3, 10, (0.0, 6.0, 1.0)),
        (0.7, 4.0, 10, (0.0, 5.0, 0.5)),
        (0.6, 4.0, 10, (-0.5, 5.0, 0.5)),
        (0.4, 4.0, 10, (-0.5, 5.0, 0.5)),
        (0.3, 4.0, 10, (-1.0, 5.0, 1.0)),
        (-0.2, 4.0, 10, (-1.0, 5.0, 1.0)),
        (100.0, 104.0, 10, (99.0, 105.0, 1.0)),
    ];
    for &(lo, hi, budget, expected) in cases {
        let got = fitted(lo, hi, budget, Padding::Bubble(1.0 / 6.0));
        assert_eq!(got, expected, "{lo}..{hi} into {budget}");
    }
}

#[test]
fn stated_min_and_max_replace_the_computed_ends() {
    let mut a = axis();
    a.min = Some(10.0);
    a.max = Some(50.0);
    let scale = stated_scale(Some(&a), 0.0, 30.0);
    assert_eq!(scale.min, 10.0);
    assert_eq!(scale.max, 50.0);
    assert!((scale.ratio(30.0) - 0.5).abs() < 1e-12);
}

#[test]
fn stated_major_unit_places_the_ticks() {
    let mut a = axis();
    a.min = Some(0.0);
    a.max = Some(20.0);
    a.major_unit = Some(5.0);
    let scale = stated_scale(Some(&a), 0.0, 20.0);
    assert_eq!(scale.ticks, vec![0.0, 5.0, 10.0, 15.0, 20.0]);
}

#[test]
fn stated_minor_unit_fills_between_the_majors() {
    let mut a = axis();
    a.min = Some(0.0);
    a.max = Some(10.0);
    a.major_unit = Some(5.0);
    a.minor_unit = Some(1.0);
    let scale = stated_scale(Some(&a), 0.0, 10.0);
    assert_eq!(
        scale.minor_ticks,
        vec![1.0, 2.0, 3.0, 4.0, 6.0, 7.0, 8.0, 9.0]
    );
}

#[test]
fn reversed_axis_flips_the_ratio() {
    let mut a = axis();
    a.min = Some(0.0);
    a.max = Some(10.0);
    a.reverse_order = Some(true);
    let scale = stated_scale(Some(&a), 0.0, 10.0);
    assert!((scale.ratio(0.0) - 1.0).abs() < 1e-12);
    assert!((scale.ratio(10.0) - 0.0).abs() < 1e-12);
}

#[test]
fn log_axis_places_ticks_on_powers() {
    let mut a = axis();
    a.log_base = Some(10.0);
    let scale = stated_scale(Some(&a), 1.0, 1000.0);
    assert_eq!(scale.ticks.len(), 4);
    assert!((scale.ratio(10.0) - 1.0 / 3.0).abs() < 1e-9);
}

#[test]
fn crosses_at_moves_the_baseline() {
    let mut a = axis();
    a.min = Some(-10.0);
    a.max = Some(10.0);
    let scale = stated_scale(Some(&a), -10.0, 10.0);
    assert!((baseline_ratio(&scale, Some(&a)) - 0.5).abs() < 1e-12);
    a.crosses_at = Some(-10.0);
    assert!(baseline_ratio(&scale, Some(&a)).abs() < 1e-12);
    a.crosses_at = None;
    a.crosses = Some(AxisCrosses::Max);
    assert!((baseline_ratio(&scale, Some(&a)) - 1.0).abs() < 1e-12);
}

#[test]
fn layout_none_keeps_the_automatic_rectangle() {
    let auto = Rect {
        x: 10.0,
        y: 20.0,
        w: 100.0,
        h: 50.0,
    };
    assert_eq!(resolve_layout(None, 400.0, 300.0, auto), auto);
}

#[test]
fn edge_mode_measures_from_the_frame() {
    let auto = Rect {
        x: 10.0,
        y: 20.0,
        w: 100.0,
        h: 50.0,
    };
    // An edge `w` and `h` name the right and bottom edges.
    let layout = ManualLayout {
        x: Some(0.25),
        y: Some(0.5),
        width: Some(0.5),
        height: Some(0.75),
        x_mode: Some(LayoutMode::Edge),
        y_mode: Some(LayoutMode::Edge),
        width_mode: Some(LayoutMode::Edge),
        height_mode: Some(LayoutMode::Edge),
        ..Default::default()
    };
    let placed = resolve_layout(Some(&layout), 400.0, 300.0, auto);
    assert_eq!(placed.x, 100.0);
    assert_eq!(placed.y, 150.0);
    assert_eq!(placed.w, 100.0);
    assert_eq!(placed.h, 75.0);
}

#[test]
fn factor_mode_offsets_the_automatic_position() {
    let auto = Rect {
        x: 10.0,
        y: 20.0,
        w: 100.0,
        h: 50.0,
    };
    let layout = ManualLayout {
        x: Some(0.1),
        ..Default::default()
    };
    let placed = resolve_layout(Some(&layout), 400.0, 300.0, auto);
    assert_eq!(placed.x, 50.0);
    assert_eq!(placed.y, 20.0);
}

#[test]
fn display_unit_names_its_divisor() {
    let units = DisplayUnits {
        built_in: Some(BuiltInUnit::Thousands),
        ..Default::default()
    };
    assert_eq!(display_unit(&units), (1.0e3, Some("thousands")));
    let custom = DisplayUnits {
        custom: Some(25.0),
        ..Default::default()
    };
    assert_eq!(display_unit(&custom), (25.0, None));
}

#[test]
fn skip_draws_every_nth() {
    assert!(draws_nth(0, None));
    assert!(draws_nth(1, None));
    assert!(draws_nth(0, Some(2)));
    assert!(!draws_nth(1, Some(2)));
    assert!(draws_nth(2, Some(2)));
}
