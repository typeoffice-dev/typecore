//! The multi-level category axis.

use typecore_draw::Item;
use typecore_model::chart::{BarDirection, ChartAxis, ChartCategoryLabel, ChartData, TickMark};

use super::{
    LevelRows, MAX_LABEL_CHARS, MAX_LEVEL_GROUPS, MAX_LEVEL_POINTS, MAX_LEVELS, clipped_label,
    level_extent, level_groups, level_groups_of, outer_levels,
};
use crate::chart::cartesian::axes::horizontal_bars;
use crate::chart::common::axis::{NameRoom, Names, axis_text};
use crate::chart::context::Chart;
use crate::chart::rig::{Rig, segments};

/// The plot the rows stand under or beside.
const PLOT: (f64, f64, f64, f64) = (100.0, 0.0, 800.0, 400.0);

/// Its names set in the slots of [`PLOT`].
fn set(chart: &Chart<'_, '_>, count: usize) -> Names {
    let bars = horizontal_bars(chart);
    let (_, _, w, h) = PLOT;
    let (along, across) = if bars { (h, w) } else { (w, h) };
    let room = NameRoom {
        along,
        taken: (0.0, 0.0),
        across,
        slots: count,
        named: 1.0,
        on_ticks: false,
        reversed: false,
        fixed: true,
        leans: false,
    };
    let text = axis_text(chart, chart.category_axis.as_ref()).expect("a text");
    let names = Names::along(chart, &text, &chart.slot_labels(), &room, None);
    names.with_levels(chart, &text, &level_groups_of(chart), (&room, bars))
}

/// The dividers and the names of the rows of `chart`.
fn drawn(chart: &Chart<'_, '_>, count: usize) -> Vec<Item> {
    let names = set(chart, count);
    let chart = &chart.with_names(Some(&names));
    let rows = LevelRows::of(chart, PLOT, count);
    let rows = rows.expect("a text").expect("rows");
    let mut items = rows.dividers().expect("dividers");
    items.extend(rows.names().expect("names"));
    items
}

/// A category axis that is drawn.
fn shown() -> ChartAxis<'static> {
    ChartAxis {
        delete: Some(false),
        ..ChartAxis::default()
    }
}

fn label(idx: u32, text: &str) -> ChartCategoryLabel {
    ChartCategoryLabel {
        idx,
        label: text.to_owned(),
    }
}

#[test]
fn groups_stay_inside_the_points_and_in_order() {
    let level = [
        label(4, "East"),
        label(0, "North"),
        label(9, "Far"),
        label(2, "South"),
    ];
    assert_eq!(
        level_groups(&level, 6),
        vec![(0, "North"), (2, "South"), (4, "East")]
    );
}

#[test]
fn a_level_with_no_group_in_range_draws_no_row() {
    let chart = ChartData {
        category_levels: vec![vec![label(7, "Far")], vec![label(0, "All")]],
        ..ChartData::default()
    };
    assert_eq!(outer_levels(&chart, 3), vec![vec![(0, "All")]]);
}

#[test]
fn the_levels_a_chart_draws_are_bounded() {
    let chart = ChartData {
        category_levels: (0..100).map(|_| vec![label(0, "x")]).collect(),
        ..ChartData::default()
    };
    assert_eq!(outer_levels(&chart, 3).len(), MAX_LEVELS);
}

/// A document states the levels, the groups of each, the labels' length and the categories they
/// stand over, so the work an axis does is bounded by constants and not by the file: 20
/// levels of 50 000 groups over 50 000 categories draw a tick mark and a divider through the first row
/// at 4 096 boundaries and the far edge, one for each of 1 024 groups and the ends through every other
/// row, and a label is cut to 128 characters rather than dropped.
#[test]
fn a_hostile_axis_draws_a_bounded_number_of_elements() {
    let count = 50_000_usize;
    let level = |text: &str| -> Vec<ChartCategoryLabel> {
        (0..count)
            .map(|i| {
                label(
                    u32::try_from(i).expect("small"),
                    if i == 0 { "" } else { text },
                )
            })
            .collect()
    };
    let chart = ChartData {
        categories: vec![String::new(); count],
        category_levels: (0..20).map(|_| level("g")).collect(),
        category_axis: Some(shown()),
        ..ChartData::default()
    };
    let items = Rig::default().with(&chart, |c| drawn(c, count));
    let most = 2 * (MAX_LEVEL_POINTS + 2) + MAX_LEVELS * (MAX_LEVEL_GROUPS + 2);
    assert!(segments(&items).len() <= most, "dividers");
    let long = "y".repeat(100_000);
    let cut = clipped_label(&long);
    assert_eq!(cut.chars().count(), MAX_LABEL_CHARS);
}

/// PowerPoint 16.114 for Mac drew five categories under a two-level cache counting 7 points
/// with its last outer label centred over points 3 to 7, at the plot's right edge, and no
/// divider there (`testing/powerpoint-probes/unprobed-rows`, `charts` slides 9 and 10).
#[test]
fn the_last_outer_group_reaches_the_point_count_its_cache_states() {
    let draw = |count: Option<u32>| {
        let chart = ChartData {
            categories: ["Q1", "Q2", "Q3", "Q4", "Q5"].map(str::to_owned).to_vec(),
            category_levels: vec![vec![label(0, "H1"), label(3, "H2")]],
            category_level_count: count,
            category_axis: Some(shown()),
            ..ChartData::default()
        };
        Rig::default().with(&chart, |c| drawn(c, 5))
    };
    let dividers = |items: &[Item]| -> Vec<f64> {
        let mut xs: Vec<f64> = segments(items)
            .into_iter()
            .filter(|s| (s.0 - s.2).abs() < 1e-9)
            .map(|s| s.0)
            .collect();
        xs.dedup();
        xs
    };
    let own = draw(Some(5));
    let reaching = draw(Some(7));
    assert!(dividers(&own).contains(&900.0));
    assert!(
        !dividers(&reaching).contains(&900.0),
        "{:?}",
        dividers(&reaching)
    );
    // The last label stands over its group: points 3 to 7, whose middle is the plot's edge.
    let chart = ChartData {
        category_level_count: Some(7),
        ..ChartData::default()
    };
    assert_eq!(level_extent(&chart, 5), 7);
    assert_eq!(level_extent(&chart, 9), 9);
}

/// PowerPoint 16.114 for Mac drew a divider through the leaf row at every boundary of a
/// two-level axis with tick marks out, in or across, and only at the groups' edges (the
/// two ends and the second group's start) with none, minor tick marks or not
/// (`testing/powerpoint-probes/axis-readings`, `levels` slides 1 to 5 and 12 to 15).
#[test]
fn a_axis_without_major_tick_marks_draws_leaf_dividers_at_the_groups_edges_only() {
    let drawn = |mark: Option<TickMark>, side: bool| {
        let chart = ChartData {
            categories: ["Q1", "Q2", "Q3", "Q4", "Q5"].map(str::to_owned).to_vec(),
            category_levels: vec![vec![label(0, "H1"), label(3, "H2")]],
            category_axis: Some(ChartAxis {
                major_tick_mark: mark,
                ..shown()
            }),
            bar_direction: side.then_some(BarDirection::Bar),
            ..ChartData::default()
        };
        Rig::default().with(&chart, |c| drawn(c, 5))
    };
    // How many dividers stand at each place along the axis, one a row.
    let dividers = |items: &[Item], side: bool| -> Vec<usize> {
        let along = segments(items)
            .into_iter()
            .filter(|s| if side { s.1 == s.3 } else { s.0 == s.2 })
            .map(|s| if side { s.1 } else { s.0 });
        let mut along: Vec<f64> = along.collect();
        along.sort_by(f64::total_cmp);
        along.chunk_by(|a, b| a == b).map(<[f64]>::len).collect()
    };
    for side in [false, true] {
        let none = dividers(&drawn(Some(TickMark::None), side), side);
        assert_eq!(none, [2, 2, 2], "side {side}");
        for mark in [
            None,
            Some(TickMark::Out),
            Some(TickMark::In),
            Some(TickMark::Cross),
        ] {
            let ticks = dividers(&drawn(mark, side), side);
            assert_eq!(ticks.len(), 6, "side {side}, {mark:?}: {ticks:?}");
            assert_eq!(ticks.iter().filter(|rows| **rows == 2).count(), 3);
        }
    }
}

/// PowerPoint 16.114 for Mac drew `c:tickMarkSkip` n over a multi-level axis with the tick
/// marks and the leaf-row dividers at every nth boundary from the start, and each outer
/// group's divider n - 1 boundaries after the group's first point, the first group's at the
/// start, none past the last boundary (`testing/powerpoint-probes/axis-readings`,
/// `levels-skip`: slides 1 to 8 with 6 and 5 points and a skip of 2, 3 and 5).
#[test]
fn a_tick_mark_skip_moves_the_dividers_of_the_outer_rows() {
    // `(boundary, from row, to row)` of the dividers at each boundary across the plot's 800 px.
    let spans = |count: usize,
                 outer: &[&[(u32, &str)]],
                 mark: TickMark,
                 skip: Option<u32>|
     -> Vec<(usize, usize, usize)> {
        let axis = ChartAxis {
            major_tick_mark: Some(mark),
            tick_mark_skip: skip,
            ..shown()
        };
        let chart = ChartData {
            categories: (1..=count).map(|i| format!("Q{i}")).collect(),
            category_levels: outer
                .iter()
                .map(|level| level.iter().map(|(i, t)| label(*i, t)).collect())
                .collect(),
            category_axis: Some(axis.clone()),
            ..ChartData::default()
        };
        Rig::default().with(&chart, |c| {
            let names = set(c, count);
            let named = c.with_names(Some(&names));
            let rows = LevelRows::of(&named, PLOT, count);
            let edges = rows.expect("a text").expect("rows").edges;
            let row = |y: f64| {
                edges
                    .iter()
                    .position(|edge| (y - 400.0 - edge).abs() < 1e-6)
            };
            let mut rows: Vec<(usize, usize, usize)> = segments(&drawn(c, count))
                .into_iter()
                .filter(|s| s.0 == s.2)
                .filter_map(|s| {
                    let boundary = ((s.0 - 100.0) / 800.0 * count as f64).round() as usize;
                    // A tick mark ends between two rows.
                    Some((boundary, row(s.1)?, row(s.3)?))
                })
                .collect();
            rows.sort_unstable();
            // One divider a row, each from where the one over it ends.
            let joined = rows.chunk_by(|a, b| a.0 == b.0 && a.2 == b.1);
            joined
                .map(|rows| (rows[0].0, rows[0].1, rows[rows.len() - 1].2))
                .collect()
        })
    };
    let two: &[&[(u32, &str)]] = &[&[(0, "H1"), (3, "H2")]];
    let three: &[&[(u32, &str)]] = &[&[(0, "A"), (2, "B"), (4, "C")], &[(0, "X"), (4, "Y")]];
    assert_eq!(
        spans(6, two, TickMark::Out, Some(2)),
        [(0, 0, 2), (2, 0, 1), (4, 0, 2), (6, 0, 1)]
    );
    assert_eq!(
        spans(6, two, TickMark::Out, Some(3)),
        [(0, 0, 2), (3, 0, 1), (5, 1, 2), (6, 0, 1)]
    );
    assert_eq!(
        spans(6, two, TickMark::None, Some(3)),
        [(0, 0, 2), (5, 0, 2)]
    );
    assert_eq!(
        spans(5, two, TickMark::Out, Some(3)),
        [(0, 0, 2), (3, 0, 1), (5, 1, 2)]
    );
    assert_eq!(
        spans(5, two, TickMark::Out, Some(5)),
        [(0, 0, 2), (5, 0, 1)]
    );
    assert_eq!(
        spans(5, three, TickMark::Out, Some(2)),
        [(0, 0, 3), (2, 0, 1), (3, 1, 2), (4, 0, 1), (5, 1, 3)]
    );
    assert_eq!(
        spans(5, three, TickMark::None, Some(3)),
        [(0, 0, 3), (4, 0, 2)]
    );
    // Without a skip every boundary has its leaf divider and each group its own.
    assert_eq!(
        spans(5, two, TickMark::Out, None),
        [
            (0, 0, 2),
            (1, 0, 1),
            (2, 0, 1),
            (3, 0, 2),
            (4, 0, 1),
            (5, 0, 2)
        ]
    );
}
