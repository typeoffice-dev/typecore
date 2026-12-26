//! Labels outside the slices of a flat pie of 134.69 pt against the boxes PowerPoint 16.114 for Mac drew
//! round them in `testing/powerpoint-probes/chart-3d`, `outside` and `crowded`.

use super::{LabelBox, MOST, OVER, Outside, beside, spread};
use crate::chart::label_place::Rim;

/// px of a pt, and the pie's radius, px.
const PX: f64 = 4.0 / 3.0;
const RADIUS: f64 = 134.69 * PX;
/// The slides' size, px, and the pie's middle on them.
const FRAME: (f64, f64) = (960.0, 540.0);
const MIDDLE: (f64, f64) = (480.0, 270.0);

/// A label: the middle of its slice, degrees clockwise from straight up, the width and the height of its
/// box and the middle of the box from the pie's, pt.
type Read = (f64, (f64, f64), (f64, f64));

/// What the label of a slice whose middle runs at `angle` degrees stands against.
fn at(angle: f64) -> Outside {
    let angle = angle.to_radians();
    let way = (libm::sin(angle), -libm::cos(angle));
    let rim = Rim {
        middle: MIDDLE,
        half: (RADIUS, RADIUS),
    };
    Outside {
        rims: [rim; 2],
        from: (MIDDLE.0 + RADIUS * way.0, MIDDLE.1 + RADIUS * way.1),
        way,
    }
}

fn half((width, height): (f64, f64)) -> (f64, f64) {
    (width / 2.0 * PX, height / 2.0 * PX)
}

/// How far `middle`, px on the slide, is from `want`, pt from the pie's middle.
fn off(middle: (f64, f64), want: (f64, f64)) -> f64 {
    let (x, y) = ((middle.0 - MIDDLE.0) / PX, (middle.1 - MIDDLE.1) / PX);
    libm::hypot(x - want.0, y - want.1)
}

/// The label of a slice whose middle runs at `angle` degrees, with the box it has alone.
fn alone(angle: f64, size: (f64, f64)) -> (Outside, LabelBox) {
    let (stands, half) = (at(angle), half(size));
    let middle = stands.alone(half);
    (stands, LabelBox { middle, half })
}

/// The boxes of `labels` once they are kept apart.
fn boxes(labels: &[(Outside, LabelBox)], taken: &[LabelBox]) -> Vec<LabelBox> {
    labels
        .iter()
        .zip(spread(labels, taken, FRAME))
        .map(|((_, alone), to)| LabelBox {
            middle: to.map_or(alone.middle, |(middle, _)| middle),
            half: alone.half,
        })
        .collect()
}

/// How many pairs of `boxes` lie over one another.
fn pairs(boxes: &[LabelBox]) -> usize {
    (0..boxes.len())
        .map(|k| {
            boxes[..k]
                .iter()
                .filter(|other| beside(boxes[k], **other) >= OVER.0)
                .count()
        })
        .sum()
}

/// `outside`: a label alone hangs by its corner off the middle line of its slice, and stands with its
/// middle on that line where it runs nearly straight up, down or across.
///
/// At 16.2 degrees off the upright PowerPoint does either: on slides 94 and 98 the middle of the box is
/// on the line, on slide 35 of `crowded`, with the same two slices and sizes, its corner. The place here
/// is 5 and 30 pt from those of slides 94 and 98.
#[test]
fn a_label_alone_stands_close_to_its_slice() {
    let read: [(u32, Read); 20] = [
        (3, (13.8, (18.2, 27.4), (36.5, -147.9))),
        (5, (25.8, (18.2, 27.4), (69.5, -137.4))),
        (8, (43.8, (18.2, 27.4), (104.0, -112.7))),
        (9, (49.8, (18.2, 27.4), (113.7, -102.2))),
        (10, (55.8, (18.2, 27.4), (122.7, -90.9))),
        (14, (79.8, (18.2, 27.4), (145.2, -26.4))),
        (16, (91.8, (18.2, 27.4), (146.0, 4.3))),
        (18, (151.8, (18.2, 27.4), (74.0, 134.8))),
        (20, (211.8, (18.2, 27.4), (-81.3, 130.3))),
        (22, (271.8, (18.2, 27.4), (-145.8, -4.7))),
        (24, (331.8, (18.2, 27.4), (-73.8, -134.4))),
        (30, (31.8, (60.2, 15.2), (102.5, -124.0))),
        (33, (49.8, (60.2, 15.2), (134.7, -96.3))),
        (36, (67.8, (60.2, 15.2), (157.2, -59.5))),
        (40, (91.8, (60.2, 15.2), (167.0, 4.2))),
        (45, (316.8, (60.2, 15.2), (-124.0, -107.5))),
        (48, (31.8, (11.1, 15.2), (77.9, -124.0))),
        (52, (91.8, (11.1, 15.2), (142.4, 4.2))),
        (56, (46.8, (15.1, 25.0), (107.7, -106.4))),
        (62, (49.0, (60.2, 15.2), (133.2, -97.8))),
    ];
    for (slide, (angle, size, want)) in read {
        let off = off(alone(angle, size).1.middle, want);
        assert!(off < 1.1, "slide {slide}: {off:.2} pt off");
    }
}

/// `crowded`: of two labels that would lie over one another the one that needs the shorter line moves
/// along the middle of its slice, the other stays.
#[test]
fn labels_that_would_lie_over_one_another_are_taken_apart() {
    let (tall, wide) = ((18.2, 27.4), (60.2, 15.2));
    let read: [(u32, [Read; 2]); 6] = [
        (
            2,
            [(48.6, tall, (111.5, -104.4)), (55.8, tall, (133.2, -81.2))],
        ),
        (
            4,
            [(138.6, tall, (113.0, 110.8)), (145.8, tall, (86.0, 127.3))],
        ),
        (
            6,
            [
                (228.6, tall, (-112.0, 104.1)),
                (235.8, tall, (-133.0, 81.6)),
            ],
        ),
        (
            8,
            [
                (318.6, tall, (-112.8, -110.4)),
                (325.8, tall, (-85.8, -126.9)),
            ],
        ),
        (
            12,
            [(138.6, wide, (120.5, 110.0)), (145.8, wide, (120.6, 129.5))],
        ),
        (
            16,
            [
                (318.6, wide, (-121.0, -110.5)),
                (325.8, wide, (-120.9, -129.3)),
            ],
        ),
    ];
    for (slide, labels) in read {
        let stands = labels.map(|(angle, size, _)| alone(angle, size));
        assert_eq!(pairs(&stands.map(|(_, alone)| alone)), 1, "slide {slide}");
        let got = boxes(&stands, &[]);
        assert_eq!(pairs(&got), 0, "slide {slide}");
        for (got, (_, _, want)) in got.iter().zip(labels) {
            let off = off(got.middle, want);
            assert!(off < 4.0, "slide {slide}: {off:.2} pt off");
        }
    }
}

/// The labels of `count` narrow slices beside one another at every side, `taken` in their way: none lies
/// over another, over what is taken or past the chart's edge.
fn stand_clear(count: usize, taken: &[LabelBox]) {
    for turn in (0..360).step_by(15) {
        let labels: Vec<_> = (0..count)
            .map(|k| alone(f64::from(turn) + 5.0 * k as f64, (18.2, 27.4)))
            .collect();
        let got = boxes(&labels, taken);
        assert_eq!(pairs(&got), 0, "turned {turn}: {got:?}");
        for label in got {
            let over = taken.iter().any(|there| beside(label, *there) >= OVER.0);
            assert!(!over, "turned {turn}: {label:?}");
            let (x, y) = label.middle;
            assert!(x > 0.0 && y > 0.0 && x < FRAME.0 && y < FRAME.1);
        }
    }
}

#[test]
fn the_labels_of_six_narrow_slices_stand_clear_at_every_side() {
    stand_clear(6, &[]);
}

/// A title over the pie that leaves a label room between them.
#[test]
fn labels_stand_clear_of_a_title() {
    let title = LabelBox {
        middle: (480.0, 22.0),
        half: (120.0, 20.0),
    };
    stand_clear(3, &[title]);
}

/// A title so near the pie that the label of the slice straight under it has no clear place: it takes the
/// place that covers least, and the label beside it stays where it stands alone.
#[test]
fn a_label_with_no_clear_place_covers_least() {
    let title = LabelBox {
        middle: (480.0, 40.0),
        half: (120.0, 20.0),
    };
    let labels = [alone(0.0, (18.2, 27.4)), alone(60.0, (18.2, 27.4))];
    let got = boxes(&labels, &[title]);
    let covered = beside(got[0], title);
    assert!(covered >= OVER.0 && covered <= beside(labels[0].1, title));
    assert_eq!(got[1], labels[1].1);
}

/// A label over which something lies wherever it might go stays where it is.
#[test]
fn a_label_with_nothing_clearer_stays() {
    let label = alone(45.0, (18.2, 27.4));
    let all = LabelBox {
        middle: MIDDLE,
        half: MIDDLE,
    };
    assert_eq!(spread(&[label], &[all], FRAME), [None]);
}

/// The boxes compared are bounded: in a pie of more, and in one with that many labels elsewhere, each
/// label stays at its place alone. A pie of as many whose labels are all in one another's way ends too.
#[test]
fn very_many_labels_stay_at_their_places() {
    let labels = vec![alone(30.0, (18.2, 27.4)); MOST + 1];
    assert!(spread(&labels, &[], FRAME).iter().all(Option::is_none));
    let taken = vec![labels[0].1; MOST - 1];
    assert!(
        spread(&labels[..2], &taken, FRAME)
            .iter()
            .all(Option::is_none)
    );
    assert_eq!(spread(&labels[..MOST], &[], FRAME).len(), MOST);
}

/// Twenty labels in one another's way are all taken apart.
#[test]
fn twenty_labels_are_taken_apart() {
    let labels: Vec<_> = (0..20)
        .map(|k| alone(9.0 * f64::from(k), (60.2, 15.2)))
        .collect();
    let stand: Vec<LabelBox> = labels.iter().map(|(_, alone)| *alone).collect();
    assert!(pairs(&stand) > 4, "{stand:?}");
    assert_eq!(pairs(&boxes(&labels, &[])), 0);
}
