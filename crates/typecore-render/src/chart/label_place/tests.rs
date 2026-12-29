use super::*;
use typecore_font::HeuristicTextMeasurer;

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

/// PowerPoint 16.114, `chart-drawing`, `layers`: at 18 pt the label of a column of its own shorter than a line,
/// in its middle, at its end or at its base, stood 9.52 pt over the base, and that of one below zero 21.42 pt
/// under it; in a stack each stood at its own place.
#[test]
fn the_label_of_a_short_bar_keeps_clear_of_its_base() {
    let g = geom(24.0);
    let column = |tip: f64, stacked: bool| Host::Column {
        x: 0.0,
        tip,
        base: 100.0,
        stacked,
    };
    let bar = |tip: f64| Host::Bar {
        y: 0.0,
        tip,
        base: 100.0,
        stacked: false,
    };
    let pt = 4.0 / 3.0;
    for pos in [
        LabelPosition::Ctr,
        LabelPosition::InBase,
        LabelPosition::InEnd,
    ] {
        let up = |host: Host| (100.0 - place(&host, Some(pos), &g).y) / pt;
        assert!((up(column(96.0, false)) - 9.52).abs() < 0.35, "{pos:?}");
        assert!((up(column(104.0, false)) + 21.42).abs() < 0.35, "{pos:?}");
        // The left edge of the words stands 6 pt past the base, and of a bar to the left their right one.
        let over = |host: Host| {
            let at = place(&host, Some(pos), &g);
            (at.centre.0 - 100.0).abs() - g.width / 2.0
        };
        assert!((over(bar(104.0)) - 8.0).abs() < 0.1, "{pos:?}");
        assert!((over(bar(96.0)) - 8.0).abs() < 0.1, "{pos:?}");
    }
    let middle = place(&column(96.0, true), Some(LabelPosition::Ctr), &g);
    let end = place(&column(96.0, true), Some(LabelPosition::InEnd), &g);
    assert!(middle.centre.1 > 97.0 && end.centre.1 > 110.0);
}
