//! Lines holding runs of several sizes, laid out and drawn where PowerPoint
//! sets them (`testing/powerpoint-probes/ppt-findings`, `mixed-sizes`).

use slideglance_font::Kinsoku;
use slideglance_font::text_measurer::{FontStyle, TextMeasurer};
use slideglance_font::text_model::{ParagraphProperties, RunProperties, TextRun};
use slideglance_units::Pt;

use super::{PX_PER_PT, body, draw_in, paragraph};
use crate::drawn::frame::placement;
use crate::drawn::layout::body_layout;
use crate::drawn::prepare::prepare;

/// 1.2 of the size split by win ascent and descent: Calibri, and Noto Sans
/// CJK KR 2.004 (the face PowerPoint drew).
const CALIBRI: f64 = 1.2 * 1950.0 / 2500.0;
const NOTO: f64 = 1.2 * 1160.0 / 1448.0;

/// Every character 10 px; each face's ascender ratio.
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
        1.2
    }

    fn get_ascender_ratio(&self, family: Option<&str>, _: Option<&str>) -> f64 {
        match family {
            Some("Noto Sans CJK KR") => NOTO,
            _ => CALIBRI,
        }
    }
}

fn run(text: &str, size: f64, face: &str) -> TextRun {
    TextRun {
        text: text.to_owned(),
        properties: RunProperties {
            font_family: Some(face.to_owned()),
            font_size: Some(Pt::new(size)),
            ..RunProperties::default()
        },
        field_type: None,
    }
}

/// A case: its name, each paragraph's runs, and the two baselines PowerPoint drew, in pt.
type Case<'a> = (&'a str, Vec<Vec<TextRun>>, [f64; 2]);

/// PowerPoint 16.113.4 for Mac stood each line's baseline at these whole
/// points below the box: the largest run on a line sets its box, in its own
/// face, both for where the line stands and for the step to the next.
#[test]
fn the_largest_run_on_a_line_sets_its_box() {
    let c = |text: &str, size: f64| run(text, size, "Calibri");
    let n = |text: &str, size: f64| run(text, size, "Noto Sans CJK KR");
    let cases: Vec<Case<'_>> = vec![
        (
            "20+24",
            vec![vec![c("Ab ", 20.0), c("Cd", 24.0)], vec![c("Ab", 20.0)]],
            [22.0, 48.0],
        ),
        (
            "24+20",
            vec![vec![c("Ab ", 24.0), c("Cd", 20.0)], vec![c("Ab", 20.0)]],
            [22.0, 48.0],
        ),
        (
            "12+36",
            vec![vec![c("Ab ", 12.0), c("Cd", 36.0)], vec![c("Ab", 12.0)]],
            [34.0, 54.0],
        ),
        (
            "20/20+24",
            vec![vec![c("Ab", 20.0)], vec![c("Ab ", 20.0), c("Cd", 24.0)]],
            [19.0, 46.0],
        ),
        (
            "cal12+noto36",
            vec![vec![c("Ab ", 12.0), n("가", 36.0)], vec![c("Ab", 12.0)]],
            [35.0, 54.0],
        ),
    ];
    let kinsoku = Kinsoku::default();
    let size = (293.0, 160.0);
    let mut wrong = Vec::new();
    for (name, paragraphs, want) in cases {
        let b = body(
            paragraphs
                .into_iter()
                .map(|runs| paragraph(ParagraphProperties::default(), runs))
                .collect(),
        );
        let drawn: Vec<f64> = draw_in(&b, size, &Faces)
            .lines
            .iter()
            .map(|l| l.baseline / PX_PER_PT)
            .collect();
        let prepared = prepare(&b, size).body;
        let layout = body_layout(&prepared, size, &kinsoku, &Faces, 1.0);
        let placed: Vec<f64> = placement(&prepared, &layout, &kinsoku, false, &Faces)
            .iter()
            .map(|l| l.baseline / PX_PER_PT)
            .collect();
        for (k, w) in want.iter().enumerate() {
            let (d, p) = (drawn.get(k).copied(), placed.get(k).copied());
            let near = |v: Option<f64>| v.is_some_and(|v| (v - w).abs() < 1e-6);
            if !near(d) || !near(p) {
                wrong.push(format!(
                    "{name} line {k}: drawn {d:?}, placed {p:?}, PowerPoint {w}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
