//! PowerPoint's line box, against what PowerPoint 16.113 for Mac drew
//! on a top-anchored text box with no inset. PowerPoint draws each
//! baseline on a whole point below the block's top
//! ([`baseline_on_whole_point_pt`]) and its PDF states the position on a
//! grid of 0.24 pt from the page's foot, so a reading is held to within
//! half a grid step of the whole point.

use super::{
    PX_PER_PT, SINGLE_LINE_PITCH_EM, baseline_on_whole_point_pt, below_baseline_pt,
    first_baseline_offset_pt, line_height_pt, resolve_spacing_px,
};
use slideglance_font::text_model::SpacingValue;
use slideglance_font::text_model::{Paragraph, ParagraphProperties};

/// Half the PDF's 0.24 pt grid: how far a reading lies from the point it
/// stands for.
const SNAP_PT: f64 = 0.12;

/// Ascender ratios as the measurer answers them: 1.2 of the size
/// divided in the face's `usWinAscent : usWinDescent` proportion.
fn share(ascent: f64, descent: f64) -> f64 {
    SINGLE_LINE_PITCH_EM * ascent / (ascent + descent)
}

fn spaced(percent: f64) -> Paragraph {
    Paragraph {
        runs: Vec::new(),
        properties: ParagraphProperties {
            line_spacing: Some(percent * 1000.0),
            ..ParagraphProperties::default()
        },
        end_para_run_properties: None,
    }
}

/// Single spacing pitches every face by 1.2 of its size: 72.0 and
/// 120.0 pt at 60 and 100 pt for Calibri and Malgun Gothic alike,
/// and 90 % and 150 % scale that pitch.
#[test]
fn the_pitch_is_the_size_times_1_2_times_the_percent() {
    let single = spaced(100.0);
    assert!((line_height_pt(&single, 60.0, 0.0) - 72.0).abs() < 1e-9);
    assert!((line_height_pt(&single, 100.0, 0.0) - 120.0).abs() < 1e-9);
    assert!((line_height_pt(&spaced(90.0), 40.0, 0.0) - 43.2).abs() < 1e-9);
    assert!((line_height_pt(&spaced(150.0), 40.0, 0.0) - 72.0).abs() < 1e-9);
}

/// The first baseline at 100 pt: Calibri 94.08, Malgun Gothic 97.92,
/// MS Gothic 102.96; at 90 % and 40 pt Calibri 32.88 and MS Gothic
/// 36.0; above single spacing three quarters of the pitch for these
/// shallow faces, 54.0 at 150 % and 40 pt and 80.88 at 300 % and
/// 30 pt.
#[test]
fn the_first_baseline_divides_the_first_line_box() {
    let calibri = share(1950.0, 550.0);
    let malgun = share(2229.0, 495.0);
    let ms_gothic = share(220.0, 36.0);
    let readings = [
        (100.0, calibri, 1.0, 94.08),
        (100.0, malgun, 1.0, 97.92),
        (100.0, ms_gothic, 1.0, 102.96),
        (40.0, calibri, 0.9, 32.88),
        (40.0, ms_gothic, 0.9, 36.0),
        (40.0, calibri, 1.5, 54.0),
        (40.0, ms_gothic, 1.5, 54.0),
        (30.0, malgun, 3.0, 80.88),
    ];
    for (size, ascender, spacing, drawn) in readings {
        let ours =
            baseline_on_whole_point_pt(first_baseline_offset_pt(size, ascender, spacing, false));
        assert!(
            (ours - drawn).abs() <= SNAP_PT + 1e-9,
            "{size} pt at {spacing}: ours {ours}, PowerPoint {drawn}"
        );
    }
}

/// One-line boxes held at the top, `H` at 100 pt, as PowerPoint
/// 16.113 for Mac drew them. A face whose single-line descent is at
/// least a quarter of the box keeps all the added leading above its
/// first line; past that the first baseline drops to three quarters
/// of the box less the descent beyond a quarter of the single pitch
/// (Gautami from 180 % to 190 %, Tunga 150 % to 160 %, Myanmar Text
/// 170 % to 180 %, Dubai 130 % to 140 %, Kartika 120 % to 130 %,
/// Meiryo 110 % to 120 %, Calibri and Arial from single up). Below
/// single spacing the baseline is the higher of the single line's
/// less the removed pitch and that spaced figure (Calibri at 50 % is
/// 44.9, not 33.9).
#[test]
fn a_deep_descent_keeps_the_leading_above_until_a_quarter_of_the_box_passes_it() {
    let calibri = share(1950.0, 550.0);
    let arial = share(1854.0, 434.0);
    let meiryo = share(2171.0, 901.0);
    let gautami = share(1892.0, 1664.0);
    let tunga = share(2048.0, 1352.0);
    let myanmar = share(2122.0, 1689.0);
    let dubai = share(1129.0, 559.0);
    let kartika = share(2013.0, 908.0);
    let readings = [
        (calibri, 0.5, 44.9),
        (calibri, 0.9, 81.9),
        (calibri, 1.0, 93.9),
        (calibri, 1.1, 98.9),
        (calibri, 2.0, 180.0),
        (calibri, 3.0, 270.0),
        (arial, 0.8, 73.0),
        (arial, 0.9, 85.0),
        (arial, 1.0, 97.0),
        (arial, 1.1, 98.9),
        (meiryo, 0.5, 39.9),
        (meiryo, 1.1, 97.0),
        (meiryo, 1.2, 103.0),
        (meiryo, 3.0, 265.0),
        (gautami, 0.5, 19.0),
        (gautami, 0.9, 55.0),
        (gautami, 1.0, 63.9),
        (gautami, 1.5, 123.9),
        (gautami, 1.8, 159.9),
        (gautami, 1.9, 145.0),
        (gautami, 3.0, 243.9),
        (tunga, 1.5, 132.0),
        (tunga, 1.6, 126.0),
        (myanmar, 1.7, 151.0),
        (myanmar, 1.8, 139.0),
        (dubai, 1.3, 116.0),
        (dubai, 1.4, 116.0),
        (kartika, 1.2, 107.1),
        (kartika, 1.3, 110.0),
    ];
    for (ascender, spacing, drawn) in readings {
        let ours = first_baseline_offset_pt(100.0, ascender, spacing, false);
        assert!(
            (ours - drawn).abs() <= 0.5,
            "ascender {ascender} at {spacing}: ours {ours}, PowerPoint {drawn}"
        );
    }
}

/// An exact `<a:spcPts>` height follows the same box: PowerPoint 16.113
/// for Mac set `H` in a top-held box at 8.96 pt in Arial 18 pt under
/// 11.88 pt spacing, 27.92 in Gautami 18 pt under 43.2 pt and 14.0 in
/// Calibri 40 pt under 19.2 pt, each as the factor of the single pitch
/// the height is ([`first_line_spacing_factor`]).
#[test]
fn an_exact_line_height_takes_the_same_first_line_box() {
    let arial = share(1854.0, 434.0);
    let gautami = share(1892.0, 1664.0);
    let calibri = share(1950.0, 550.0);
    for (size, ascender, height, drawn) in [
        (18.0, arial, 11.88, 8.96),
        (18.0, gautami, 43.2, 27.92),
        (40.0, calibri, 19.2, 14.0),
    ] {
        let spacing = height / (size * SINGLE_LINE_PITCH_EM);
        let ours =
            baseline_on_whole_point_pt(first_baseline_offset_pt(size, ascender, spacing, false));
        assert!(
            (ours - drawn).abs() <= SNAP_PT + 1e-9,
            "{size} pt under {height} pt: ours {ours}, PowerPoint {drawn}"
        );
    }
}

/// Paragraphs of 32, 28 and 20 pt in Calibri step by the part of
/// each box below its baseline and the part of the next above its
/// own: PowerPoint drew 35.04 and 25.92 pt at single spacing and
/// 30.96 and 24.0 at 90 %.
#[test]
fn a_smaller_line_steps_by_the_boxes_either_side_of_the_baselines() {
    let calibri = share(1950.0, 550.0);
    // The step between the two baselines as drawn: each on its whole point
    // below the block's top, the first line the larger one.
    let step = |above_size: f64, below_size: f64, spacing: f64| {
        let pitch = |size: f64| size * SINGLE_LINE_PITCH_EM * spacing;
        let below_prev = below_baseline_pt(above_size, calibri, pitch(above_size));
        let below_this = below_baseline_pt(below_size, calibri, pitch(below_size));
        let first = first_baseline_offset_pt(above_size, calibri, spacing, false);
        let second = first + below_prev + pitch(below_size) - below_this;
        baseline_on_whole_point_pt(second) - baseline_on_whole_point_pt(first)
    };
    for (a, b, spacing, drawn) in [
        (32.0, 28.0, 1.0, 35.04),
        (28.0, 20.0, 1.0, 25.92),
        (32.0, 28.0, 0.9, 30.96),
        (28.0, 20.0, 0.9, 24.0),
    ] {
        let ours = step(a, b, spacing);
        assert!(
            (ours - drawn).abs() <= 2.0 * SNAP_PT + 1e-9,
            "{a} to {b} pt at {spacing}: ours {ours}, PowerPoint {drawn}"
        );
    }
}

/// A percent `<a:spcBef>` is a share of the line pitch: 50 % before
/// a 28 pt paragraph added 15.84 pt in PowerPoint, 16.8 by the line
/// and 14 by the size.
#[test]
fn a_percent_space_before_is_a_share_of_the_line_pitch() {
    let ours = resolve_spacing_px(SpacingValue::Pct { value: 50_000.0 }, 28.0) / PX_PER_PT;
    assert!((ours - 16.8).abs() < 1e-9, "{ours}");
    // PowerPoint's 15.84 is read off two baselines, each drawn on a whole
    // point and stated within half a grid step of it.
    assert!((ours - 15.84).abs() <= 1.0 + 2.0 * SNAP_PT, "{ours}");
}
