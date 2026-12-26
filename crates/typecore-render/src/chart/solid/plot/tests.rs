//! The boxes of charts against the tick marks PowerPoint 16.114 for Mac drew over its pictures of
//! `testing/powerpoint-probes/chart-3d`.

use typecore_model::chart::{
    AxisCrosses, BarDirection, ChartAxis, ChartGrouping, ChartType, ChartView3d, TickLabelPosition,
};

use super::{PLAIN_AXES, Plot3d};
use crate::chart::rig::{Rig, chart_data, series};
use crate::chart::solid::sides::Edge;

/// A slide of columns and where its axes run on the page, pt.
struct Case {
    slide: &'static str,
    /// The series, the categories and `c:grouping` `standard`.
    counts: (usize, usize, bool),
    /// `c:rotX`, `c:rotY`, `c:depthPercent` and `c:rAngAx`.
    view: (i32, u32, u32, bool),
    /// `c:hPercent`.
    height: Option<u32>,
    /// The plot's left, top, right and bottom.
    plot: (f64, f64, f64, f64),
    /// The value axis's foot and head.
    value: [(f64, f64); 2],
    /// The category axis's start and end.
    category: [(f64, f64); 2],
    /// The series axis's start and end.
    series: Option<[(f64, f64); 2]>,
}

/// Checks each case's axes to `within` pt.
fn stand(cases: &[Case], within: f64) {
    let rig = Rig::default();
    let px = 4.0 / 3.0;
    for case in cases {
        let (rows, categories, standard) = case.counts;
        let (rot_x, rot_y, depth, right_angle) = case.view;
        let columns = vec![series(&vec![10.0; categories], "E04040"); rows];
        let mut data = chart_data(ChartType::Bar, columns);
        data.categories = (0..categories).map(|k| format!("C{k}")).collect();
        data.three_d = true;
        data.grouping = Some(if standard {
            ChartGrouping::Standard
        } else {
            ChartGrouping::Clustered
        });
        data.view_3d = Some(ChartView3d {
            rotation_x: Some(rot_x),
            rotation_y: Some(rot_y),
            depth_percent: Some(depth),
            right_angle_axes: Some(right_angle),
            perspective: Some(0),
            height_percent: case.height,
        });
        let (left, top, right, bottom) = case.plot;
        let plot = (
            left * px,
            top * px,
            (right - left) * px,
            (bottom - top) * px,
        );
        let box3d = rig
            .with(&data, |chart| Plot3d::of(chart, plot))
            .expect("a layout")
            .expect("a box");
        let (walls, space) = (&box3d.walls, &box3d.space);
        let check = |name: &str, edge: Edge, ends: [(f64, f64); 2]| {
            for (point, mark) in [(edge.from, ends[0]), (edge.to, ends[1])] {
                let at = space.page(point);
                let off = libm::hypot(at.x / px - mark.0, at.y / px - mark.1);
                assert!(off < within, "{} {name}: {off:.2} pt off", case.slide);
            }
        };
        check("value", walls.upright(space), case.value);
        check("category", walls.level(space), case.category);
        if let Some(ends) = case.series {
            check("series", walls.receding(space), ends);
        }
    }
}

const WIDE: (f64, f64, f64, f64) = (61.68, 47.04, 673.2, 344.16);

/// A box of rows is a slot of its category deep for each series, times `c:depthPercent`, and
/// higher the more series it holds, whatever `c:gapDepth` says.
#[test]
fn a_box_of_rows_is_as_high_and_deep_as_its_counts() {
    let case = |slide, series, categories, depth, plot, marks: [[(f64, f64); 2]; 3]| Case {
        slide,
        counts: (series, categories, true),
        view: (20, 30, depth, false),
        height: None,
        plot,
        value: marks[0],
        category: marks[1],
        series: Some(marks[2]),
    };
    let square = |slide, series, plot, marks| Case {
        view: (20, 30, 100, true),
        ..case(slide, series, 4, 100, plot, marks)
    };
    stand(
        &[
            case(
                "rows 1",
                1,
                4,
                100,
                WIDE,
                [
                    [(70.39, 234.68), (70.32, 97.89)],
                    [(70.39, 234.76), (589.73, 337.44)],
                    [(589.73, 337.44), (664.54, 292.96)],
                ],
            ),
            case(
                "rows 3",
                3,
                4,
                100,
                WIDE,
                [
                    [(123.97, 272.57), (123.84, 138.18)],
                    [(123.97, 272.62), (463.99, 339.84)],
                    [(463.99, 339.84), (610.99, 252.53)],
                ],
            ),
            case(
                "rows 5",
                6,
                4,
                100,
                WIDE,
                [
                    [(170.84, 298.12), (170.88, 159.14)],
                    [(170.84, 298.15), (381.77, 339.84)],
                    [(381.77, 339.84), (564.21, 231.56)],
                ],
            ),
            case(
                "rows 7",
                2,
                8,
                100,
                WIDE,
                [
                    [(97.81, 246.59), (97.68, 91.38)],
                    [(97.81, 246.67), (569.18, 339.84)],
                    [(569.18, 339.84), (637.1, 299.49)],
                ],
            ),
            case(
                "rows 8",
                6,
                2,
                100,
                WIDE,
                [
                    [(194.44, 314.77), (194.4, 181.04)],
                    [(194.44, 314.79), (321.27, 339.84)],
                    [(321.27, 339.84), (540.71, 209.66)],
                ],
            ),
            case(
                "rows 14",
                2,
                4,
                50,
                WIDE,
                [
                    [(123.99, 255.65), (123.84, 87.47)],
                    [(123.99, 255.72), (549.57, 339.84)],
                    [(549.57, 339.84), (610.9, 303.42)],
                ],
            ),
            square(
                "rows 24",
                2,
                (61.68, 47.04, 661.92, 344.16),
                [
                    [(63.57, 325.14), (63.57, 148.61)],
                    [(63.57, 325.2), (539.16, 325.2)],
                    [(539.16, 325.2), (658.08, 243.87)],
                ],
            ),
            square(
                "rows 25",
                4,
                (61.68, 47.04, 661.92, 344.16),
                [
                    [(98.14, 342.73), (98.14, 169.23)],
                    [(98.14, 342.78), (448.72, 342.78)],
                    [(448.72, 342.78), (624.0, 222.88)],
                ],
            ),
        ],
        0.5,
    );
}

/// `c:hPercent` states the box's height in its width, which the counts of a box of rows scale as
/// they do the plot's own, under right-angle axes too.
#[test]
fn a_box_is_as_high_as_its_percent_of_its_width() {
    let case = |slide, standard, height, marks: [[(f64, f64); 2]; 2]| Case {
        slide,
        counts: (2, 4, standard),
        view: (20, 30, 100, false),
        height: Some(height),
        plot: WIDE,
        value: marks[0],
        category: marks[1],
        series: None,
    };
    stand(
        &[
            Case {
                series: Some([(499.98, 339.84), (607.32, 276.09)]),
                ..case(
                    "rooms 58",
                    true,
                    50,
                    [
                        [(127.61, 266.23), (127.44, 114.69)],
                        [(127.61, 266.23), (499.98, 339.84)],
                    ],
                )
            },
            Case {
                series: Some([(454.34, 339.84), (524.77, 298.05)]),
                ..case(
                    "rooms 59",
                    true,
                    100,
                    [
                        [(210.15, 291.58), (210.0, 92.83)],
                        [(210.15, 291.58), (454.34, 339.84)],
                    ],
                )
            },
            case(
                "rooms 60",
                false,
                100,
                [
                    [(248.93, 297.4), (248.88, 64.25)],
                    [(248.93, 297.4), (463.77, 339.84)],
                ],
            ),
            Case {
                view: (20, 30, 100, true),
                plot: (61.68, 47.04, 661.92, 344.16),
                series: Some([(480.73, 342.89), (560.4, 288.35)]),
                ..case(
                    "rooms 61",
                    true,
                    100,
                    [
                        [(161.83, 342.89), (161.83, 103.66)],
                        [(161.83, 342.89), (480.73, 342.89)],
                    ],
                )
            },
        ],
        0.5,
    );
}

/// The walls stand on the box's far sides and the axes on its open ones, from whichever quarter it
/// is seen; under right-angle axes the front stays in front.
#[test]
fn a_box_opens_toward_the_viewer_from_every_side() {
    let case = |slide, rot_y, plot, marks: [[(f64, f64); 2]; 3]| Case {
        slide,
        counts: (2, 4, true),
        view: (20, rot_y, 100, false),
        height: None,
        plot,
        value: marks[0],
        category: marks[1],
        series: Some(marks[2]),
    };
    stand(
        &[
            case(
                "sides 8",
                70,
                (64.8, 47.04, 673.2, 344.4),
                [
                    [(206.89, 211.7), (206.88, 74.43)],
                    [(206.88, 211.75), (343.15, 340.14)],
                    [(343.15, 340.08), (530.74, 316.74)],
                ],
            ),
            case(
                "sides 9",
                110,
                (46.8, 47.04, 655.2, 344.4),
                [
                    [(513.13, 211.68), (513.12, 74.41)],
                    [(513.12, 211.75), (376.85, 340.14)],
                    [(189.26, 316.74), (376.85, 340.08)],
                ],
            ),
            case(
                "sides 10",
                160,
                (58.08, 47.04, 673.2, 344.16),
                [
                    [(625.03, 285.06), (625.2, 126.08)],
                    [(624.97, 285.13), (185.88, 339.84)],
                    [(106.32, 264.69), (185.88, 339.9)],
                ],
            ),
            case(
                "sides 11",
                200,
                (46.8, 47.04, 661.92, 344.16),
                [
                    [(613.78, 264.61), (613.92, 105.66)],
                    [(534.12, 339.84), (95.03, 285.13)],
                    [(613.68, 264.69), (534.12, 339.9)],
                ],
            ),
            case(
                "sides 12",
                250,
                (64.8, 47.04, 673.2, 344.4),
                [
                    [(530.79, 316.68), (530.88, 179.21)],
                    [(343.15, 340.14), (206.88, 211.75)],
                    [(530.74, 316.74), (343.15, 340.08)],
                ],
            ),
            case(
                "sides 13",
                290,
                (61.68, 47.04, 655.2, 344.4),
                [
                    [(198.57, 316.96), (198.48, 177.7)],
                    [(384.0, 340.14), (518.64, 213.27)],
                    [(384.0, 340.08), (198.63, 317.01)],
                ],
            ),
            case(
                "sides 14",
                340,
                WIDE,
                [
                    [(108.89, 264.85), (108.72, 105.48)],
                    [(188.29, 339.84), (625.94, 285.31)],
                    [(188.29, 339.9), (108.96, 264.94)],
                ],
            ),
            Case {
                slide: "sides 6",
                counts: (2, 4, false),
                view: (15, 120, 100, true),
                height: None,
                plot: WIDE,
                value: [(63.7, 335.14), (63.7, 81.18)],
                category: [(63.7, 335.21), (586.51, 335.21)],
                series: None,
            },
            Case {
                slide: "sides 7",
                counts: (2, 4, false),
                view: (15, 210, 100, true),
                height: None,
                plot: WIDE,
                value: [(69.68, 316.69), (69.68, 50.11)],
                category: [(118.72, 342.15), (667.5, 342.15)],
                series: None,
            },
        ],
        0.5,
    );
}

/// `axes` slides 73 and 75, clustered bars under right-angle axes: at hPercent 50 the value axis
/// ran 139.29 pt under a category axis of 278.58, at 200 549.6 under 274.8.
#[test]
fn a_box_of_bars_is_as_wide_as_the_percent_of_its_height() {
    for (percent, across, up) in [(50, 139.29, 278.58), (200, 549.6, 274.8)] {
        let mut data = chart_data(ChartType::Bar, vec![series(&[10.0; 4], "E04040"); 2]);
        data.categories = (0..4).map(|k| format!("C{k}")).collect();
        data.three_d = true;
        data.bar_direction = Some(BarDirection::Bar);
        data.grouping = Some(ChartGrouping::Clustered);
        data.view_3d = Some(ChartView3d {
            rotation_x: Some(15),
            rotation_y: Some(20),
            right_angle_axes: Some(true),
            height_percent: Some(percent),
            ..ChartView3d::default()
        });
        let box3d = Rig::default()
            .with(&data, |chart| Plot3d::of(chart, (0.0, 0.0, 800.0, 400.0)))
            .expect("a layout")
            .expect("a box");
        let (walls, space) = (&box3d.walls, &box3d.space);
        let length = |edge: Edge| {
            let (from, to) = (space.page(edge.from), space.page(edge.to));
            libm::hypot(to.x - from.x, to.y - from.y)
        };
        let ratio = length(walls.level(space)) / length(walls.upright(space));
        assert!((ratio - across / up).abs() < 0.002, "{percent}: {ratio}");
    }
}

/// Axes that cross off the box's near corner, run the other way or name their marks at their high end
/// are drawn as if they stated nothing of it, and that is reported; of an axis that is not drawn only its
/// order is.
#[test]
fn axes_that_cross_elsewhere_in_a_3d_chart_are_reported() {
    let reported = |category: ChartAxis<'static>, value: ChartAxis<'static>| {
        let mut c = chart_data(ChartType::Bar, vec![series(&[18.0, 30.0, 12.0], "E04040")]);
        c.three_d = true;
        (c.category_axis, c.value_axis) = (Some(category), Some(value));
        Rig::default().notes(&c, 864.0, 444.0).contains(&PLAIN_AXES)
    };
    let plain = ChartAxis::default;
    assert!(!reported(plain(), plain()));
    let value = |change: fn(&mut ChartAxis<'static>)| {
        let mut axis = plain();
        change(&mut axis);
        axis
    };
    assert!(reported(
        plain(),
        value(|axis| axis.crosses = Some(AxisCrosses::Max))
    ));
    assert!(reported(plain(), value(|axis| axis.crosses_at = Some(3.0))));
    assert!(!reported(
        plain(),
        value(|axis| axis.crosses_at = Some(1.0))
    ));
    assert!(reported(
        plain(),
        value(|axis| axis.reverse_order = Some(true))
    ));
    assert!(reported(plain(), value(|axis| axis.min = Some(-20.0))));
    assert!(reported(
        value(|axis| axis.crosses_at = Some(10.0)),
        plain()
    ));
    assert!(reported(
        value(|axis| axis.reverse_order = Some(true)),
        plain()
    ));
    let high = value(|axis| axis.tick_label_position = Some(TickLabelPosition::High));
    assert!(reported(high, plain()));
    let undrawn = value(|axis| {
        axis.tick_label_position = Some(TickLabelPosition::High);
        axis.delete = Some(true);
    });
    assert!(!reported(undrawn, plain()));
}
