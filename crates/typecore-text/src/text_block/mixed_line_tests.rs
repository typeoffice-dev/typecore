use super::*;

use slideglance_font::kinsoku::Kinsoku;
use slideglance_font::text_measurer::FontStyle;
use slideglance_font::text_model::ParagraphProperties;

/// Where a top-anchored box with no extra spacing draws a first
/// baseline of ratio `ratio` at `size` pt, in whole points.
fn drawn(size: f64, ratio: f64) -> f64 {
    baseline_on_whole_point_pt(first_baseline_offset_pt(size, ratio, 1.0, false))
}

/// Each face's single-line share, 1.2 of the size split by its win
/// ascent and descent.
fn share(ascent: f64, descent: f64) -> f64 {
    SINGLE_LINE_PITCH_EM * ascent / (ascent + descent)
}

/// The share of a line set in faces of `shares`.
fn mixed(shares: &[f64]) -> f64 {
    line_ascender_ratio(shares.iter().copied()).expect("a face")
}

/// The first-line probe: Calibri (0.936) beside each East Asian face,
/// in each of the four scripts (CJK equality), drawn by PowerPoint 16
/// at 11, 23 and 45 pt below the inset for 12, 24 and 48 pt, and Yu
/// Gothic's at 11, 22 and 44.
#[test]
fn calibri_beside_each_east_asian_face_lands_where_powerpoint_drew_it() {
    let calibri = share(1950.0, 550.0);
    let cases = [
        ("Malgun Gothic", share(2229.0, 495.0), [11.0, 23.0, 45.0]),
        ("Yu Gothic", share(2017.0, 619.0), [11.0, 22.0, 44.0]),
        ("Microsoft YaHei", 0.9620, [11.0, 23.0, 45.0]),
        (
            "Microsoft JhengHei",
            share(2203.0, 521.0),
            [11.0, 23.0, 45.0],
        ),
    ];
    for (face, ratio, expected) in cases {
        let line = mixed(&[calibri, ratio]);
        for (size, want) in [12.0, 24.0, 48.0].into_iter().zip(expected) {
            assert_eq!(drawn(size, line), want, "{face} at {size} pt: ratio {line}");
        }
    }
}

/// The text-metrics probe's pairs, as README `Mixed faces` gives them:
/// the largest part above over the largest parts above and below.
#[test]
fn the_largest_parts_give_the_probes_shares() {
    let calibri = share(1950.0, 550.0);
    let noto_cjk = share(1160.0, 288.0);
    let arial = share(1854.0, 434.0);
    for (faces, want) in [
        ([calibri, noto_cjk], 0.94146),
        ([calibri, share(2229.0, 495.0)], 0.94573),
        ([calibri, share(2017.0, 619.0)], 0.92233),
        ([calibri, share(2171.0, 901.0)], 0.87208),
        ([calibri, share(2203.0, 521.0)], 0.94337),
        ([arial, noto_cjk], 0.96350),
        ([arial, share(2171.0, 901.0)], 0.88109),
        ([share(1069.0, 293.0), noto_cjk], 0.94597),
    ] {
        let ours = mixed(&faces);
        assert!(
            (ours - want).abs() < 5e-6,
            "{faces:?}: {ours}, the probe {want}"
        );
    }
}

/// The `한x` witness: Yu Gothic, Microsoft YaHei and Microsoft
/// JhengHei with their Hangul drawn in Malgun Gothic stood where ratios
/// of 0.9248 to 0.9350, 0.9648 to 0.9713 and 0.9722 to 0.9742 put them.
#[test]
fn the_hangul_in_malgun_gothic_witness_still_holds() {
    let malgun = share(2229.0, 495.0);
    for (own, low, high) in [
        (0.9182, 0.9248, 0.9350),
        (0.9620, 0.9648, 0.9713),
        (0.9705, 0.9722, 0.9742),
    ] {
        let line = mixed(&[own, malgun]);
        assert!((low..=high).contains(&line), "{own}: {line}");
    }
}

/// PowerPoint 16.113 for Mac, 100 pt `Hxg` `<a:br>` `Hxg` in a top-anchored
/// box: the first baseline in pt, by the text's face and the break's, as
/// its PDF stated it (within 0.12 pt of the whole point PowerPoint drew it
/// on). The break's Latin face joins the first line's faces.
#[test]
fn a_break_in_another_face_joins_the_line_it_ends() {
    let ms_gothic = share(0.859, 0.141);
    let arial = share(0.905, 0.212);
    let meiryo = share(1.060, 0.440);
    let calibri = share(0.952, 0.269);
    for (text, brk, drawn) in [
        (ms_gothic, calibri, 96.00),
        (ms_gothic, meiryo, 89.04),
        (arial, calibri, 94.08),
        (arial, meiryo, 88.08),
        (meiryo, calibri, 86.88),
    ] {
        let ours = baseline_on_whole_point_pt(first_baseline_offset_pt(
            100.0,
            mixed(&[text, brk]),
            1.0,
            false,
        ));
        assert!(
            (ours - drawn).abs() <= 0.12 + 1e-9,
            "text {text:.4} break {brk:.4}: ours {ours}, PowerPoint {drawn}"
        );
    }
}

/// Every character 10 px; each family's share as the first-line probe
/// measured it, for the faces the measurer reads by family.
struct Faces;

impl TextMeasurer for Faces {
    fn measure_text_width(
        &self,
        text: &str,
        _: f64,
        _: FontStyle,
        _: Option<&str>,
        _: Option<&str>,
    ) -> f64 {
        10.0 * text.chars().count() as f64
    }

    fn get_line_height_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
        SINGLE_LINE_PITCH_EM
    }

    fn get_ascender_ratio(&self, family: Option<&str>, _: Option<&str>) -> f64 {
        match family {
            Some("MS Gothic") => share(0.859, 0.141),
            Some("Calibri") => share(0.952, 0.269),
            _ => share(0.905, 0.212),
        }
    }
}

fn run(text: &str, face: &str) -> TextRun {
    TextRun {
        text: text.to_owned(),
        properties: RunProperties {
            font_family: Some(face.to_owned()),
            font_size: Some(Pt::new(100.0)),
            ..RunProperties::default()
        },
        field_type: None,
    }
}

fn para(runs: Vec<TextRun>) -> Paragraph {
    Paragraph {
        runs,
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    }
}

fn place(paragraphs: &[Paragraph], width: f64) -> Vec<PlacedLine> {
    let at = BlockBox {
        width,
        height: 2000.0,
        margin_left: 0.0,
        margin_right: 0.0,
        margin_top: 0.0,
        margin_bottom: 0.0,
        anchor: BlockAnchor::Top,
        is_table_cell: false,
        spc_first_last_para: false,
        face_lines: false,
    };
    place_paragraphs(
        paragraphs,
        at,
        18.0,
        true,
        0.0,
        1.0,
        false,
        &Kinsoku::default(),
        &Faces,
    )
}

/// A break in another face moves the line it ends, first or later, and
/// no other: the line boxes step past it by its own parts, so the line
/// after keeps its place. A break in the text's own face moves nothing.
#[test]
fn a_break_in_another_face_moves_the_line_it_ends_alone() {
    let other = [
        para(vec![run("Hxg", "MS Gothic")]),
        para(vec![
            run("Hxg", "MS Gothic"),
            run("\n", "Calibri"),
            run("Hxg", "MS Gothic"),
            run("\n", "Calibri"),
            run("Hxg", "MS Gothic"),
        ]),
    ];
    let same = [
        para(vec![run("Hxg", "MS Gothic")]),
        para(vec![
            run("Hxg", "MS Gothic"),
            run("\n", "MS Gothic"),
            run("Hxg", "MS Gothic"),
            run("\n", "MS Gothic"),
            run("Hxg", "MS Gothic"),
        ]),
    ];
    let (moved, level) = (place(&other, 2000.0), place(&same, 2000.0));
    assert_eq!(moved.len(), 4);
    let lifted_pt = |i: usize| (level[i].baseline - moved[i].baseline) / PX_PER_PT;
    let text = share(0.859, 0.141);
    let both = mixed(&[text, share(0.952, 0.269)]);
    // Each baseline is drawn on its whole point, so a lift is the parts'
    // difference to within a point.
    for i in [1, 2] {
        let want = 100.0 * (text - both);
        assert!(
            (lifted_pt(i) - want).abs() < 1.0,
            "line {i}: lifted {} pt, the parts {want}",
            lifted_pt(i)
        );
    }
    for i in [0, 3] {
        assert!(lifted_pt(i).abs() < 1e-6, "line {i}: {moved:?} {level:?}");
    }
}

/// A space before stated in points counts in whole points, a half
/// going up (first-line probe, slide 8).
#[test]
fn a_space_before_in_points_counts_whole_points() {
    let px = |hundredths: i64| {
        resolve_spacing_px(
            SpacingValue::Pts {
                value: slideglance_units::HundredthPt::new(hundredths),
            },
            18.0,
        ) / PX_PER_PT
    };
    for (stated, counted) in [
        (1417, 14.0),
        (1440, 14.0),
        (1450, 15.0),
        (1525, 15.0),
        (1550, 16.0),
    ] {
        assert!(
            (px(stated) - counted).abs() < 1e-9,
            "{stated}: {}",
            px(stated)
        );
    }
}

/// A line of one face, or of faces all at one share, keeps it exactly.
#[test]
fn one_face_keeps_its_own_ratio() {
    assert_eq!(line_ascender_ratio([0.936]), Some(0.936));
    assert_eq!(line_ascender_ratio([0.936, 0.936]), Some(0.936));
    assert_eq!(line_ascender_ratio(std::iter::empty()), None);
}

/// A first line that wraps takes the faces drawn on it alone: a paragraph
/// of an MS Gothic run and a Calibri run wrapped after the first stands its
/// first line at MS Gothic's share, not at the share of the two faces the
/// paragraph holds, which its last line, the Calibri run and its mark,
/// takes.
#[test]
fn a_wrapped_first_line_takes_its_own_faces() {
    let paragraph = [para(vec![run("Hxg ", "MS Gothic"), run("Hxg", "Calibri")])];
    let placed = place(&paragraph, 45.0);
    assert_eq!(placed.len(), 2, "{placed:?}");
    let ms_gothic = share(0.859, 0.141);
    let first = baseline_on_whole_point_pt(first_baseline_offset_pt(100.0, ms_gothic, 1.0, false));
    assert!(
        (placed[0].baseline / PX_PER_PT - first).abs() < 1e-9,
        "{} pt, MS Gothic's share puts it at {first}",
        placed[0].baseline / PX_PER_PT
    );
    let both = mixed(&[ms_gothic, share(0.952, 0.269)]);
    let paragraph_whole =
        baseline_on_whole_point_pt(first_baseline_offset_pt(100.0, both, 1.0, false));
    assert_ne!(
        first, paragraph_whole,
        "the premise: the two shares set two points"
    );
}

/// Lines whose boxes meet have word strips that meet, although each
/// baseline is drawn on its own whole point: the rounding goes into
/// a strip's height, and every strip holds its own drawn baseline, a line
/// a break in another face ends among them.
#[test]
fn word_strips_meet_where_the_line_boxes_do() {
    // At 11 and 13 pt the pitch is 13.2 and 15.6 pt, so the baselines fall
    // at fractions of a point that differ from line to line.
    let at_size = |size: f64| -> Vec<Paragraph> {
        (0..6)
            .map(|_| {
                let mut r = run("Hxg", "Calibri");
                r.properties.font_size = Some(Pt::new(size));
                para(vec![r])
            })
            .collect()
    };
    let (eleven, thirteen) = (at_size(11.0), at_size(13.0));
    let broken = [
        para(vec![
            run("Hxg", "MS Gothic"),
            run("\n", "Calibri"),
            run("Hxg", "MS Gothic"),
            run("\n", "MS Gothic"),
            run("Hxg", "MS Gothic"),
        ]),
        para(vec![run("Hxg", "MS Gothic")]),
    ];
    let mut rounded = false;
    for paragraphs in [&eleven[..], &thirteen[..], &broken[..]] {
        let placed = place(paragraphs, 2000.0);
        let strips = word_strips(&placed);
        assert_eq!(strips.len(), placed.len());
        for (i, pair) in placed.windows(2).enumerate() {
            let (this, next) = (&pair[0], &pair[1]);
            let step = next.baseline - this.baseline;
            rounded |= (step - this.line.advance - next.line.gap_before).abs() > 1e-6;
            if (this.line.advance - this.line.height).abs() < 1e-9 && next.line.gap_before == 0.0 {
                assert!(
                    (strips[i].top + strips[i].height - strips[i + 1].top).abs() < 1e-9,
                    "line {i}: {strips:?} {placed:?}"
                );
            }
        }
        for (strip, line) in strips.iter().zip(&placed) {
            assert!(
                strip.top < line.baseline && line.baseline < strip.top + strip.height,
                "{strip:?} {line:?}"
            );
        }
        let (Some(last_strip), Some(last_line)) = (strips.last(), placed.last()) else {
            panic!("no lines placed");
        };
        assert!((last_strip.height - last_line.line.height).abs() < 1e-9);
    }
    assert!(rounded, "no baseline was rounded off its line step");
}
