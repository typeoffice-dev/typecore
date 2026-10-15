//! Wave decoration lines: band, period, lift and run length.

use super::*;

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
