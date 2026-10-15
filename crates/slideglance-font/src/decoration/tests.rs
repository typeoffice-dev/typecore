use super::*;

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

fn wave_of(line: &DecorationLine) -> (f64, f64, f64, f64) {
    match line.stroke {
        LineStroke::Wave { stroke, amplitude } => (
            line.top / PT,
            (line.top + line.height) / PT,
            stroke / PT,
            amplitude / PT,
        ),
        other => panic!("not a wave: {other:?}"),
    }
}

/// Waves as PowerPoint drew them in Calibri (band top and bottom below
/// the baseline, stroke, half period, all pt): wavy at 96 pt (t 6)
/// 7.96 to 19.96, stroke 1, half period 11; at 300 pt (t 20) 23.92 to
/// 63.92, half period 39; heavy at 96 pt stroke 3 half period 9, at
/// 200 pt (t 13) stroke 7 half period 19; double at 96 pt two bands
/// 4.96 to 10.96 and 10.96 to 16.96, half period 5, and at 24 pt (t 2)
/// two flat one-point lines from 1.12 and 3.12.
#[test]
fn a_wave_fills_a_band_twice_the_thickness() {
    let close = |ours: (f64, f64, f64, f64), drawn: (f64, f64, f64, f64), what: &str| {
        assert!(
            (ours.0 - drawn.0).abs() <= SNAP
                && (ours.1 - drawn.1).abs() <= SNAP
                && (ours.2 - drawn.2).abs() < 1e-9
                && (ours.3 - drawn.3).abs() < 1e-9,
            "{what}: {ours:?} against {drawn:?}"
        );
    };
    let one = |kind, size: f64| underline_lines(kind, &CALIBRI, size * PT, None);
    close(
        wave_of(&one(UnderlineType::Wavy, 96.0)[0]),
        (7.96, 19.96, 1.0, 11.0),
        "wavy 96",
    );
    close(
        wave_of(&one(UnderlineType::Wavy, 300.0)[0]),
        (23.92, 63.92, 1.0, 39.0),
        "wavy 300",
    );
    close(
        wave_of(&one(UnderlineType::WavyHeavy, 96.0)[0]),
        (7.96, 19.96, 3.0, 9.0),
        "heavy 96",
    );
    close(
        wave_of(&one(UnderlineType::WavyHeavy, 200.0)[0]),
        (16.0, 42.0, 7.0, 19.0),
        "heavy 200",
    );
    let double = one(UnderlineType::WavyDouble, 96.0);
    close(
        wave_of(&double[0]),
        (4.96, 10.96, 1.0, 5.0),
        "double 96 first",
    );
    close(
        wave_of(&double[1]),
        (10.96, 16.96, 1.0, 5.0),
        "double 96 second",
    );
    // Two, one and three points thick: a half at least two points tall
    // holds a wave of half period one below three, and follows `t`
    // from three up.
    for (size, first, second) in [
        (24.0, (1.0, 3.0, 1.0, 1.0), (3.0, 5.0, 1.0, 1.0)),
        (10.0, (-1.04, 0.96, 1.0, 1.0), (0.96, 2.96, 1.0, 1.0)),
        (40.0, (1.96, 4.96, 1.0, 2.0), (4.96, 7.96, 1.0, 2.0)),
    ] {
        let double = one(UnderlineType::WavyDouble, size);
        assert_eq!(double.len(), 2, "double {size}");
        close(wave_of(&double[0]), first, &format!("double {size} first"));
        close(
            wave_of(&double[1]),
            second,
            &format!("double {size} second"),
        );
    }
}

/// Where a wave ends, as PowerPoint 16.113 for Mac drew Calibri runs
/// (run length, period, drawn end, all pt). The rows passing a whole
/// period by under 0.45 pt stop on it and the rows passing it by more
/// draw one period further; 6.23 against 12.48 at 10 pt brackets the
/// slack from both sides, and the 14.952 pt run at a 6 pt period tells
/// a whole period from a whole point.
#[test]
fn a_wave_ends_on_the_period_past_its_run_less_the_slack() {
    let crest_to_crest = |line: &DecorationLine| match line.stroke {
        LineStroke::Wave { amplitude, .. } => 2.0 * amplitude / PT,
        other => panic!("not a wave: {other:?}"),
    };
    for (kind, size, run, period, end) in [
        (UnderlineType::Wavy, 10.0, 6.23, 2.0, 6.0),
        (UnderlineType::Wavy, 10.0, 12.48, 2.0, 14.0),
        (UnderlineType::Wavy, 14.0, 26.222, 2.0, 26.0),
        (UnderlineType::Wavy, 18.0, 56.214, 2.0, 56.0),
        (UnderlineType::Wavy, 20.0, 48.46, 2.0, 50.0),
        (UnderlineType::Wavy, 24.0, 14.952, 6.0, 18.0),
        (UnderlineType::Wavy, 32.0, 99.936, 6.0, 102.0),
        (UnderlineType::Wavy, 54.0, 100.894, 14.0, 112.0),
        (UnderlineType::WavyHeavy, 28.0, 40.435, 4.0, 40.0),
        (UnderlineType::WavyHeavy, 40.0, 24.92, 8.0, 32.0),
        (UnderlineType::WavyDouble, 40.0, 124.424, 4.0, 124.0),
        (UnderlineType::WavyDouble, 54.0, 100.894, 6.0, 102.0),
        (UnderlineType::WavyDouble, 24.0, 44.952, 2.0, 46.0),
        (UnderlineType::WavyDouble, 10.0, 12.48, 2.0, 14.0),
    ] {
        let lines = underline_lines(kind, &CALIBRI, size * PT, None);
        for line in &lines {
            assert!(
                (crest_to_crest(line) - period).abs() < 1e-9,
                "{kind:?} {size}: period {} against {period}",
                crest_to_crest(line)
            );
            let right = line_pieces(line, run * PT)
                .iter()
                .map(|piece| match piece {
                    DecorationPiece::Polygon(points) => {
                        points.iter().map(|p| p.0).fold(0.0, f64::max)
                    }
                    DecorationPiece::Rect { x, w, .. } => x + w,
                })
                .fold(0.0, f64::max)
                / PT;
            assert!(
                (right - end).abs() < 1e-6,
                "{kind:?} {size} over {run}: ends at {right} against {end}"
            );
        }
    }
}

/// A wave's band starts half the thickness above the single line's
/// top, rounded up to the whole point: PowerPoint 16.113 for Mac drew
/// Calibri `HHHH` (saved as PDF) with the band a point above the
/// single line at 18 pt (t 1) and 24 pt (t 2), two points at 40 pt
/// (t 3) and 54 pt (t 4), each band `2t` tall, the heavy wave in the
/// same place. The odd thicknesses are the rows that tell rounding up
/// from an exact half.
#[test]
fn a_wave_band_lifts_half_the_thickness_rounded_up() {
    for (size, lift, band) in [
        (18.0, 1.0, 2.0),
        (24.0, 1.0, 4.0),
        (40.0, 2.0, 6.0),
        (54.0, 2.0, 8.0),
    ] {
        let single = underline_lines(UnderlineType::Single, &CALIBRI, size * PT, None)[0];
        for kind in [UnderlineType::Wavy, UnderlineType::WavyHeavy] {
            let wave = underline_lines(kind, &CALIBRI, size * PT, None)[0];
            assert!(
                ((single.top - wave.top) / PT - lift).abs() < 1e-9,
                "{kind:?} {size}: lifted {}",
                (single.top - wave.top) / PT
            );
            if kind == UnderlineType::Wavy {
                assert!((wave.height / PT - band).abs() < 1e-9, "{size}");
            }
        }
    }
}

/// A wave starts at a crest and runs whole periods past the run's end:
/// Calibri wavy at 150 pt (half period 19) under a run 280.4 long ends
/// at 304, sixteen half periods, where fifteen would reach 285.
#[test]
fn a_wave_runs_whole_periods() {
    let line = underline_lines(UnderlineType::Wavy, &CALIBRI, 150.0 * PT, None)[0];
    let pieces = line_pieces(&line, 280.4 * PT);
    let [DecorationPiece::Polygon(points)] = pieces.as_slice() else {
        panic!("{pieces:?}");
    };
    let right = points.iter().map(|p| p.0).fold(0.0, f64::max) / PT;
    assert!((right - 304.0).abs() < 1e-6, "{right}");
    assert!((points[0].1 - line.top).abs() < 1e-9, "starts at a crest");
    assert!(
        (points[1].1 - line.top - 19.0 * PT).abs() < 1e-9,
        "falls a half period"
    );
    let bottom = points.iter().map(|p| p.1).fold(f64::MIN, f64::max);
    assert!(
        (bottom - (line.top + line.height)).abs() < 1e-9,
        "fills its band"
    );
}

/// Calibri at 96 and 48 pt: single strikethrough 24.08 to 18.08 and
/// 11.96 to 8.96 pt above the baseline, double 30.08 to 24.08 with
/// 18.08 to 12.08, and 14.96 to 11.96 with 8.96 to 5.96.
#[test]
fn a_double_strikethrough_lies_either_side_of_the_single_line() {
    for (size, single, double) in [
        (96.0, (-24.08, -18.08), [(-30.08, -24.08), (-18.08, -12.08)]),
        (48.0, (-11.96, -8.96), [(-14.96, -11.96), (-8.96, -5.96)]),
    ] {
        assert_edges(
            &edges(&strike_lines(StrikeType::Single, &CALIBRI, size * PT)),
            &[single],
            "single",
        );
        assert_edges(
            &edges(&strike_lines(StrikeType::Double, &CALIBRI, size * PT)),
            &double,
            "double",
        );
    }
    assert!(strike_lines(StrikeType::None, &CALIBRI, 20.0).is_empty());
    assert!(underline_lines(UnderlineType::None, &CALIBRI, 20.0, None).is_empty());
}

#[test]
fn every_cjk_code_page_is_east_asian_and_a_latin_one_is_not() {
    let table = |version: u16, range: u32| {
        let mut t = vec![0u8; 86];
        t[0..2].copy_from_slice(&version.to_be_bytes());
        t[78..82].copy_from_slice(&range.to_be_bytes());
        t
    };
    // Japanese, Simplified Chinese, Korean Wansung, Traditional
    // Chinese and Korean Johab alike.
    for bit in 17..=21 {
        let range = code_page_range(&table(3, 1 << bit));
        assert!(range.is_some_and(east_asian_code_page), "bit {bit}");
    }
    assert!(!code_page_range(&table(3, 0x2000_01ff)).is_some_and(east_asian_code_page));
    assert_eq!(code_page_range(&table(0, 1 << 17)), None);
    assert_eq!(code_page_range(&[0, 1]), None);
}

/// CJK equality: each of the four scripts reaches the rule PowerPoint
/// drew for it, and a face naming several takes Japanese or Korean,
/// then Traditional Chinese, then Simplified Chinese.
#[test]
fn each_cjk_code_page_takes_its_own_underline_rule() {
    use UnderlineRule::{FaceMetrics, JapaneseKorean, TraditionalChinese};
    for (range, rule, face) in [
        (1 << 17, JapaneseKorean, "MS Gothic (Japanese)"),
        (1 << 19, JapaneseKorean, "Malgun Gothic (Korean Wansung)"),
        (1 << 21, JapaneseKorean, "Korean Johab"),
        (1 << 20, TraditionalChinese, "MingLiU (Traditional Chinese)"),
        (1 << 18, FaceMetrics, "SimSun (Simplified Chinese)"),
        (0x2000_01ff, FaceMetrics, "Calibri (Latin)"),
        (1 << 17 | 1 << 18, JapaneseKorean, "Hiragino Sans GB"),
        (1 << 17 | 1 << 20, JapaneseKorean, "Weibei TC"),
        (1 << 19 | 1 << 21, JapaneseKorean, "Apple SD Gothic Neo"),
        (1 << 18 | 1 << 20, TraditionalChinese, "Yuppy TC"),
        (0b1_1111 << 17, JapaneseKorean, "Arial Unicode MS"),
    ] {
        assert_eq!(UnderlineRule::of_code_pages(range), rule, "{face}");
    }
}

/// The repository's CJK face with its `OS/2.ulCodePageRange1` set to
/// `range`, so one face reaches every script's rule.
fn noto_with_code_pages(range: u32) -> FontFace {
    let mut data =
        crate::test_fonts::read("NotoSansCJKkr-Regular.otf").expect("the repository CJK face");
    let tables = usize::from(u16::from_be_bytes([data[4], data[5]]));
    let os2 = (0..tables)
        .map(|i| 12 + 16 * i)
        .find(|&record| &data[record..record + 4] == b"OS/2")
        .map(|record| {
            let b = &data[record + 8..record + 12];
            u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize
        })
        .expect("an OS/2 table");
    data[os2 + 78..os2 + 82].copy_from_slice(&range.to_be_bytes());
    FontFace::from_bytes(data, 0).expect("the patched face parses")
}

/// CJK equality, read from a face: the same face under the Japanese,
/// Korean, Simplified Chinese and Traditional Chinese code pages takes
/// each script's rule, and under a Latin one its `post` figures
/// (Noto Sans CJK KR: `post` 0.125 down, 0.05 thick).
#[test]
fn a_face_takes_the_underline_rule_of_its_code_page() {
    let ratio = face_ascender_ratio(&noto_with_code_pages(0), LineHeightSource::PowerPoint)
        .expect("the face's ascender share");
    for (range, edge, thickness, east_asian, script) in [
        (1 << 17, UnderlineEdge::Top(0.1), 0.05, true, "Japanese"),
        (1 << 19, UnderlineEdge::Top(0.1), 0.05, true, "Korean"),
        (
            1 << 18,
            UnderlineEdge::Top(0.125),
            0.05,
            true,
            "Simplified Chinese",
        ),
        (
            1 << 20,
            UnderlineEdge::Bottom(SINGLE_LINE_PITCH_EM - ratio),
            0.05,
            true,
            "Traditional Chinese",
        ),
        (1, UnderlineEdge::Top(0.125), 0.05, false, "Latin"),
    ] {
        let metrics = DecorationMetrics::of_face(&noto_with_code_pages(range));
        assert_eq!(metrics.east_asian, east_asian, "{script}");
        assert!(
            (metrics.underline_thickness - thickness).abs() < 1e-3,
            "{script}: {metrics:?}"
        );
        let close = match (metrics.underline_edge, edge) {
            (UnderlineEdge::Top(a), UnderlineEdge::Top(b))
            | (UnderlineEdge::Bottom(a), UnderlineEdge::Bottom(b)) => (a - b).abs() < 1e-3,
            _ => false,
        };
        assert!(close, "{script}: {metrics:?} against {edge:?}");
    }
}

fn metrics_under(rule: UnderlineRule, post: (f64, f64), ratio: f64) -> DecorationMetrics {
    let (underline_edge, underline_thickness) = rule.underline(post.0, post.1, Some(ratio));
    DecorationMetrics {
        underline_edge,
        underline_thickness,
        east_asian: true,
        ..DecorationMetrics::FALLBACK
    }
}

/// The single underline PowerPoint drew for one face of each script
/// (pt below the baseline, snapped to the point), against the rule its
/// code page reaches: MS Gothic (Japanese) and Malgun Gothic (Korean)
/// by the fixed tenth and twentieth of the em whatever their `post`
/// says, Microsoft JhengHei and MingLiU (Traditional Chinese) from the
/// bottom of the single line box, SimSun and Microsoft YaHei
/// (Simplified Chinese) by `post`.
#[test]
fn each_script_draws_its_single_underline_where_powerpoint_did() {
    use UnderlineRule::{FaceMetrics, JapaneseKorean, TraditionalChinese};
    /// A face, its rule, its `post` figures, its ascender share and
    /// the edges PowerPoint drew at each size.
    type Case<'a> = (
        &'a str,
        UnderlineRule,
        (f64, f64),
        f64,
        &'a [(f64, (f64, f64))],
    );
    let cases: [Case; 6] = [
        (
            "MS Gothic",
            JapaneseKorean,
            (17.0 / 256.0, 19.0 / 256.0),
            1.2 * 220.0 / 256.0,
            &[
                (96.0, (10.08, 15.08)),
                (200.0, (20.04, 30.04)),
                (48.0, (5.04, 7.04)),
            ],
        ),
        (
            "Malgun Gothic",
            JapaneseKorean,
            (400.0 / 2048.0, 119.0 / 2048.0),
            1.2 * 2229.0 / 2724.0,
            &[
                (96.0, (9.96, 14.96)),
                (300.0, (30.0, 45.0)),
                (24.0, (2.04, 3.04)),
            ],
        ),
        (
            "Microsoft JhengHei",
            TraditionalChinese,
            (178.0 / 2048.0, 119.0 / 2048.0),
            1.2 * 2203.0 / 2724.0,
            &[
                (96.0, (16.08, 22.08)),
                (300.0, (52.08, 69.08)),
                (400.0, (69.12, 92.12)),
            ],
        ),
        (
            "MingLiU",
            TraditionalChinese,
            (110.0 / 1024.0, 50.0 / 1024.0),
            1.2 * 820.0 / 1024.0,
            &[
                (96.0, (18.04, 23.04)),
                (300.0, (56.96, 71.96)),
                (400.0, (75.96, 95.96)),
            ],
        ),
        (
            "SimSun",
            FaceMetrics,
            (22.0 / 256.0, 12.0 / 256.0),
            1.2 * 220.0 / 256.0,
            &[(96.0, (8.08, 13.08)), (200.0, (17.04, 26.04))],
        ),
        (
            "Microsoft YaHei",
            FaceMetrics,
            (178.0 / 2048.0, 129.0 / 2048.0),
            1.2 * 2167.0 / 2703.0,
            &[(96.0, (8.04, 14.04)), (300.0, (26.0, 45.0))],
        ),
    ];
    for (face, rule, post, ratio, drawn) in cases {
        let metrics = metrics_under(rule, post, ratio);
        for &(size, edge) in drawn {
            assert_edges(
                &edges(&underline_lines(
                    UnderlineType::Single,
                    &metrics,
                    size * PT,
                    None,
                )),
                &[edge],
                &format!("{face} at {size} pt"),
            );
        }
    }
}
