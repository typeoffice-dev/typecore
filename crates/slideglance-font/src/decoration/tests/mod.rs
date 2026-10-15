use super::*;

mod strikes_and_scripts;
mod waves;

/// A face's highlight figures from its `usWinAscent` and
/// `usWinDescent` over an em of 2048, as PowerPoint 16.113 for Mac's
/// copies of the faces state them.
fn win(ascent: f64, descent: f64) -> DecorationMetrics {
    let (highlight_above, highlight_below) = highlight_shares(ascent / 2048.0, descent / 2048.0);
    DecorationMetrics {
        highlight_above,
        highlight_below,
        ..DecorationMetrics::FALLBACK
    }
}

/// The highlight PowerPoint drew around each line of one face (pt
/// above and below the drawn baseline) at 12, 20, 32 and 54 pt, one
/// face per script: every one the rule gives. A band cut to 1.1 of the
/// size, or split by the face's own ascent, misses most of them.
#[test]
fn a_highlight_reaches_the_single_line_extent_from_the_line_bottom() {
    let faces = [
        (
            "Calibri",
            win(1950.0, 550.0),
            [(11, 3), (19, 5), (31, 8), (52, 14)],
        ),
        (
            "Arial",
            win(1854.0, 434.0),
            [(11, 3), (18, 5), (28, 7), (48, 12)],
        ),
        (
            "Malgun Gothic",
            win(2229.0, 495.0),
            [(13, 3), (22, 4), (36, 7), (60, 12)],
        ),
        (
            "Yu Gothic",
            win(2017.0, 619.0),
            [(12, 3), (20, 6), (32, 9), (54, 15)],
        ),
        (
            "Microsoft YaHei",
            win(2167.0, 536.0),
            [(13, 3), (22, 5), (35, 8), (58, 13)],
        ),
        (
            "Microsoft JhengHei",
            win(2203.0, 521.0),
            [(13, 3), (22, 5), (35, 7), (59, 12)],
        ),
    ];
    for (name, metrics, drawn) in faces {
        for (size, (above, below)) in [12.0, 20.0, 32.0, 54.0].into_iter().zip(drawn) {
            let band = highlight_band_pt([(size, metrics)]);
            assert_eq!(
                band,
                Some((f64::from(above), f64::from(below))),
                "{name} at {size} pt"
            );
        }
    }
}

/// A line holding two faces reaches as far as the farther of them on
/// each side: Arial text ended by a break in Calibri at 32 pt drew 31
/// above and 8 below (Arial alone 28 and 7), and Yu Gothic text whose
/// Hangul fell back to Malgun Gothic at 20 pt drew 22 above (Malgun
/// Gothic's) and 6 below (Yu Gothic's). Three runs, so the farthest is
/// neither the first nor the last.
#[test]
fn a_line_of_several_faces_takes_the_farthest_reach_on_each_side() {
    let (calibri, arial) = (win(1950.0, 550.0), win(1854.0, 434.0));
    assert_eq!(
        highlight_band_pt([(32.0, arial), (32.0, calibri), (32.0, arial)]),
        Some((31.0, 8.0))
    );
    let (malgun, yu) = (win(2229.0, 495.0), win(2017.0, 619.0));
    assert_eq!(
        highlight_band_pt([(20.0, calibri), (20.0, malgun), (20.0, yu)]),
        Some((22.0, 6.0))
    );
    assert_eq!(highlight_band_pt(std::iter::empty()), None);
}

/// Calibri at 96 pt, the figures PowerPoint drew (pt below the
/// baseline, snapped to the point): single underline 10.92 to 16.92,
/// double 4.92 to 7.92 and 13.92 to 16.92, heavy 4.92 to 13.92.
const CALIBRI: DecorationMetrics = DecorationMetrics::FALLBACK;
const PT: f64 = 96.0 / 72.0;
/// PowerPoint's PDF puts every edge on a whole point; the thickness
/// is whole already, so an edge sits within half a point of ours.
const SNAP: f64 = 0.55;

fn edges(lines: &[DecorationLine]) -> Vec<(f64, f64)> {
    lines
        .iter()
        .map(|l| (l.top / PT, (l.top + l.height) / PT))
        .collect()
}

fn assert_edges(ours: &[(f64, f64)], drawn: &[(f64, f64)], what: &str) {
    assert_eq!(
        ours.len(),
        drawn.len(),
        "{what}: {ours:?} against {drawn:?}"
    );
    for (o, d) in ours.iter().zip(drawn) {
        assert!(
            (o.0 - d.0).abs() <= SNAP && (o.1 - d.1).abs() <= SNAP,
            "{what}: {ours:?} against {drawn:?}"
        );
    }
}

#[test]
fn a_latin_double_underline_lies_a_thickness_either_side_of_the_single_top() {
    let size = 96.0 * PT;
    assert_edges(
        &edges(&underline_lines(
            UnderlineType::Single,
            &CALIBRI,
            size,
            None,
        )),
        &[(10.92, 16.92)],
        "single",
    );
    assert_edges(
        &edges(&underline_lines(
            UnderlineType::Double,
            &CALIBRI,
            size,
            None,
        )),
        &[(4.92, 7.92), (13.92, 16.92)],
        "double",
    );
    assert_edges(
        &edges(&underline_lines(UnderlineType::Heavy, &CALIBRI, size, None)),
        &[(4.92, 13.92)],
        "heavy",
    );
}

/// Calibri at 12 pt: the thickness (0.785 pt) is drawn as a whole
/// point, and each line of a double underline too, so the two lines
/// meet in one two-point band (PowerPoint: 0.12 to 1.12 and 1.12 to
/// 2.12 below the baseline, the single line 1.12 to 2.12).
#[test]
fn a_small_double_underline_is_two_whole_points() {
    let size = 12.0 * PT;
    assert_edges(
        &edges(&underline_lines(
            UnderlineType::Double,
            &CALIBRI,
            size,
            None,
        )),
        &[(0.12, 1.12), (1.12, 2.12)],
        "double",
    );
    assert_edges(
        &edges(&underline_lines(
            UnderlineType::Single,
            &CALIBRI,
            size,
            None,
        )),
        &[(1.12, 2.12)],
        "single",
    );
}

/// Meiryo at 96 pt: `post` puts the underline 0.1001 of the em down,
/// 0.0498 thick; PowerPoint drew the single line 10.04 to 15.04 and
/// the double one 10.04 to 12.04 and 15.04 to 17.04.
#[test]
fn an_east_asian_double_underline_hangs_from_the_single_top() {
    let meiryo = DecorationMetrics {
        underline_edge: UnderlineEdge::Top(205.0 / 2048.0),
        underline_thickness: 102.0 / 2048.0,
        strike_top: 760.0 / 2048.0,
        strike_thickness: 108.0 / 2048.0,
        east_asian: true,
        ..DecorationMetrics::FALLBACK
    };
    let size = 96.0 * PT;
    assert_edges(
        &edges(&underline_lines(UnderlineType::Double, &meiryo, size, None)),
        &[(10.04, 12.04), (15.04, 17.04)],
        "double",
    );
}

/// The dash runs PowerPoint drew under `HHH...` in Calibri (pt from the
/// run's start): at 48 pt (t 3) and 24 pt (t 2), heavy forms alike.
#[test]
fn a_dashed_underline_runs_in_units_of_the_single_thickness() {
    let runs = |kind, size: f64, width_pt: f64| -> Vec<(f64, f64)> {
        let lines = underline_lines(kind, &CALIBRI, size * PT, None);
        assert_eq!(lines.len(), 1, "{kind:?}");
        line_pieces(&lines[0], width_pt * PT)
            .into_iter()
            .take(6)
            .map(|piece| match piece {
                DecorationPiece::Rect { x, w, .. } => (
                    (x / PT * 100.0).round() / 100.0,
                    ((x + w) / PT * 100.0).round() / 100.0,
                ),
                DecorationPiece::Polygon(_) => panic!("{kind:?} drew a polygon"),
            })
            .collect()
    };
    for (kind, drawn) in [
        (
            UnderlineType::Dotted,
            vec![(0.0, 3.0), (6.0, 9.0), (12.0, 15.0)],
        ),
        (
            UnderlineType::DottedHeavy,
            vec![(0.0, 3.0), (6.0, 9.0), (12.0, 15.0)],
        ),
        (
            UnderlineType::Dash,
            vec![(0.0, 9.0), (15.0, 24.0), (30.0, 39.0)],
        ),
        (
            UnderlineType::DashLongHeavy,
            vec![(0.0, 21.0), (33.0, 54.0), (66.0, 87.0)],
        ),
        (
            UnderlineType::DotDash,
            vec![(0.0, 9.0), (15.0, 18.0), (24.0, 33.0), (39.0, 42.0)],
        ),
        (
            UnderlineType::DotDotDashHeavy,
            vec![
                (0.0, 9.0),
                (15.0, 18.0),
                (24.0, 27.0),
                (33.0, 42.0),
                (48.0, 51.0),
            ],
        ),
    ] {
        let ours = runs(kind, 48.0, 537.78);
        assert_eq!(&ours[..drawn.len()], &drawn[..], "{kind:?}");
    }
    // The last dash is cut at the run's end: Calibri at 24 pt (t 2),
    // long dashes 14 every 22 over a run 270 long end 264 to 270.
    let lines = underline_lines(UnderlineType::DashLong, &CALIBRI, 24.0 * PT, None);
    let last = line_pieces(&lines[0], 270.0 * PT).pop();
    assert!(
        matches!(last, Some(DecorationPiece::Rect { x, w, .. }) if (x / PT - 264.0).abs() < 1e-6 && ((x + w) / PT - 270.0).abs() < 1e-6),
        "{last:?}"
    );
}

/// A solid or dashed line ends on the whole point nearest to its run's
/// end, a half going on, and the dash that end falls in is cut there
/// or drawn past the run's own end: PowerPoint's readings for Calibri
/// `HHHH` and `HHHHHHH` (t 1 below 24 pt, 2 to 32 pt, 3 at 40 pt).
/// A piece that would start exactly at the end is not drawn at all.
#[test]
fn a_line_ends_on_the_whole_point_nearest_its_runs_end() {
    let last = |kind, size: f64, run_pt: f64| -> (f64, f64, usize) {
        let lines = underline_lines(kind, &CALIBRI, size * PT, None);
        let pieces = line_pieces(&lines[0], run_pt * PT);
        let count = pieces.len();
        match pieces.last() {
            Some(DecorationPiece::Rect { x, w, .. }) => (
                (x / PT * 1000.0).round() / 1000.0,
                ((x + w) / PT * 1000.0).round() / 1000.0,
                count,
            ),
            other => panic!("{kind:?} drew {other:?}"),
        }
    };
    for (kind, size, run_pt, drawn) in [
        // 52.5 goes on to 53: the dash from 50 is drawn whole.
        (UnderlineType::Dash, 12.0, 52.5, (50.0, 53.0, 11)),
        // 61.25 rounds to 61: the dash from 60 is cut a point long.
        (UnderlineType::Dash, 14.0, 61.25, (60.0, 61.0, 13)),
        (UnderlineType::DashLong, 10.0, 25.0, (22.0, 25.0, 3)),
        (UnderlineType::DashLong, 40.0, 99.5, (99.0, 100.0, 4)),
        (UnderlineType::DashLong, 40.0, 174.125, (165.0, 174.0, 6)),
        (UnderlineType::DotDotDash, 54.0, 134.5, (132.0, 135.0, 10)),
        // The dot at 44 would start where 43.75 rounds to: none is drawn.
        (UnderlineType::Dotted, 10.0, 43.75, (42.0, 43.0, 22)),
        (UnderlineType::Dash, 18.0, 45.0, (40.0, 43.0, 9)),
        (UnderlineType::DotDash, 24.0, 60.0, (58.0, 60.0, 8)),
        (UnderlineType::Single, 11.0, 27.5, (0.0, 28.0, 1)),
        (UnderlineType::Single, 40.0, 99.5, (0.0, 100.0, 1)),
    ] {
        assert_eq!(
            last(kind, size, run_pt),
            drawn,
            "{kind:?} at {size} pt under a run {run_pt} pt long"
        );
    }
}

/// A heavy dashed line rounds its thickness down and a heavy solid one
/// rounds it up: Calibri at 48 pt (t 3) drew 2.08 to 6.08 and 1.04 to
/// 6.04 below the baseline, at 200 pt (t 13) 19 and 20 thick.
#[test]
fn a_heavy_dashed_line_rounds_its_thickness_down() {
    for (size, dotted, solid) in [(48.0, 4.0, 5.0), (200.0, 19.0, 20.0), (24.0, 3.0, 3.0)] {
        let h = |kind| underline_lines(kind, &CALIBRI, size * PT, None)[0].height / PT;
        assert!(
            (h(UnderlineType::DottedHeavy) - dotted).abs() < 1e-9,
            "{size}"
        );
        assert!((h(UnderlineType::Heavy) - solid).abs() < 1e-9, "{size}");
    }
}
