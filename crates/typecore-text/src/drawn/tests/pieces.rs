//! A run's characters placed as the glyphs the measurer shaped: casing,
//! kerning, scripts, direction, superscripts and spelt-out runs
//! (SlideGlance 1's `text/path_mode` segment tests).

use typecore_font::text_model::{ParagraphProperties, TextCaps};
use typecore_units::HundredthPt;

use super::*;
use crate::drawn::SCRIPT_SHARE;
use crate::drawn::pieces::{is_letter_spacing_trick, script_offset_pt};

fn one_paragraph(runs: Vec<TextRun>) -> TextBody {
    body(vec![paragraph(ParagraphProperties::default(), runs)])
}

fn caps(caps: Option<TextCaps>) -> DrawnBody {
    let mut r = run("PowerPoint", 20.0);
    r.properties.caps = caps;
    draw(&one_paragraph(vec![r]))
}

#[test]
fn a_run_stating_no_casing_is_one_piece_of_its_own_glyphs() {
    let drawn = caps(None);
    let all = pieces(&drawn);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].text, "PowerPoint");
    assert_eq!(all[0].glyphs.len(), 10);
    assert_eq!(all[0].run, 0);
}

#[test]
fn all_caps_draws_capitals_at_one_size_in_one_piece() {
    let plain = caps(None);
    let capped = caps(Some(TextCaps::All));
    let all = pieces(&capped);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].text, "POWERPOINT");
    assert_ne!(pieces(&plain)[0].glyphs, all[0].glyphs);
}

/// `PowerPoint` splits into `P`, `OWER`, `P`, `OINT`: the capitals at the
/// run's own size, the rest at 0.8 of it, every piece naming the one run the
/// deck stated and measuring its lines and its highlight by that run's size.
#[test]
fn small_caps_splits_the_run_where_the_casing_changes() {
    let drawn = caps(Some(TextCaps::Small));
    let all = pieces(&drawn);
    let texts: Vec<&str> = all.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(texts, ["P", "OWER", "P", "OINT"]);
    assert!(all.iter().all(|p| p.run == 0));
    assert!((all[0].size_pt - 20.0).abs() < 1e-9);
    assert!((all[1].size_pt - 16.0).abs() < 1e-9);
    assert!(all.iter().all(|p| (p.run_size_pt() - 20.0).abs() < 1e-9));
    assert_eq!(all[0].glyphs[0].id, all[2].glyphs[0].id);
    assert!((all[0].width - all[2].width).abs() < 1e-9);
}

/// A line of small letters alone is as high as one of capitals, and its baseline stands where
/// theirs does (`testing/powerpoint-probes/small-capitals`: 24 pt from line to line at 20 pt).
#[test]
fn a_line_of_small_capitals_stands_as_the_runs_size_sets_it() {
    let baselines = |caps: Option<TextCaps>| -> Vec<f64> {
        let mut words = run("small\nsmall", 20.0);
        words.properties.caps = caps;
        let drawn = draw(&one_paragraph(vec![words]));
        drawn.lines.iter().map(|line| line.baseline).collect()
    };
    assert_eq!(baselines(Some(TextCaps::Small)), baselines(None));
}

/// `@kern` applies kerning at sizes from its threshold up: `AV` at 18 pt
/// with a 12 pt threshold draws its `V` nearer than unkerned; at 12 pt with
/// a 15 pt threshold it draws as unkerned.
#[test]
fn kerning_applies_from_its_threshold_up() {
    let v_at = |size: f64, kern: Option<i64>| {
        let mut r = run("AV", size);
        r.properties.kern = kern.map(HundredthPt::new);
        pieces(&draw(&one_paragraph(vec![r])))[0].glyphs[1].x
    };
    assert!(v_at(18.0, Some(1200)) < v_at(18.0, None) - 0.1);
    assert!((v_at(12.0, Some(1500)) - v_at(12.0, None)).abs() < 1e-9);
}

/// Each glyph stands where the measured advances before it put it, so the
/// line drawn is the line measured: the piece's width is the sum, and the
/// next piece starts at its end.
#[test]
fn glyphs_stand_on_the_measured_advances() {
    let drawn = draw(&one_paragraph(vec![
        run("Hello", 18.0),
        run(" world", 18.0),
    ]));
    let all = pieces(&drawn);
    let hello = all[0];
    let mut pen = hello.x;
    for glyph in &hello.glyphs {
        assert!((glyph.x - pen).abs() < 1e-9);
        pen += glyph.advance;
    }
    assert!((hello.x + hello.width - all[1].x).abs() < 1e-9);
    assert!((pen - all[1].x).abs() < 1e-6);
}

/// A right-to-left part stands its first character at its right: the
/// Hebrew `שלום` is drawn with its first letter rightmost, and a Latin word
/// after it in a left-to-right run keeps its order.
#[test]
fn a_right_to_left_part_stands_its_first_character_at_the_right() {
    let drawn = draw(&one_paragraph(vec![run(
        "\u{05E9}\u{05DC}\u{05D5}\u{05DD}",
        18.0,
    )]));
    let glyphs = &pieces(&drawn)[0].glyphs;
    assert_eq!(glyphs.len(), 4);
    let x_of = |cluster: usize| {
        glyphs
            .iter()
            .find(|g| g.cluster == cluster)
            .expect("a glyph")
            .x
    };
    assert!(x_of(0) > x_of(1) && x_of(1) > x_of(2) && x_of(2) > x_of(3));
    let latin = draw(&one_paragraph(vec![run("abc", 18.0)]));
    let g = &pieces(&latin)[0].glyphs;
    assert!(g[0].x < g[1].x && g[1].x < g[2].x);
}

/// Arabic and Hebrew alike: a paragraph's runs stand in visual order, the
/// last run of a right-to-left paragraph leftmost.
#[test]
fn a_right_to_left_paragraphs_runs_stand_in_visual_order() {
    for (first, second) in [
        ("\u{05D0}\u{05D1} ", "\u{05D2}\u{05D3}"),
        ("\u{0645}\u{0631} ", "\u{062D}\u{0628}"),
    ] {
        let props = ParagraphProperties {
            rtl: true,
            ..ParagraphProperties::default()
        };
        let drawn = draw(&body(vec![paragraph(
            props,
            vec![run(first, 18.0), run(second, 18.0)],
        )]));
        let all = pieces(&drawn);
        let by_run = |r: usize| all.iter().find(|p| p.run == r).expect("a piece").x;
        assert!(by_run(1) < by_run(0), "{first}{second}");
    }
}

/// A raised or lowered run stands where PowerPoint 16.113.4 for Mac stood it
/// (`testing/powerpoint-probes/ppt-findings`, `scripts-*`): the shift's share
/// of the stated size above the line, or that share less a point below it,
/// in whole points; the run is drawn at two thirds of the stated size.
#[test]
fn a_superscript_rises_and_a_subscript_drops_as_powerpoint_sets_them() {
    let measured: [(f64, [f64; 8]); 3] = [
        (12.0, [1.0, 4.0, 6.0, 12.0, 0.0, -2.0, -4.0, -5.0]),
        (24.0, [2.0, 7.0, 12.0, 24.0, -1.0, -5.0, -9.0, -11.0]),
        (48.0, [5.0, 14.0, 24.0, 48.0, -4.0, -11.0, -18.0, -23.0]),
    ];
    let shifts = [10.0, 30.0, 50.0, 100.0, -10.0, -25.0, -40.0, -50.0];
    for (stated, raised) in measured {
        for (shift, up) in shifts.iter().zip(raised) {
            assert_eq!(
                script_offset_pt(*shift, stated),
                -up,
                "{shift} % at {stated} pt"
            );
        }
    }
    let shifted = |baseline: f64| {
        let mut r = run("x", 24.0 * SCRIPT_SHARE);
        r.properties.baseline = baseline;
        let drawn = draw(&one_paragraph(vec![r]));
        drawn.lines[0].pieces[0].baseline - drawn.lines[0].baseline
    };
    assert!((shifted(30.0) + 7.0 * PX_PER_PT).abs() < 1e-9);
    assert!((shifted(-25.0) - 5.0 * PX_PER_PT).abs() < 1e-9);
    assert!(shifted(0.0).abs() < 1e-9);
}

/// A run spelling its East Asian characters out with spaces between them
/// takes a fifth of its size more for every space; plain text does not.
#[test]
fn a_spelt_out_east_asian_run_widens_its_spaces() {
    assert!(is_letter_spacing_trick("평 가 항 목"));
    assert!(!is_letter_spacing_trick("평가 항목 표"));
    assert!(!is_letter_spacing_trick("a b c d"));
    assert!(!is_letter_spacing_trick("평 가"));
    let measurer = HeuristicTextMeasurer;
    let width = |text: &str| {
        pieces(&draw_in(
            &one_paragraph(vec![run(text, 18.0)]),
            (960.0, 540.0),
            &measurer,
        ))[0]
            .width
    };
    let space = measurer.measure_run_width(
        " ",
        18.0,
        typecore_font::FontStyle::default(),
        &run(" ", 18.0).properties,
        None,
    );
    let plain: f64 = width("평가항목") + 3.0 * space;
    let spelt = width("평 가 항 목");
    assert!((spelt - plain - 3.0 * 0.2 * 18.0 * PX_PER_PT).abs() < 0.01);
}

/// A tab is drawn as nothing: its advance moves the next piece, and a run
/// carrying one draws the rest as pieces either side of it.
#[test]
fn a_tab_draws_no_piece() {
    let drawn = draw(&one_paragraph(vec![run("a\tb", 18.0)]));
    let texts: Vec<&str> = pieces(&drawn).iter().map(|p| p.text.as_str()).collect();
    assert_eq!(texts, ["a", "b"]);
}

/// A measurer that measures a run but shapes no glyph for it places the run
/// with its width and no glyphs, so its lines still have a length to draw.
#[test]
fn a_run_measured_but_not_shaped_keeps_its_width_and_draws_no_glyph() {
    let drawn = estimate(&body(vec![paragraph(
        ParagraphProperties::default(),
        vec![run("Hi", 18.0)],
    )]));
    let pieces = pieces(&drawn);
    assert_eq!(pieces.len(), 1);
    assert!(pieces[0].width > 0.0);
    assert!(pieces[0].glyphs.is_empty());
}
