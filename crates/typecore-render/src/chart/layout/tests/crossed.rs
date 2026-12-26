//! The rooms the axes of a 3D chart take where one crosses another off its low end, runs from its
//! far end or names its ticks away from itself, and where their names stand, as PowerPoint 16.114
//! for Mac drew them on the slides of `testing/powerpoint-probes/chart-3d`, `axes`.

use typecore_draw::Point;
use typecore_model::chart::{AxisCrosses, ChartAxis, ChartData, TickLabelPosition};
use typecore_text::drawn::label::Anchor;

use super::letters::{Faces, PX};
use super::turned::{FRAME, Slide, WITHIN, chart, compare, on_slide, rows, stated};
use super::turned_names::read;
use crate::chart::common::axis::axis_text;
use crate::chart::context::Chart;
use crate::chart::layout::chart_layout;
use crate::chart::rig::Rig;
use crate::chart::scale::Rect;
use crate::chart::solid::{Lean, leans};

/// What a slide's chart states of its axes.
pub(super) type Change = for<'c, 'a> fn(&'c mut ChartData<'a>);

/// The slide, its change, the box its plot is drawn as (left, top, right and bottom, pt), and the left
/// end and the baseline of the names of the values, the categories and the series, empty where the
/// slide shows none.
pub(super) type Read = (Slide, Change, &'static str, [&'static str; 3]);

pub(super) fn category<'c, 'a>(chart: &'c mut ChartData<'a>) -> &'c mut ChartAxis<'a> {
    chart.category_axis.as_mut().expect("a category axis")
}

pub(super) fn value<'c, 'a>(chart: &'c mut ChartData<'a>) -> &'c mut ChartAxis<'a> {
    chart.value_axis.as_mut().expect("a value axis")
}

pub(super) fn series<'c, 'a>(chart: &'c mut ChartData<'a>) -> &'c mut ChartAxis<'a> {
    chart.series_axis.as_mut().expect("a series axis")
}

pub(super) fn each(chart: &mut ChartData<'_>, change: fn(&mut ChartAxis<'_>)) {
    change(category(chart));
    change(value(chart));
    change(series(chart));
}

/// How far the names of an axis that `lean`s stand from the ones `names` states, one line a miss.
fn misses_along(
    chart: &Chart<'_, '_>,
    what: &str,
    (lean, axis): (Lean, Option<&ChartAxis<'_>>),
    (texts, names): (&[String], &str),
    in_slots: bool,
) -> Vec<String> {
    let text = axis_text(chart, axis).expect("a text");
    let names = read::<2>(names);
    assert_eq!(names.len(), texts.len(), "{what}");
    let turned = axis.and_then(|a| a.reverse_order) == Some(true);
    let mut misses = Vec::new();
    for (k, (name, [from, baseline])) in texts.iter().zip(names).enumerate() {
        let share = if in_slots {
            (k as f64 + 0.5) / texts.len() as f64
        } else {
            k as f64 / (texts.len() - 1) as f64
        };
        let share = if turned { 1.0 - share } else { share };
        let along = |a: f64, b: f64| a + (b - a) * share;
        let p = Point {
            x: along(lean.from.x, lean.to.x),
            y: along(lean.from.y, lean.to.y),
        };
        let width = chart.measure(&text.look, name);
        let ((x, y), anchor) = lean.name(&text, (width, 1), p);
        let start = match anchor {
            Anchor::Start => x,
            Anchor::Middle => x - width / 2.0,
            Anchor::End => x - width,
        };
        let off = (start / PX + FRAME.0 - from, y / PX + FRAME.1 - baseline);
        if off.0.abs() > WITHIN || off.1.abs() > WITHIN {
            misses.push(format!("{what} {name}: {off:.2?}"));
        }
    }
    misses
}

/// Checks the plot of each slide, and the names of its axes in the box PowerPoint drew.
pub(super) fn check(slides: &[Read]) {
    let mut misses = Vec::new();
    for (slide, change, plot, names) in slides {
        let number = slide.number;
        let (size, face) = slide.text;
        let (text, title) = (stated(size, face), stated(10, "Arial"));
        let mut data = chart(slide, &text, &title);
        change(&mut data);
        let drawn = read::<4>(plot)[0];
        Rig::default().with_text(&data, &Faces, None, |chart| {
            let layout = chart_layout(chart, FRAME.2 * PX, FRAME.3 * PX).expect("a layout");
            compare(
                &format!("slide {number}"),
                on_slide(layout.plot),
                drawn,
                &mut misses,
            );
            let [left, top, right, foot] = drawn;
            let plot = Rect::new(
                (left - FRAME.0) * PX,
                (top - FRAME.1) * PX,
                (right - left) * PX,
                (foot - top) * PX,
            );
            let leans = leans(chart, plot).expect("a box").expect("a box");
            let least = data.value_axis.as_ref().and_then(|a| a.min).unwrap_or(0.0);
            let ticks: Vec<String> = (0..)
                .map(|k| least + 10.0 * f64::from(k))
                .take_while(|tick| *tick <= 40.0)
                .map(|tick| format!("{tick}"))
                .collect();
            let series: Vec<String> = slide.series.iter().map(|&s| s.to_owned()).collect();
            let axes = [
                (leans.upright, &data.value_axis, &ticks, false),
                (leans.level, &data.category_axis, &data.categories, true),
                (
                    leans.receding.expect("an axis into the depth"),
                    &data.series_axis,
                    &series,
                    true,
                ),
            ];
            for ((lean, axis, texts, in_slots), read) in axes.into_iter().zip(*names) {
                if read.is_empty() {
                    continue;
                }
                misses.extend(misses_along(
                    chart,
                    &format!("slide {number}"),
                    (lean, axis.as_ref()),
                    (texts, read),
                    in_slots,
                ));
            }
        });
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}

#[test]
fn the_axes_of_a_box_stand_where_they_cross() {
    let slides: [Read; 18] = [
        (
            rows(2, 20, 30),
            |c| category(c).reverse_order = Some(true),
            "46.80 47.04 658.32 344.16",
            [
                "605.34 278.88, 605.36 241.68, 605.38 204.24, 605.40 166.80, 605.42 129.60",
                "433.88 348.00, 339.32 329.28, 244.81 310.56, 150.36 292.08",
                "509.51 342.72, 563.99 310.32",
            ],
        ),
        (
            rows(3, 20, 210),
            |c| category(c).reverse_order = Some(true),
            "46.80 47.04 673.20 344.16",
            [
                "99.13 268.08, 94.04 231.12, 94.02 194.16, 94.00 157.20, 93.98 120.24",
                "155.37 291.12, 251.00 310.08, 346.68 329.04, 442.43 348.00",
                "574.14 309.60, 518.99 342.48",
            ],
        ),
        (
            rows(5, 20, 30),
            |c| value(c).reverse_order = Some(true),
            "61.68 60.96 673.20 358.08",
            [
                "109.50 133.44, 104.45 170.88, 104.47 208.32, 104.49 245.52, 104.51 282.96",
                "274.47 64.80, 368.88 83.28, 463.35 102.00, 557.88 120.48",
                "146.35 102.24, 200.97 70.08",
            ],
        ),
        (
            rows(6, 20, 210),
            |c| value(c).reverse_order = Some(true),
            "46.80 60.96 673.20 358.08",
            [
                "615.92 144.48, 615.90 181.44, 615.88 218.16, 615.86 255.12, 615.84 292.08",
                "552.87 121.44, 457.16 102.48, 361.51 83.76, 265.92 64.80",
                "191.50 70.32, 136.19 102.96",
            ],
        ),
        (
            rows(8, 20, 30),
            |c| series(c).reverse_order = Some(true),
            "61.68 47.04 673.20 344.16",
            [
                "109.58 269.04, 104.49 231.60, 104.47 194.16, 104.45 156.96, 104.43 119.52",
                "165.28 292.08, 259.73 310.56, 354.23 329.28, 448.79 348.00",
                "578.90 310.32, 524.42 342.72",
            ],
        ),
        (
            rows(9, 20, 210),
            |c| series(c).reverse_order = Some(true),
            "46.80 47.04 673.20 344.16",
            [
                "615.84 278.16, 615.86 241.20, 615.88 204.24, 615.90 167.28, 615.92 130.56",
                "442.43 348.00, 346.68 329.04, 251.00 310.08, 155.37 291.12",
                "518.99 342.48, 574.14 309.60",
            ],
        ),
        (
            rows(10, 20, 30),
            |c| each(c, |axis| axis.reverse_order = Some(true)),
            "46.80 60.96 658.32 358.08",
            [
                "605.42 143.52, 605.40 180.72, 605.38 218.16, 605.36 255.60, 605.34 292.80",
                "542.96 120.48, 448.43 102.00, 353.96 83.28, 259.55 64.80",
                "186.06 70.08, 131.43 102.24",
            ],
        ),
        (
            rows(12, 20, 30),
            |c| category(c).crosses = Some(AxisCrosses::Max),
            "61.68 60.96 673.20 344.40",
            [
                "115.14 271.20, 110.05 236.16, 110.03 201.36, 110.01 166.56, 109.99 131.76",
                "276.46 64.32, 368.71 82.56, 461.02 100.56, 553.39 118.80",
                "520.73 343.44, 573.97 311.76",
            ],
        ),
        (
            rows(14, 20, 30),
            |c| value(c).crosses = Some(AxisCrosses::Max),
            "46.80 47.04 658.32 344.16",
            [
                "605.34 278.88, 605.36 241.68, 605.38 204.24, 605.40 166.80, 605.42 129.60",
                "150.36 292.08, 244.81 310.56, 339.32 329.28, 433.88 348.00",
                "509.51 342.72, 563.99 310.32",
            ],
        ),
        (
            rows(16, 20, 30),
            |c| series(c).crosses = Some(AxisCrosses::Max),
            "61.68 60.72 673.20 344.16",
            [
                "115.14 270.72, 110.05 235.92, 110.03 201.12, 110.01 166.32, 109.99 131.52",
                "169.76 293.76, 262.05 312.00, 354.40 330.24, 446.80 348.48",
                "151.29 100.80, 204.67 69.36",
            ],
        ),
        (
            rows(18, 20, 30),
            |c| category(c).crosses_at = Some(20.0),
            "61.68 47.04 673.20 344.40",
            [
                "109.48 269.04, 104.39 231.84, 104.37 194.40, 104.35 156.96, 104.33 119.52",
                "165.17 217.44, 259.67 235.92, 354.23 254.64, 448.84 273.36",
                "524.49 342.96, 578.99 310.56",
            ],
        ),
        (
            rows(20, 20, 30),
            |c| {
                each(c, |axis| {
                    axis.tick_label_position = Some(TickLabelPosition::Low)
                })
            },
            "61.68 47.04 673.20 344.16",
            [
                "109.58 269.04, 104.49 231.60, 104.47 194.16, 104.45 156.96, 104.43 119.52",
                "165.28 292.08, 259.73 310.56, 354.23 329.28, 448.79 348.00",
                "524.42 342.72, 578.90 310.32",
            ],
        ),
        (
            rows(21, 20, 210),
            |c| {
                each(c, |axis| {
                    axis.tick_label_position = Some(TickLabelPosition::Low)
                })
            },
            "46.80 47.04 658.32 344.16",
            [
                "605.34 278.88, 605.36 241.68, 605.38 204.24, 605.40 166.80, 605.42 129.60",
                "433.88 348.00, 339.32 329.28, 244.81 310.56, 150.36 292.08",
                "563.99 310.32, 509.51 342.72",
            ],
        ),
        (
            rows(23, 20, 30),
            |c| {
                each(c, |axis| {
                    axis.tick_label_position = Some(TickLabelPosition::High)
                })
            },
            "46.80 60.96 658.32 358.08",
            [
                "605.34 292.80, 605.36 255.60, 605.38 218.16, 605.40 180.72, 605.42 143.52",
                "259.55 64.80, 353.96 83.28, 448.43 102.00, 542.96 120.48",
                "131.43 102.24, 186.06 70.08",
            ],
        ),
        (
            rows(24, 20, 210),
            |c| {
                each(c, |axis| {
                    axis.tick_label_position = Some(TickLabelPosition::High)
                })
            },
            "61.68 60.96 673.20 358.08",
            [
                "109.58 282.96, 104.49 245.52, 104.47 208.32, 104.45 170.88, 104.43 133.44",
                "557.88 120.48, 463.35 102.00, 368.88 83.28, 274.47 64.80",
                "200.97 70.08, 146.35 102.24",
            ],
        ),
        (
            rows(42, 20, 30),
            |c| value(c).min = Some(-40.0),
            "64.80 47.04 673.20 344.40",
            [
                "103.51 269.28, 103.50 250.56, 103.50 231.84, 103.49 213.12, 111.61 194.40, 106.53 175.68, 106.52 156.96, 106.51 138.24, 106.50 119.52",
                "167.21 217.44, 261.47 235.92, 355.78 254.64, 450.15 273.12",
                "525.62 267.84, 579.99 235.68",
            ],
        ),
        (
            rows(43, 20, 210),
            |c| value(c).min = Some(-40.0),
            "46.80 47.04 673.20 344.40",
            [
                "615.94 278.40, 615.95 259.92, 615.96 241.44, 615.97 222.96, 615.98 204.48, 615.99 186.00, 616.00 167.52, 616.01 149.04, 616.02 130.56",
                "442.48 274.08, 346.68 255.12, 250.94 236.40, 155.26 217.44",
                "574.27 235.92, 519.08 268.56",
            ],
        ),
        (
            rows(45, 20, 30),
            |c| {
                value(c).min = Some(-40.0);
                category(c).tick_label_position = Some(TickLabelPosition::Low);
            },
            "64.80 47.04 673.20 344.16",
            [
                "103.61 269.04, 103.60 250.32, 103.59 231.60, 103.58 212.88, 111.70 194.16, 106.62 175.44, 106.61 156.72, 106.60 138.00, 106.59 119.28",
                "167.32 292.08, 261.52 310.80, 355.78 329.52, 450.10 348.00",
                "525.56 267.84, 579.90 235.44",
            ],
        ),
    ];
    check(&slides);
}
