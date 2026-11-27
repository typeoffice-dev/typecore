use super::*;
use slideglance_font::HeuristicTextMeasurer;

fn geom(size: f64) -> LabelGeom {
    LabelGeom::new(
        20.0,
        size,
        (Some("Calibri"), None),
        0.0,
        &HeuristicTextMeasurer,
    )
}

/// Calibri's win ascent and descent over its em: 0.952 and 0.2686,
/// which the measurer's ratios must reproduce for the figures below
/// to hold.
#[test]
fn the_line_box_is_the_faces_win_extent() {
    let g = geom(100.0);
    assert!((g.ascent - 95.2).abs() < 0.5, "{}", g.ascent);
    assert!((g.descent - 26.9).abs() < 0.5, "{}", g.descent);
}

/// `chart-text.pptx` slide 5, column outEnd and inEnd: a 10 pt label
/// stood 8.69 px over and 19.47 px under the bar's end, and a 24 pt
/// one 14.28 and 36.65.
#[test]
fn a_column_label_stands_by_its_box_not_its_baseline() {
    let col = Host::Column {
        x: 100.0,
        tip: 50.0,
        base: 200.0,
        stacked: false,
    };
    for (size, up, down) in [(13.33, 8.9, 19.0), (32.0, 14.3, 36.6)] {
        let g = geom(size);
        let out = place(&col, Some(LabelPosition::OutEnd), &g);
        assert!(((50.0 - out.y) - up).abs() < 0.8, "{size}: {out:?}");
        let inn = place(&col, Some(LabelPosition::InEnd), &g);
        assert!(((inn.y - 50.0) - down).abs() < 0.8, "{size}: {inn:?}");
    }
}

#[test]
fn a_clustered_bar_labels_outside_and_a_stacked_one_in_the_middle() {
    let g = geom(13.33);
    let clustered = Host::Column {
        x: 0.0,
        tip: 10.0,
        base: 110.0,
        stacked: false,
    };
    let stacked = Host::Column {
        x: 0.0,
        tip: 10.0,
        base: 110.0,
        stacked: true,
    };
    assert!(place(&clustered, None, &g).y < 10.0);
    let mid = place(&stacked, None, &g).y;
    assert!((mid - 60.0 - 5.0).abs() < 1.0, "{mid}");
}

#[test]
fn a_horizontal_bar_label_stands_eight_px_from_the_end() {
    let g = geom(13.33);
    let bar = Host::Bar {
        y: 20.0,
        tip: 100.0,
        base: 10.0,
        stacked: false,
    };
    let out = place(&bar, Some(LabelPosition::OutEnd), &g);
    assert_eq!((out.anchor, out.x), (Anchor::Start, 100.0 + GAP_SIDE));
    let inn = place(&bar, Some(LabelPosition::InEnd), &g);
    assert_eq!((inn.anchor, inn.x), (Anchor::End, 100.0 - GAP_SIDE));
}

#[test]
fn a_marker_label_stands_by_the_markers_edge() {
    let g = geom(13.33);
    let point = Host::Point {
        x: 50.0,
        y: 50.0,
        radius: 4.67,
    };
    let right = place(&point, None, &g);
    assert_eq!(
        (
            right.anchor,
            (right.x - 50.0 - 4.67 - GAP_SIDE).abs() < 1e-9
        ),
        (Anchor::Start, true)
    );
    let top = place(&point, Some(LabelPosition::T), &g);
    assert!((50.0 - top.y - 13.5).abs() < 0.8, "{top:?}");
    let turned = LabelGeom::new(
        20.0,
        13.33,
        (Some("Calibri"), None),
        -90.0,
        &HeuristicTextMeasurer,
    );
    let side = place(&point, Some(LabelPosition::R), &turned);
    assert_eq!(side.anchor, Anchor::Middle);
    assert!(side.centre.0 > 50.0 + 4.67 + GAP_SIDE, "{side:?}");
}
