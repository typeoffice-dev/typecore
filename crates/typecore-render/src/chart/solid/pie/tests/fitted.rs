//! Labels that find their own place against the bordered boxes PowerPoint 16.114 for Mac drew round them
//! in `testing/powerpoint-probes/chart-3d`, `pie-labels`, `pie-fit` and `pie-wide`.

use std::f64::consts::TAU;

use super::{PX, ROOMY};
use crate::chart::solid::pie::{RADIUS, Seats, stand};
use crate::chart::solid::space::View;

/// A pie of the decks, and where PowerPoint drew its labels.
struct Pie {
    slide: &'static str,
    /// `c:rotX` and `c:perspective`.
    view: (f64, f64),
    /// `c:rotY`.
    turn: f64,
    values: &'static [f64],
    /// The width and the height of each label's box and its middle, pt; none where the label stood
    /// outside its slice.
    boxes: &'static [Option<(f64, f64, f64, f64)>],
}

/// A label stands inside its slice, close to the rim and as far from the one cut as from the other, and
/// on the slice's middle line where the slice is half the pie or more; outside where it finds no room
/// between the cuts. Seen in perspective the labels keep up to 2 pt more from the rim, on both slides
/// that show it.
#[test]
fn a_label_finds_its_place_inside_its_slice() {
    let pies = [
        Pie {
            slide: "pie-labels 1",
            view: (30.0, 30.0),
            turn: 0.0,
            values: &[18.0, 30.0, 12.0, 26.0],
            boxes: &[
                Some((16.14, 15.21, 455.82, 94.60)),
                Some((16.14, 15.21, 510.57, 237.85)),
                Some((16.14, 15.21, 196.32, 231.10)),
                Some((16.14, 15.21, 224.07, 107.35)),
            ],
        },
        Pie {
            slide: "pie-labels 16",
            view: (30.0, 30.0),
            turn: 0.0,
            values: &[18.0, 30.0, 12.0, 26.0],
            boxes: &[
                Some((23.29, 27.41, 442.15, 97.71)),
                Some((23.29, 27.41, 498.40, 235.71)),
                Some((23.29, 27.41, 206.65, 228.21)),
                Some((23.29, 27.41, 241.15, 107.46)),
            ],
        },
        Pie {
            slide: "pie-fit 2",
            view: (90.0, 0.0),
            turn: 0.0,
            values: &[18.0, 30.0, 12.0, 26.0],
            boxes: &[
                Some((23.29, 27.41, 424.15, 114.96)),
                Some((23.29, 27.41, 432.40, 284.46)),
                Some((23.29, 27.41, 280.90, 279.21)),
                Some((23.29, 27.41, 273.40, 135.96)),
            ],
        },
        Pie {
            slide: "pie-fit 4",
            view: (90.0, 0.0),
            turn: 0.0,
            values: &[18.0, 30.0, 12.0, 26.0],
            boxes: &[
                Some((60.20, 15.21, 428.35, 129.85)),
                Some((60.47, 15.21, 437.49, 263.35)),
                Some((66.74, 15.21, 284.62, 262.60)),
                Some((61.76, 15.21, 275.38, 156.85)),
            ],
        },
        Pie {
            slide: "pie-fit 8",
            view: (30.0, 0.0),
            turn: 0.0,
            values: &[18.0, 30.0, 12.0, 26.0],
            boxes: &[
                Some((60.20, 15.21, 473.35, 110.35)),
                Some((60.47, 15.21, 488.48, 243.10)),
                Some((66.74, 15.21, 227.62, 239.35)),
                Some((61.76, 15.21, 211.63, 130.60)),
            ],
        },
        Pie {
            slide: "pie-wide 3",
            view: (90.0, 0.0),
            turn: 40.0,
            values: &[50.0, 50.0],
            boxes: &[
                Some((16.14, 15.21, 448.32, 278.35)),
                Some((16.14, 15.21, 271.32, 127.60)),
            ],
        },
        Pie {
            slide: "pie-wide 8",
            view: (90.0, 0.0),
            turn: 30.0,
            values: &[60.0, 40.0],
            boxes: &[
                Some((60.20, 15.21, 437.35, 263.35)),
                Some((60.47, 15.21, 282.24, 142.60)),
            ],
        },
        Pie {
            slide: "pie-wide 14",
            view: (90.0, 0.0),
            turn: 0.0,
            values: &[90.0, 10.0],
            boxes: &[
                Some((60.20, 15.21, 415.60, 289.60)),
                Some((60.47, 15.21, 325.74, 100.60)),
            ],
        },
        Pie {
            slide: "pie-wide 16",
            view: (90.0, 0.0),
            turn: 200.0,
            values: &[90.0, 10.0],
            boxes: &[
                Some((60.20, 15.21, 368.35, 89.35)),
                Some((60.47, 15.21, 355.74, 318.10)),
            ],
        },
        Pie {
            slide: "pie-wide 18",
            view: (90.0, 0.0),
            turn: 0.0,
            values: &[45.0, 35.0, 20.0],
            boxes: &[
                Some((60.20, 15.21, 454.60, 185.35)),
                Some((60.47, 15.21, 279.99, 259.60)),
                Some((66.74, 15.21, 294.37, 129.85)),
            ],
        },
        Pie {
            slide: "pie-wide 20",
            view: (90.0, 0.0),
            turn: 0.0,
            values: &[100.0],
            boxes: &[Some((60.20, 15.21, 359.35, 318.85))],
        },
        Pie {
            slide: "pie-wide 22",
            view: (30.0, 0.0),
            turn: 30.0,
            values: &[60.0, 40.0],
            boxes: &[
                Some((60.20, 15.21, 489.10, 243.10)),
                Some((60.47, 15.21, 230.49, 117.85)),
            ],
        },
        Pie {
            slide: "pie-wide 24",
            view: (90.0, 0.0),
            turn: 0.0,
            values: &[1.0, 2.0, 2.0, 3.0, 40.0, 52.0],
            boxes: &[
                None,
                None,
                None,
                None,
                Some((23.29, 27.41, 468.40, 229.71)),
                Some((23.29, 27.41, 247.15, 217.71)),
            ],
        },
        Pie {
            slide: "pie-wide 33",
            view: (90.0, 0.0),
            turn: 200.0,
            values: &[1.0, 2.0, 2.0, 3.0, 40.0, 52.0],
            boxes: &[
                None,
                None,
                None,
                None,
                Some((23.29, 27.41, 268.15, 141.96)),
                Some((23.29, 27.41, 463.15, 243.96)),
            ],
        },
        Pie {
            slide: "pie-wide 36",
            view: (30.0, 0.0),
            turn: 45.0,
            values: &[1.0, 2.0, 2.0, 3.0, 40.0, 52.0],
            boxes: &[
                None,
                None,
                None,
                None,
                Some((23.29, 27.41, 457.15, 257.46)),
                Some((23.29, 27.41, 229.90, 114.96)),
            ],
        },
        Pie {
            slide: "pie-wide 39",
            view: (15.0, 0.0),
            turn: 0.0,
            values: &[18.0, 30.0, 12.0, 26.0],
            boxes: &[
                Some((60.20, 15.21, 489.10, 126.85)),
                Some((60.47, 15.21, 507.23, 213.10)),
                Some((66.74, 15.21, 202.87, 210.10)),
                Some((61.76, 15.21, 186.13, 138.10)),
            ],
        },
        Pie {
            slide: "pie-wide 41",
            view: (60.0, 0.0),
            turn: 0.0,
            values: &[18.0, 30.0, 12.0, 26.0],
            boxes: &[
                Some((60.20, 15.21, 433.60, 123.85)),
                Some((60.47, 15.21, 443.49, 253.60)),
                Some((66.74, 15.21, 277.87, 252.10)),
                Some((61.76, 15.21, 267.13, 148.60)),
            ],
        },
    ];
    let [left, top, right, bottom] = ROOMY.map(|at| at * PX);
    let mut misses = Vec::new();
    for pie in &pies {
        let view = View {
            rot_x: pie.view.0,
            rot_y: 0.0,
            right_angle: false,
            perspective: pie.view.1,
            depth_percent: 100.0,
            height_percent: None,
        };
        let (space, thickness) = stand(&view, (left, top, right - left, bottom - top), 0.0);
        let seats = Seats::of(&space, thickness);
        let total: f64 = pie.values.iter().sum();
        let mut start = pie.turn.to_radians();
        for (index, (value, want)) in pie.values.iter().zip(pie.boxes).enumerate() {
            let end = start + TAU * value / total;
            let fit = seats.of_slice([RADIUS; 2], (start, end)).fit;
            start = end;
            // The size of the labels the decks show outside.
            let (w, h, x, y) = want.unwrap_or((18.22, 27.41, 0.0, 0.0));
            let got = fit
                .expect("a face seen")
                .place((w * PX / 2.0, h * PX / 2.0))
                .map(|at| (at.0 / PX, at.1 / PX));
            let off = match (got, want) {
                (Some(got), Some(_)) => libm::hypot(got.0 - x, got.1 - y),
                (None, None) => 0.0,
                _ => f64::INFINITY,
            };
            if off > if pie.view.1 > 0.0 { 2.9 } else { 1.5 } {
                misses.push(format!(
                    "{} slice {index}: {got:.2?}, PowerPoint {want:.2?}",
                    pie.slide
                ));
            }
        }
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}
