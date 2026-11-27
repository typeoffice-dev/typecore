//! SlideGlance 1's tests of the multi-level category axis.

use slideglance_draw::Item;
use typecore_model::chart::{ChartAxis, ChartCategoryLabel, ChartData, TickMark};

use super::{
    MAX_LABEL_CHARS, MAX_LEVELS, clipped_label, level_extent, level_groups, levels, levels_side,
    outer_levels,
};
use crate::chart::cartesian::grid::CategorySlots;
use crate::chart::rig::{Rig, segments};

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
/// levels of 50 000 groups over 50 000 categories draw 4 096 dividers and the far edge, and
/// a label is cut to 128 characters rather than dropped.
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
        category_levels: (0..20).map(|_| level("g")).collect(),
        ..ChartData::default()
    };
    let slots = CategorySlots::of(&chart, 800.0, count);
    let items = Rig::default().with(&chart, |c| {
        levels(
            c,
            &ChartAxis::default(),
            (0.0, 0.0, 800.0, 400.0),
            count,
            slots,
            false,
        )
        .expect("levels")
    });
    assert!(segments(&items).len() <= 4_098, "dividers");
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
            ..ChartData::default()
        };
        let slots = CategorySlots::of(&chart, 800.0, 5);
        Rig::default().with(&chart, |c| {
            levels(
                c,
                &ChartAxis::default(),
                (0.0, 0.0, 800.0, 400.0),
                5,
                slots,
                false,
            )
            .expect("levels")
        })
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
    assert!(dividers(&own).contains(&800.0));
    assert!(
        !dividers(&reaching).contains(&800.0),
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
    let chart = ChartData {
        categories: ["Q1", "Q2", "Q3", "Q4", "Q5"].map(str::to_owned).to_vec(),
        category_levels: vec![vec![label(0, "H1"), label(3, "H2")]],
        ..ChartData::default()
    };
    let slots = CategorySlots::of(&chart, 800.0, 5);
    let drawn = |mark: Option<TickMark>, side: bool| {
        let axis = ChartAxis {
            major_tick_mark: mark,
            ..ChartAxis::default()
        };
        Rig::default().with(&chart, |c| {
            if side {
                levels_side(c, &axis, (100.0, 0.0, 800.0, 400.0), 5, slots, false)
            } else {
                levels(c, &axis, (0.0, 0.0, 800.0, 400.0), 5, slots, false)
            }
            .expect("levels")
        })
    };
    // The dividers' places along the axis and the length of each in rows of `row`.
    let dividers = |items: &[Item], side: bool, row: f64| -> Vec<(f64, usize)> {
        let mut out: Vec<(f64, usize)> = segments(items)
            .into_iter()
            .filter(|s| if side { s.1 == s.3 } else { s.0 == s.2 })
            .map(|s| {
                let (at, length) = if side {
                    (s.1, (s.0 - s.2).abs())
                } else {
                    (s.0, (s.1 - s.3).abs())
                };
                (at, (length / row).round() as usize)
            })
            .collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    };
    for side in [false, true] {
        // One row is the shortest divider of an axis with tick marks.
        let out = drawn(Some(TickMark::Out), side);
        let row = segments(&out)
            .into_iter()
            .map(|s| {
                if side {
                    (s.0 - s.2).abs()
                } else {
                    (s.1 - s.3).abs()
                }
            })
            .fold(f64::INFINITY, f64::min);
        let none = dividers(&drawn(Some(TickMark::None), side), side, row);
        assert_eq!(none.len(), 3, "side {side}: {none:?}");
        assert!(none.iter().all(|d| d.1 == 2), "side {side}: {none:?}");
        for mark in [
            None,
            Some(TickMark::Out),
            Some(TickMark::In),
            Some(TickMark::Cross),
        ] {
            let ticks = dividers(&drawn(mark, side), side, row);
            assert_eq!(ticks.len(), 6, "side {side}, {mark:?}: {ticks:?}");
            assert_eq!(ticks.iter().filter(|d| d.1 == 2).count(), 3);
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
    let chart_of = |count: usize, outer: &[&[(u32, &str)]]| ChartData {
        categories: (1..=count).map(|i| format!("Q{i}")).collect(),
        category_levels: outer
            .iter()
            .map(|level| level.iter().map(|(i, t)| label(*i, t)).collect())
            .collect(),
        ..ChartData::default()
    };
    // `(boundary, from row, to row)` of each divider across the plot's 800 px.
    let spans = |count: usize,
                 outer: &[&[(u32, &str)]],
                 mark: TickMark,
                 skip: Option<u32>|
     -> Vec<(usize, usize, usize)> {
        let chart = chart_of(count, outer);
        let slots = CategorySlots::of(&chart, 800.0, count);
        let axis = ChartAxis {
            major_tick_mark: Some(mark),
            tick_mark_skip: skip,
            ..ChartAxis::default()
        };
        Rig::default().with(&chart, |c| {
            let step = c.level_step(&axis);
            let items =
                levels(c, &axis, (0.0, 0.0, 800.0, 400.0), count, slots, false).expect("levels");
            let mut out: Vec<(usize, usize, usize)> = segments(&items)
                .into_iter()
                .filter(|s| s.0 == s.2)
                .map(|s| {
                    let boundary = (s.0 / 800.0 * count as f64).round() as usize;
                    (
                        boundary,
                        ((s.1 - 400.0) / step).round() as usize,
                        ((s.3 - 400.0) / step).round() as usize,
                    )
                })
                .collect();
            out.sort_unstable();
            out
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
