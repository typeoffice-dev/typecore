//! The labels of 3D pies against the bordered boxes PowerPoint 16.114 for Mac drew round them in
//! `testing/powerpoint-probes/chart-3d`, `pie-labels`.

use typecore_model::chart::{
    ChartData, ChartDataLabels, ChartType, ChartView3d, LabelPosition, ShapeLook,
};

use crate::chart::layout::chart_layout;
use crate::chart::rig::{Rig, chart_data, line, series, stroked};
use crate::chart::scale::Rect;
use crate::chart::solid::pie_chart;

mod fitted;

/// px of a pt.
const PX: f64 = 4.0 / 3.0;
/// The plot of a pie whose labels stand inside it, and of one that keeps room for them, pt.
const WHOLE: [f64; 4] = [46.8, 46.8, 673.2, 358.08];
const ROOMY: [f64; 4] = [87.36, 67.68, 632.64, 337.2];

/// A slide of the deck, and where PowerPoint drew the labels of its four slices.
struct Slide {
    number: usize,
    position: LabelPosition,
    /// `c:rotX`, `c:rotY` and `c:perspective`.
    view: (i32, u32, u32),
    plot: [f64; 4],
    /// The middle of each label's box, pt.
    boxes: [(f64, f64); 4],
}

/// The pie of the deck, its labels, bordered, at `position`, seen from `view`.
fn pie<'a>(
    position: Option<LabelPosition>,
    (rot_x, rot_y, perspective): (i32, u32, u32),
    look: ShapeLook<'a>,
) -> ChartData<'a> {
    let mut one = series(&[18.0, 30.0, 12.0, 26.0], "E04040");
    one.data_labels = Some(ChartDataLabels {
        show_value: Some(true),
        position,
        look,
        ..ChartDataLabels::default()
    });
    let mut data = chart_data(ChartType::Pie, vec![one]);
    data.three_d = true;
    data.view_3d = Some(ChartView3d {
        rotation_x: Some(rot_x),
        rotation_y: Some(rot_y),
        right_angle_axes: Some(false),
        perspective: Some(perspective),
        ..ChartView3d::default()
    });
    data
}

/// Checks the middles of the labels' boxes of `slides` to `within` pt.
fn check(slides: &[Slide], within: f64) {
    let border =
        line(r#"<a:ln w="3175"><a:solidFill><a:srgbClr val="FF00FF"/></a:solidFill></a:ln>"#);
    let mut misses = Vec::new();
    for slide in slides {
        let look = ShapeLook {
            line: Some(&border),
            ..ShapeLook::default()
        };
        let data = pie(Some(slide.position), slide.view, look);
        let [left, top, right, bottom] = slide.plot.map(|at| at * PX);
        let items = Rig::default().with(&data, |chart| {
            pie_chart(
                chart,
                (left, top, right - left, bottom - top),
                (720.0 * PX, 405.0 * PX),
                [None; 2],
            )
            .expect("a pie")
        });
        let got: Vec<(f64, f64)> = stroked(&items, "FF00FF")
            .iter()
            .map(|b| b.bounds)
            .map(|b| ((b.x + b.width / 2.0) / PX, (b.y + b.height / 2.0) / PX))
            .collect();
        assert_eq!(got.len(), 4, "slide {}", slide.number);
        for (got, want) in got.iter().zip(slide.boxes) {
            let off = libm::hypot(got.0 - want.0, got.1 - want.1);
            if off > within {
                misses.push(format!(
                    "slide {}: {got:.2?}, PowerPoint {want:.2?}, {off:.2} pt off",
                    slide.number
                ));
            }
        }
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}

/// A label at `ctr` stands on the middle of its slice, whatever the pie's tilt and turn.
#[test]
fn labels_at_the_centre_stand_on_the_middle_of_their_slices() {
    let slide = |number, view, boxes| Slide {
        number,
        position: LabelPosition::Ctr,
        view,
        plot: WHOLE,
        boxes,
    };
    check(
        &[
            slide(
                3,
                (30, 0, 30),
                [
                    (430.96, 106.69),
                    (449.91, 195.68),
                    (265.21, 191.66),
                    (263.71, 117.04),
                ],
            ),
            slide(
                6,
                (10, 0, 30),
                [
                    (440.77, 118.28),
                    (467.13, 143.80),
                    (247.30, 142.59),
                    (249.83, 121.13),
                ],
            ),
            slide(
                7,
                (75, 0, 30),
                [
                    (405.60, 137.65),
                    (411.47, 250.46),
                    (305.47, 245.90),
                    (298.99, 152.17),
                ],
            ),
        ],
        1.2,
    );
}

/// The box of a label at `inEnd` reaches out toward the rim, and that of one at `outEnd` in toward
/// it, on the near half toward the foot of the disc's side.
#[test]
fn labels_at_the_ends_reach_toward_the_rim() {
    let slide = |number, position, view, plot, boxes| Slide {
        number,
        position,
        view,
        plot,
        boxes,
    };
    let (inside, outside) = (LabelPosition::InEnd, LabelPosition::OutEnd);
    check(
        &[
            slide(
                4,
                inside,
                (30, 0, 30),
                WHOLE,
                [
                    (482.12, 76.28),
                    (538.38, 241.40),
                    (169.71, 234.45),
                    (189.19, 92.77),
                ],
            ),
            slide(
                9,
                inside,
                (10, 0, 30),
                WHOLE,
                [
                    (497.46, 109.99),
                    (580.33, 158.18),
                    (126.07, 155.95),
                    (166.24, 114.44),
                ],
            ),
            slide(
                10,
                inside,
                (75, 0, 30),
                WHOLE,
                [
                    (442.00, 92.38),
                    (453.31, 295.70),
                    (260.37, 288.18),
                    (250.26, 118.94),
                ],
            ),
            slide(
                5,
                outside,
                (30, 0, 30),
                ROOMY,
                [
                    (490.73, 79.43),
                    (540.42, 301.68),
                    (168.37, 293.78),
                    (183.26, 98.83),
                ],
            ),
            slide(
                12,
                outside,
                (10, 0, 30),
                ROOMY,
                [
                    (505.46, 118.56),
                    (584.47, 242.86),
                    (122.49, 239.33),
                    (161.10, 123.68),
                ],
            ),
            slide(
                15,
                outside,
                (30, 0, 0),
                ROOMY,
                [
                    (507.28, 85.83),
                    (518.82, 312.73),
                    (189.68, 306.55),
                    (167.12, 111.74),
                ],
            ),
        ],
        1.7,
    );
}

/// A pie whose labels may stand outside it keeps room for them, the same share of its plot's width
/// and height whatever they say; one whose labels stand inside keeps none.
#[test]
fn a_pie_keeps_room_for_the_labels_outside_it() {
    let rig = Rig::default();
    let plot = |position| {
        let data = pie(position, (30, 0, 30), ShapeLook::default());
        rig.with(&data, |chart| {
            chart_layout(chart, 648.0 * PX, 333.0 * PX)
                .expect("a layout")
                .plot
        })
    };
    let near = |got: Rect, want: [f64; 4]| {
        let got = [got.x, got.y, got.x + got.w, got.y + got.h].map(|at| at / PX + 36.0);
        got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.5)
    };
    assert!(near(plot(Some(LabelPosition::Ctr)), WHOLE));
    for position in [
        None,
        Some(LabelPosition::BestFit),
        Some(LabelPosition::OutEnd),
    ] {
        assert!(near(plot(position), ROOMY), "{position:?}");
    }
}
