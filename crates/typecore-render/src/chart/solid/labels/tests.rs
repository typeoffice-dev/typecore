//! The labels of 3D charts against the bordered boxes PowerPoint 16.114 for Mac drew round them in
//! `testing/powerpoint-probes/chart-3d`, `labels`.

use typecore_draw::Item;
use typecore_model::chart::{
    BarDirection, ChartAxis, ChartDataLabels, ChartGrouping, ChartType, ChartView3d, CrossBetween,
    ShapeLook,
};

use crate::chart::rig::{Rig, chart_data, line, paths, series, stroked};
use crate::chart::solid::{Kind, bar_chart, line_or_area_chart};
use crate::test_support::drawn::Drawn;

/// px of a pt.
const PX: f64 = 4.0 / 3.0;
/// How far a label's box may stand from PowerPoint's, pt.
const WITHIN: f64 = 0.35;
/// The values of the slides' two series over four categories.
const VALUES: [[f64; 4]; 2] = [[18.0, 30.0, 12.0, 26.0], [8.0, 14.0, 22.0, 6.0]];
/// The colour the labels' boxes are bordered in.
const BORDER: &str = "FF00FF";

/// What of a label's box stands where the drawing puts it whatever the width of its text.
#[derive(Clone, Copy)]
enum Edge {
    Left,
    Middle,
    Right,
}

/// A slide's chart, and what PowerPoint drew of it.
#[derive(Clone, Copy)]
struct Slide {
    number: usize,
    kind: ChartType,
    bars: bool,
    grouping: ChartGrouping,
    /// `c:rotX`, `c:rotY`, `c:perspective`, and `c:rAngAx` where there is none.
    view: Option<(i32, u32, u32)>,
    values: [[f64; 4]; 2],
    /// The value axis's minimum and maximum.
    axis: (f64, f64),
    /// The plot's left, top, right and bottom on the slide, pt.
    plot: [f64; 4],
    edge: Edge,
    /// The edge and the middle of the height of each label's box, series by series, pt; not a number
    /// where PowerPoint moved the label off its place.
    boxes: [f64; 16],
}

/// The columns of slide 1.
const COLUMNS: Slide = Slide {
    number: 1,
    kind: ChartType::Bar,
    bars: false,
    grouping: ChartGrouping::Clustered,
    view: None,
    values: VALUES,
    axis: (0.0, 40.0),
    plot: [61.68, 47.04, 673.2, 344.16],
    edge: Edge::Middle,
    boxes: [
        134.59, 203.90, 271.78, 123.93, 408.98, 243.89, 546.17, 150.59, 173.79, 270.55, 310.98,
        230.56, 448.17, 177.25, 585.37, 283.88,
    ],
};

impl Slide {
    /// The boxes round the labels, and all the chart draws in its plot.
    fn drawn(&self) -> (Vec<Drawn>, Vec<Item>) {
        let border = line(&format!(
            r#"<a:ln w="3175"><a:solidFill><a:srgbClr val="{BORDER}"/></a:solidFill></a:ln>"#
        ));
        let mut data = chart_data(
            self.kind,
            self.values
                .iter()
                .map(|values| series(values, "E04040"))
                .collect(),
        );
        for one in &mut data.series {
            one.data_labels = Some(ChartDataLabels {
                show_value: Some(true),
                look: ShapeLook {
                    line: Some(&border),
                    ..ShapeLook::default()
                },
                ..ChartDataLabels::default()
            });
        }
        data.categories = (1..=4).map(|at| format!("Q{at}")).collect();
        data.three_d = true;
        data.grouping = Some(self.grouping);
        data.bar_direction = self.bars.then_some(BarDirection::Bar);
        data.gap_width = Some(150.0);
        // The deck's bars state no gap in the depth.
        data.gap_depth = (self.kind != ChartType::Bar).then_some(150.0);
        // As slide 15 states it; no other of the slides passes its axis's maximum.
        data.show_data_labels_over_max = Some(false);
        data.view_3d = Some(match self.view {
            Some((rot_x, rot_y, perspective)) => ChartView3d {
                rotation_x: Some(rot_x),
                rotation_y: Some(rot_y),
                right_angle_axes: Some(false),
                perspective: Some(perspective),
                ..ChartView3d::default()
            },
            None => ChartView3d {
                rotation_x: Some(15),
                rotation_y: Some(20),
                right_angle_axes: Some(true),
                ..ChartView3d::default()
            },
        });
        data.value_axis = Some(ChartAxis {
            min: Some(self.axis.0),
            max: Some(self.axis.1),
            major_unit: Some(10.0),
            cross_between: Some(CrossBetween::Between),
            delete: Some(false),
            ..ChartAxis::default()
        });
        let [left, top, right, bottom] = self.plot.map(|at| at * PX);
        let (plot, frame) = (
            (left, top, right - left, bottom - top),
            (720.0 * PX, 405.0 * PX),
        );
        let items = Rig::default().with(&data, |chart| {
            match self.kind {
                ChartType::Bar => bar_chart(chart, plot, frame),
                ChartType::Line => line_or_area_chart(chart, plot, frame, Kind::Line),
                _ => line_or_area_chart(chart, plot, frame, Kind::Area),
            }
            .expect("a chart")
        });
        (stroked(&items, BORDER), items)
    }

    /// Says where a label's box does not stand where PowerPoint drew it.
    fn misses(&self) -> Vec<String> {
        let (boxes, _) = self.drawn();
        let got: Vec<(f64, f64)> = boxes
            .iter()
            .map(|b| {
                let b = b.bounds;
                let x = match self.edge {
                    Edge::Left => b.x,
                    Edge::Middle => b.x + b.width / 2.0,
                    Edge::Right => b.x + b.width,
                };
                (x / PX, (b.y + b.height / 2.0) / PX)
            })
            .collect();
        let want = self.boxes.chunks(2).map(|at| (at[0], at[1]));
        let mut misses: Vec<String> = want
            .filter(|(x, y)| {
                !y.is_nan()
                    && !got
                        .iter()
                        .any(|(gx, gy)| (gx - x).abs() <= WITHIN && (gy - y).abs() <= WITHIN)
            })
            .map(|at| format!("slide {}: no box at {at:.2?} of {got:.2?}", self.number))
            .collect();
        if got.len() != 8 {
            misses.push(format!("slide {}: {} boxes", self.number, got.len()));
        }
        misses
    }
}

/// Checks the labels of `slides`.
fn check(slides: &[Slide]) {
    let misses: Vec<String> = slides.iter().flat_map(Slide::misses).collect();
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}

/// Labels of columns stand over the end of the value and those of negative ones under it, whatever
/// side the box is seen from; past the axis's maximum they stand at its end.
#[test]
fn labels_of_columns_stand_against_their_fronts() {
    let turned = Slide {
        view: Some((20, 20, 0)),
        ..COLUMNS
    };
    check(&[
        COLUMNS,
        Slide {
            number: 2,
            boxes: [
                185.28, 176.65, 292.72, 127.36, 400.21, 234.74, 507.75, 175.01, 215.99, 232.67,
                323.43, 214.74, 430.93, 186.34, 538.47, 283.30,
            ],
            ..turned
        },
        Slide {
            number: 4,
            view: Some((20, 200, 0)),
            plot: [46.8, 47.04, 673.2, 344.16],
            boxes: [
                545.37, 214.20, 435.96, 138.32, 326.58, 218.07, 217.25, 131.86, 514.10, 262.18,
                404.70, 217.43, 295.34, 162.32, 186.04, 231.66,
            ],
            ..COLUMNS
        },
        Slide {
            number: 9,
            view: Some((20, 20, 60)),
            boxes: [
                180.84, 159.99, 268.73, 107.59, 373.54, 216.01, 492.28, 151.65, 208.27, 210.61,
                299.55, 195.32, 405.43, 165.96, 523.93, 270.82,
            ],
            ..turned
        },
        Slide {
            number: 15,
            axis: (0.0, 20.0),
            boxes: [
                134.59, 83.94, 271.78, 57.28, 408.98, 163.92, 546.17, 57.28, 173.79, 217.23,
                310.98, 137.26, 448.17, 57.28, 585.37, 243.89,
            ],
            ..COLUMNS
        },
        // The label of the last column, 6, stands 8.9 pt over its place at y 191.90: the one label of
        // the deck PowerPoint moved.
        Slide {
            number: 20,
            values: [[18.0, -30.0, 12.0, 26.0], [8.0, -14.0, 22.0, 6.0]],
            axis: (-40.0, 40.0),
            plot: [64.8, 47.04, 673.2, 358.08],
            boxes: [
                185.17,
                123.13,
                293.60,
                290.85,
                402.04,
                166.75,
                510.55,
                141.42,
                216.15,
                154.70,
                324.57,
                250.37,
                433.04,
                142.87,
                541.55,
                f64::NAN,
            ],
            ..turned
        },
    ]);
}

/// Labels of stacked columns stand in the middle of their front, those of columns in rows over their
/// own row's.
#[test]
fn labels_of_columns_stacked_and_in_rows_stand_against_their_own_front() {
    check(&[
        Slide {
            number: 21,
            grouping: ChartGrouping::Stacked,
            axis: (0.0, 60.0),
            plot: [61.68, 47.04, 673.2, 344.16],
            boxes: [
                158.64, 293.17, 291.30, 267.39, 423.96, 306.06, 556.62, 275.99, 158.64, 237.32,
                291.30, 172.88, 423.96, 233.02, 556.62, 207.25,
            ],
            ..COLUMNS
        },
        Slide {
            number: 22,
            grouping: ChartGrouping::Stacked,
            view: Some((20, 200, 0)),
            axis: (0.0, 60.0),
            plot: [46.8, 47.04, 673.2, 344.16],
            boxes: [
                525.89, 277.94, 420.39, 244.79, 314.93, 261.66, 209.52, 225.19, 525.90, 234.60,
                420.40, 171.44, 314.93, 204.99, 209.50, 171.87,
            ],
            ..COLUMNS
        },
        Slide {
            number: 24,
            grouping: ChartGrouping::Standard,
            view: Some((20, 20, 0)),
            plot: [61.68, 47.04, 661.92, 344.16],
            boxes: [
                171.93, 195.82, 280.16, 161.07, 388.45, 246.91, 496.78, 204.12, 211.43, 198.97,
                319.60, 188.35, 427.83, 169.68, 536.09, 247.44,
            ],
            ..COLUMNS
        },
    ]);
}

/// Labels of bars stand beside the end of the value: to its left where the box is seen from behind.
#[test]
fn labels_of_bars_stand_beside_their_ends() {
    let bars = Slide {
        bars: true,
        edge: Edge::Left,
        ..COLUMNS
    };
    check(&[
        Slide {
            number: 26,
            plot: [63.36, 46.8, 668.16, 344.16],
            boxes: [
                336.15, 313.22, 506.46, 243.48, 251.00, 173.75, 449.69, 104.02, 194.22, 293.29,
                279.38, 223.56, 392.92, 153.83, 165.84, 84.09,
            ],
            ..bars
        },
        Slide {
            number: 27,
            view: Some((20, 20, 0)),
            plot: [63.36, 46.8, 668.16, 344.16],
            boxes: [
                343.46, 272.99, 477.61, 226.45, 276.40, 159.01, 432.90, 113.82, 231.74, 250.34,
                298.76, 199.62, 388.17, 150.27, 209.34, 84.22,
            ],
            ..bars
        },
        Slide {
            number: 28,
            view: Some((20, 200, 0)),
            plot: [49.44, 46.8, 668.16, 344.16],
            edge: Edge::Right,
            boxes: [
                381.26, 298.16, 244.66, 234.98, 449.60, 193.05, 290.17, 128.44, 495.14, 289.64,
                426.81, 230.70, 335.72, 170.34, 517.98, 126.97,
            ],
            ..bars
        },
        Slide {
            number: 29,
            grouping: ChartGrouping::Stacked,
            axis: (0.0, 60.0),
            plot: [63.36, 46.8, 668.16, 344.16],
            edge: Edge::Middle,
            boxes: [
                164.97, 302.43, 220.77, 233.89, 137.07, 165.34, 202.17, 96.80, 285.87, 302.43,
                425.37, 233.89, 295.17, 165.34, 350.97, 96.80,
            ],
            ..bars
        },
    ]);
}

/// Labels of a line's points stand to their right and those of an area's in the middle of its
/// height, both in the middle of the row's depth.
#[test]
fn labels_of_lines_and_areas_stand_in_the_middle_of_their_rows() {
    let lines = Slide {
        kind: ChartType::Line,
        grouping: ChartGrouping::Standard,
        edge: Edge::Left,
        ..COLUMNS
    };
    let areas = Slide {
        kind: ChartType::Area,
        grouping: ChartGrouping::Standard,
        ..COLUMNS
    };
    check(&[
        Slide {
            number: 30,
            plot: [61.68, 47.04, 661.92, 344.16],
            boxes: [
                151.89, 221.93, 278.88, 165.37, 405.87, 250.21, 532.86, 184.22, 195.33, 236.20,
                322.32, 207.92, 449.31, 170.21, 576.30, 245.62,
            ],
            ..lines
        },
        Slide {
            number: 32,
            view: Some((20, 200, 0)),
            plot: [46.8, 47.04, 661.92, 344.16],
            boxes: [
                542.01, 205.05, 432.27, 143.71, 322.56, 201.57, 212.89, 132.31, 502.14, 282.37,
                392.35, 244.84, 282.58, 199.37, 172.90, 249.28,
            ],
            ..lines
        },
        Slide {
            number: 33,
            plot: [61.68, 47.04, 661.92, 344.16],
            boxes: [
                148.89, 264.35, 275.88, 236.07, 402.87, 278.49, 529.86, 245.50, 192.33, 255.05,
                319.32, 240.91, 446.31, 222.06, 573.30, 259.76,
            ],
            ..areas
        },
        Slide {
            number: 34,
            view: Some((20, 20, 0)),
            plot: [61.68, 47.04, 661.92, 344.16],
            boxes: [
                179.84, 237.87, 288.06, 227.25, 396.33, 276.91, 504.65, 262.27, 219.32, 220.92,
                327.48, 222.35, 435.70, 219.76, 543.95, 265.38,
            ],
            ..areas
        },
        Slide {
            number: 37,
            grouping: ChartGrouping::Stacked,
            axis: (0.0, 60.0),
            plot: [61.68, 47.04, 673.2, 344.16],
            boxes: [
                167.72, 286.30, 300.38, 260.53, 433.04, 299.19, 565.70, 269.12, 167.72, 230.45,
                300.38, 166.01, 433.04, 226.16, 565.70, 200.38,
            ],
            ..areas
        },
    ]);
}

/// The labels lie over everything else of the chart: a column of a row in front hides none.
#[test]
fn labels_lie_over_the_bodies() {
    let (boxes, items) = Slide {
        grouping: ChartGrouping::Standard,
        ..COLUMNS
    }
    .drawn();
    let all = paths(&items);
    let last = &all[all.len() - boxes.len()..];
    assert!(
        last.iter()
            .zip(&boxes)
            .all(|(of_all, label)| of_all.bounds == label.bounds)
    );
}
