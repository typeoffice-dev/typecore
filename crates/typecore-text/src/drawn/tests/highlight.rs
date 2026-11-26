//! How far a highlighted line's band reaches (SlideGlance 1's
//! `text/decoration.rs` highlight tests): as far as the face a character
//! falls back to, and as far as the break the line ends in, the break
//! between it and the next line and no other.

use slideglance_font::decoration::DecorationMetrics;
use slideglance_font::text_model::{ParagraphProperties, RunProperties, TextRun};
use slideglance_font::{FontStyle, Kinsoku, TextMeasurer};
use slideglance_units::Pt;

use super::{PX_PER_PT, body, paragraph};
use crate::drawn::{DrawRequest, DrawnBody, draw_body};

/// A measurer whose family `Tall` reaches 1.5 em above and 0.5 below, every
/// other family the fallback's figures, and whose runs draw a `#` in `Tall`
/// whatever family they name.
struct Faces;

impl Faces {
    fn of(family: Option<&str>) -> DecorationMetrics {
        if family == Some("Tall") {
            DecorationMetrics {
                highlight_above: 1.5,
                highlight_below: 0.5,
                ..DecorationMetrics::FALLBACK
            }
        } else {
            DecorationMetrics::FALLBACK
        }
    }
}

impl TextMeasurer for Faces {
    fn measure_text_width(
        &self,
        text: &str,
        font_size_pt: f64,
        _style: FontStyle,
        _font_family: Option<&str>,
        _font_family_ea: Option<&str>,
    ) -> f64 {
        text.chars().count() as f64 * font_size_pt
    }

    fn get_line_height_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
        1.2
    }

    fn get_ascender_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
        1.0
    }

    fn decoration_metrics(&self, family: Option<&str>, _: Option<&str>) -> DecorationMetrics {
        Self::of(family)
    }

    fn drawn_decoration_metrics(
        &self,
        text: &str,
        props: &RunProperties,
    ) -> Vec<DecorationMetrics> {
        let mut out = vec![Self::of(props.font_family.as_deref())];
        if text.contains('#') {
            out.push(Self::of(Some("Tall")));
        }
        out
    }
}

fn text_run(text: &str, family: &str) -> TextRun {
    TextRun {
        text: text.to_owned(),
        properties: RunProperties {
            font_family: Some(family.to_owned()),
            font_size: Some(Pt::new(20.0)),
            ..RunProperties::default()
        },
        field_type: None,
    }
}

/// One paragraph of `runs`, every run highlighted, drawn wide.
fn drawn(runs: Vec<TextRun>) -> DrawnBody {
    let all = |_: usize, _: usize| true;
    draw_body(
        &DrawRequest {
            body: &body(vec![paragraph(ParagraphProperties::default(), runs)]),
            width: 2000.0,
            height: 600.0,
            correction: 1.0,
            is_table_cell: false,
            kinsoku: &Kinsoku::default(),
            equations: None,
            highlighted: &all,
        },
        &Faces,
    )
}

/// Line `k`'s band, in pt above and below its baseline.
fn band(drawn: &DrawnBody, k: usize) -> (f64, f64) {
    let (above, below) = drawn.lines[k]
        .highlight_band
        .expect("the line is highlighted");
    (above / PX_PER_PT, below / PX_PER_PT)
}

#[test]
fn a_highlight_reaches_as_far_as_a_face_a_character_falls_back_to() {
    let plain = band(&drawn(vec![text_run("xy", "A")]), 0);
    let fallen = band(&drawn(vec![text_run("x#y", "A")]), 0);
    assert_eq!(fallen, (30.0, 10.0), "{plain:?} then {fallen:?}");
    assert!(plain.0 < fallen.0 && plain.1 < fallen.1);
}

#[test]
fn a_highlight_reaches_as_far_as_the_break_the_line_ends_in() {
    let without = band(&drawn(vec![text_run("xy", "A")]), 0);
    let with = drawn(vec![
        text_run("xy", "A"),
        text_run("\n", "Tall"),
        text_run("z", "A"),
    ]);
    assert_eq!(
        band(&with, 0),
        (30.0, 10.0),
        "{without:?} then {:?}",
        band(&with, 0)
    );
    assert!(without.0 < band(&with, 0).0);
}

/// `Hx`, a break, `Hy`, a break, a blank line, a break, `Hz`: each line
/// ends in the break between it and the next, so only the first line, whose
/// break is `Tall`, reaches as far as `Tall`.
#[test]
fn a_line_ends_in_the_break_between_it_and_the_next_line() {
    let drawn = drawn(vec![
        text_run("Hx", "A"),
        text_run("\n", "Tall"),
        text_run("Hy", "A"),
        text_run("\n", "A"),
        text_run("\n", "Tall"),
        text_run("Hz", "A"),
    ]);
    let tall = (30.0, 10.0);
    assert_eq!(band(&drawn, 0), tall);
    assert_ne!(band(&drawn, 1), tall);
    let last = drawn.lines.last().expect("Hz's line");
    assert_ne!(
        last.highlight_band
            .map(|(a, b)| (a / PX_PER_PT, b / PX_PER_PT)),
        Some(tall)
    );
}
