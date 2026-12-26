//! Where the names of a 3D chart's axes stand as PowerPoint 16.114 for Mac wrote them on the
//! slides of `testing/powerpoint-probes/chart-3d`, `rooms`, in the plots it drew there.

use typecore_draw::Point;
use typecore_text::drawn::label::Anchor;

use super::letters::{Faces, PX};
use super::turned::{FRAME, LONG, LONG_SERIES, Slide, WITHIN, chart, rows, slide, stated};
use crate::chart::common::axis::axis_text;
use crate::chart::rig::Rig;
use crate::chart::scale::Rect;
use crate::chart::solid::leans;

/// The numbers of a reading, groups of `N` with commas between.
pub(super) fn read<const N: usize>(stated: &str) -> Vec<[f64; N]> {
    stated
        .split(", ")
        .filter(|group| !group.is_empty())
        .map(|group| {
            let numbers: Vec<f64> = group
                .split(' ')
                .map(|n| n.parse().expect("a number"))
                .collect();
            numbers.try_into().expect("a whole group")
        })
        .collect()
}

#[test]
fn the_names_of_a_leaning_axis_stand_clear_of_it() {
    // Each slide's plot, left, top, right and bottom, and the left end, the right end and the
    // baseline of the names of the values, of the categories and of the series in rows, pt on the
    // slide.
    let slides: [(Slide, &str, [&str; 3]); 10] = [
        (
            slide(1, 30, 51),
            "61.68 47.04 673.20 344.16",
            [
                "224.90 229.97 214.08, 219.82 229.89 179.04, 219.80 229.87 144.00, 219.79 229.86 108.96, 219.77 229.84 73.68",
                "259.58 271.65 246.48, 312.01 324.08 278.88, 364.48 376.55 311.28, 416.98 429.05 343.68",
                "",
            ],
        ),
        (
            slide(7, 60, 38),
            "64.80 47.04 673.20 358.08",
            [
                "205.57 210.64 180.48, 200.47 210.54 159.36, 200.44 210.51 138.24, 200.41 210.48 116.88, 200.38 210.45 95.76",
                "228.38 240.45 202.80, 293.73 305.80 246.96, 359.10 371.17 291.12, 424.48 436.55 335.52",
                "",
            ],
        ),
        (
            slide(17, 30, 300).named(LONG),
            "61.68 47.04 606.24 358.08",
            [
                "218.02 223.09 343.68, 212.94 223.01 305.28, 212.93 223.00 266.64, 212.91 222.98 228.24, 212.90 222.97 189.84",
                "310.98 364.96 340.80, 349.85 404.12 306.96, 388.70 449.68 273.36, 427.52 483.01 239.76",
                "",
            ],
        ),
        (
            slide(18, 30, 40).sized(18, "Calibri"),
            "77.28 51.84 673.20 329.28",
            [
                "199.62 208.74 222.00, 190.47 208.60 187.68, 190.46 208.58 153.60, 190.44 208.56 119.28, 190.42 208.54 84.96",
                "247.37 268.49 262.56, 312.42 333.55 289.92, 377.51 398.64 317.28, 442.64 463.77 344.64",
                "",
            ],
        ),
        (
            slide(19, 30, 60).sized(18, "Calibri"),
            "79.20 51.84 673.20 353.04",
            [
                "245.63 254.75 216.48, 236.49 254.62 181.44, 236.48 254.60 146.40, 236.47 254.59 111.36, 236.45 254.58 76.32",
                "250.30 271.43 233.76, 290.18 311.30 268.32, 330.08 351.21 302.88, 370.02 391.14 337.68",
                "",
            ],
        ),
        (
            slide(23, 30, 60).sized(18, "Arial"),
            "80.88 50.88 673.20 354.00",
            [
                "246.70 256.71 217.20, 236.68 256.69 181.68, 236.66 256.67 146.16, 236.65 256.66 110.88, 236.64 256.65 75.36",
                "249.99 274.00 234.48, 289.94 313.94 269.04, 329.91 353.92 303.84, 369.91 393.92 338.40",
                "",
            ],
        ),
        (
            rows(32, 20, 20).of(LONG_SERIES),
            "61.68 47.04 599.52 344.16",
            [
                "75.91 80.98 293.04, 70.82 80.89 250.80, 70.80 80.87 208.80, 70.78 80.85 166.56, 70.76 80.83 124.56",
                "135.24 147.31 312.48, 236.91 248.98 325.20, 338.62 350.69 337.92, 440.37 452.44 350.64",
                "526.28 585.19 326.40, 563.18 635.09 291.60",
            ],
        ),
        (
            rows(35, 20, 340).of(LONG_SERIES),
            "120.48 47.04 673.20 344.16",
            [
                "138.28 143.35 272.88, 133.18 143.25 231.36, 133.16 143.23 189.60, 133.14 143.21 148.08, 133.12 143.19 106.32",
                "273.43 285.50 350.64, 376.82 388.89 337.68, 480.16 492.23 324.72, 583.46 595.53 311.76",
                "138.95 197.86 326.16, 88.65 160.56 290.64",
            ],
        ),
        (
            rows(43, 20, 110).titled(),
            "46.80 47.04 584.40 323.76",
            [
                "471.97 477.04 207.12, 471.98 482.05 174.48, 471.99 482.06 141.60, 472.01 482.08 108.72, 472.02 482.09 75.84",
                "457.92 469.99 221.76, 427.03 439.10 251.04, 396.11 408.18 280.08, 365.15 377.22 309.12",
                "206.45 216.52 320.64, 291.59 301.66 331.44",
            ],
        ),
        (
            rows(45, 20, 290).titled(),
            "82.32 47.04 584.40 323.76",
            [
                "176.92 181.99 303.36, 171.84 181.91 269.28, 171.82 181.89 235.20, 171.81 181.88 201.12, 171.80 181.87 167.04",
                "381.54 393.61 309.84, 411.47 423.54 281.52, 441.36 453.43 253.44, 471.23 483.30 225.12",
                "309.92 319.99 331.44, 227.62 237.69 321.12",
            ],
        ),
    ];
    let mut misses = Vec::new();
    for (slide, plot, names) in slides {
        let [left, top, right, foot] = read::<4>(plot)[0];
        let plot = Rect::new(
            (left - FRAME.0) * PX,
            (top - FRAME.1) * PX,
            (right - left) * PX,
            (foot - top) * PX,
        );
        let (size, face) = slide.text;
        let (text, title) = (stated(size, face), stated(10, "Arial"));
        let data = chart(&slide, &text, &title);
        Rig::default().with_text(&data, &Faces, None, |chart| {
            let leans = leans(chart, plot).expect("a box").expect("a box");
            let axes = [
                (Some(leans.upright), chart.value_axis.as_ref()),
                (Some(leans.level), chart.category_axis.as_ref()),
                (leans.receding, chart.series_axis.as_ref()),
            ];
            for (axis, ((lean, stated), names)) in axes.into_iter().zip(names).enumerate() {
                let names = read::<3>(names);
                let Some(lean) = lean else {
                    assert!(names.is_empty(), "slide {}: no axis {axis}", slide.number);
                    continue;
                };
                let text = axis_text(chart, stated).expect("a text");
                for (k, [from, to, baseline]) in names.iter().copied().enumerate() {
                    // The values stand at the ends of the axis and between, the names in slots.
                    let share = if axis == 0 {
                        k as f64 / (names.len() - 1) as f64
                    } else {
                        (k as f64 + 0.5) / names.len() as f64
                    };
                    let along = |a: f64, b: f64| a + (b - a) * share;
                    let p = Point {
                        x: along(lean.from.x, lean.to.x),
                        y: along(lean.from.y, lean.to.y),
                    };
                    let width = (to - from) * PX;
                    let ((x, y), anchor) = lean.name(&text, (width, 1), p);
                    let start = match anchor {
                        Anchor::Start => x,
                        Anchor::Middle => x - width / 2.0,
                        Anchor::End => x - width,
                    };
                    let off = (start / PX + FRAME.0 - from, y / PX + FRAME.1 - baseline);
                    if off.0.abs() > WITHIN || off.1.abs() > WITHIN {
                        let number = slide.number;
                        misses.push(format!("slide {number} axis {axis} name {k}: {off:.2?}"));
                    }
                }
            }
        });
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}
