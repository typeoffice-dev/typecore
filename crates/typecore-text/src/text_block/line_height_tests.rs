use super::{PX_PER_PT, fixed_line_height_pt, get_line_spacing, layout_paragraphs, line_height_pt};
use crate::text_wrap::WrapColumn;
use slideglance_font::text_measurer::HeuristicTextMeasurer;
use slideglance_font::text_model::{Paragraph, ParagraphProperties, RunProperties, TextRun};
use slideglance_units::{HundredthPt, Pt};

fn para(percent: Option<f64>, points: Option<HundredthPt>) -> Paragraph {
    let properties = ParagraphProperties {
        line_spacing: percent,
        line_spacing_points: points,
        ..ParagraphProperties::default()
    };
    Paragraph {
        runs: vec![TextRun {
            text: String::from("word"),
            properties: RunProperties {
                font_size: Some(Pt::new(18.0)),
                ..RunProperties::default()
            },
            field_type: None,
        }],
        properties,
        end_para_run_properties: None,
    }
}

#[test]
fn an_exact_point_height_ignores_the_size_it_would_have_scaled() {
    let p = para(None, Some(HundredthPt::new(3000)));
    assert!((line_height_pt(&p, 18.0, 0.0) - 30.0).abs() < 1e-9);
    assert!((line_height_pt(&p, 72.0, 0.0) - 30.0).abs() < 1e-9);
}

#[test]
fn a_percent_height_scales_the_single_pitch() {
    // 150 % of an 18 pt line's 1.2 pitch.
    let p = para(Some(150_000.0), None);
    assert!((line_height_pt(&p, 18.0, 0.0) - 32.4).abs() < 1e-9);
    assert_eq!(fixed_line_height_pt(&p), None);
}

#[test]
fn a_stated_percent_is_held_to_the_whole_percent() {
    // PowerPoint lays 95.5 % out as 96 %, 100.5 % as 101 % and anything
    // from 99.950 to 99.999 % as 100 % (text-metrics probe, `Line spacing`).
    for (stated, held) in [
        (95_000.0, 0.95),
        (95_450.0, 0.95),
        (95_500.0, 0.96),
        (99_950.0, 1.0),
        (99_999.0, 1.0),
        (100_450.0, 1.0),
        (100_500.0, 1.01),
    ] {
        let spacing = get_line_spacing(&para(Some(stated), None), 0.0);
        assert!((spacing - held).abs() < 1e-12, "{stated}: {spacing}");
    }
}

#[test]
fn the_block_layout_advances_a_line_by_its_exact_point_height() {
    // The height the block plans with is what the renderer draws
    // with, so a deck's planning and its drawing agree.
    let lines = layout_paragraphs(
        &[para(None, Some(HundredthPt::new(3000)))],
        18.0,
        false,
        &WrapColumn::new(1_000.0),
        0.0,
        1.0,
        &HeuristicTextMeasurer,
    );
    let advance = lines.lines.first().expect("one line").advance;
    assert!(
        (advance - 30.0 * PX_PER_PT).abs() < 1e-9,
        "advance={advance}"
    );
}

#[test]
fn a_block_that_does_not_wrap_breaks_at_a_line_break_only() {
    // PowerPoint breaks a `wrap="none"` body at `<a:br/>`, so the block
    // reserves room for the line the break starts and for no other.
    let mut p = para(None, None);
    let run = p.runs[0].clone();
    p.runs = vec![
        run.clone(),
        TextRun {
            text: String::from("\n"),
            ..run.clone()
        },
        run,
    ];
    let lines = layout_paragraphs(
        &[p],
        18.0,
        false,
        &WrapColumn::new(1.0),
        0.0,
        1.0,
        &HeuristicTextMeasurer,
    );
    assert_eq!(lines.lines.len(), 2);
}

/// A stored `lnSpcReduction` is taken off a percent spacing, 150 % less 20 % being 130 %,
/// and leaves an exact point height alone: PowerPoint 16.114 steps four 18 pt lines at
/// 150 % by 32.64 pt and by 28.0 pt under a 20 % reduction, and 30 pt lines by 30 pt with
/// and without it (`testing/powerpoint-probes/autofit`, `spacing.tsv`).
#[test]
fn a_line_reduction_comes_off_a_percent_and_leaves_an_exact_height() {
    let pct = para(Some(150_000.0), None);
    assert!((get_line_spacing(&pct, 0.2) - 1.3).abs() < 1e-12);
    assert!((line_height_pt(&pct, 18.0, 0.2) - 18.0 * 1.2 * 1.3).abs() < 1e-9);
    let single = para(None, None);
    assert!((get_line_spacing(&single, 0.2) - 0.8).abs() < 1e-12);
    let exact = para(None, Some(HundredthPt::new(3000)));
    assert!((line_height_pt(&exact, 18.0, 0.2) - 30.0).abs() < 1e-9);
}
