use super::ScaleLabel;

/// The label of Calibri at 18 pt, turned by `turn` degrees, pt.
const fn turned(turn: f64) -> ScaleLabel {
    ScaleLabel {
        width: 68.4375,
        line: 21.965,
        turn,
    }
}

/// PowerPoint 16.114 for Mac, `testing/powerpoint-probes/chart-drawing`, `scales`: the length at which an axis
/// first took each count.
#[test]
fn a_level_label_gives_its_axis_one_interval_a_width_across_and_a_line_up() {
    let level = turned(0.0);
    for count in 2..=10_u32 {
        let across = f64::from(count) * level.width;
        assert_eq!(level.intervals(across, true), count);
        assert_eq!(level.intervals(across - 0.1, true), count - 1);
        let up = f64::from(count + 2) * level.line;
        assert_eq!(level.intervals(up, false), count);
        assert_eq!(level.intervals(up - 0.1, false), count - 1);
    }
}

#[test]
fn an_axis_has_one_to_ten_intervals_whatever_its_length() {
    let level = turned(0.0);
    for across in [false, true] {
        assert_eq!(level.intervals(0.0, across), 1);
        assert_eq!(level.intervals(2_000.0, across), 10);
        assert_eq!(level.intervals(f64::INFINITY, across), 10);
    }
}

/// The lengths at which a turned label first gives its axis four intervals: one turned less than halfway up an
/// axis as one that lies level, one turned further as one that stands on end.
#[test]
fn a_turned_label_takes_what_it_reaches_along_its_axis() {
    let first = |turn: f64, across: bool| {
        let label = turned(turn);
        (1..1_000)
            .map(f64::from)
            .find(|length| label.intervals(*length, across) >= 4)
    };
    for (turn, up, across) in [
        (15.0, 234.0, 288.0),
        (30.0, 320.0, 282.0),
        (45.0, 256.0, 256.0),
        (90.0, 274.0, 132.0),
    ] {
        for way in [turn, -turn] {
            assert_eq!(first(way, false), Some(up), "up {way}");
            assert_eq!(first(way, true), Some(across), "across {way}");
        }
    }
}
