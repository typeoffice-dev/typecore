//! Where the columns of a vertical body of East Asian text stand
//! (SlideGlance 1's `text/column_rule.rs` tests): a turned body as its
//! horizontal lines, and a body standing its characters upright with its
//! first column offset by the face's centre, for Hangul, kana, Simplified
//! and Traditional Chinese alike; a Latin or a horizontal body keeps the
//! plain line-box pitch.

use slideglance_font::text_model::{
    BodyProperties, Paragraph, ParagraphProperties, RunProperties, TextBody, TextRun,
    TextVerticalType, VerticalAnchor,
};
use slideglance_font::{
    ColumnMeasurer, FontStyle, HeuristicTextMeasurer, Kinsoku, TextMeasurer, UprightMeasurer,
};
use slideglance_units::{Emu, Pt};

use super::{PX_PER_PT, draw_in};
use crate::drawn::frame::{placement, shifts_of};
use crate::drawn::layout::body_layout;
use crate::drawn::line_boxes::{ColumnRule, east_asian_column_rule};
use crate::drawn::prepare::prepare;

/// One run of Hangul, kana, Simplified Chinese and Traditional Chinese each.
const SCRIPTS: [(&str, &str); 4] = [
    ("Hang", "\u{D55C}\u{AD6D}\u{C5B4}"),
    ("Jpan", "\u{3072}\u{3089}\u{304C}\u{306A}"),
    ("Hans", "\u{7B80}\u{4F53}\u{4E2D}\u{6587}"),
    ("Hant", "\u{7E41}\u{9AD4}\u{4E2D}\u{6587}"),
];

/// Three paragraphs of `text` at `size_pt`, each a column of a body turned
/// `vert` in a frame with no insets.
fn body(vert: TextVerticalType, text: &str, size_pt: f64) -> TextBody {
    let paragraph = || Paragraph {
        runs: vec![TextRun {
            text: text.to_owned(),
            properties: RunProperties {
                font_size: Some(Pt::new(size_pt)),
                ..RunProperties::default()
            },
            field_type: None,
        }],
        properties: ParagraphProperties::default(),
        end_para_run_properties: None,
    };
    TextBody {
        paragraphs: vec![paragraph(), paragraph(), paragraph()],
        body_properties: BodyProperties {
            anchor: VerticalAnchor::T,
            margin_left: Emu::new(0),
            margin_right: Emu::new(0),
            margin_top: Emu::new(0),
            margin_bottom: Emu::new(0),
            vert,
            ..BodyProperties::default()
        },
    }
}

/// Each column's baseline in pt below the block's top, drawn in a 1828800
/// by 3657600 EMU frame by the character-class estimate.
///
/// A `mongolianVert` body moves each column across the frame after it is
/// pitched, by an amount read from the layout's placement; that move is
/// taken off, so what is left is where the column was pitched.
fn columns_pt(body: &TextBody) -> Vec<f64> {
    const FRAME: (f64, f64) = (192.0, 384.0);
    let drawn = draw_in(body, FRAME, &HeuristicTextMeasurer);
    let moves: Vec<f64> = if body.body_properties.vert == TextVerticalType::MongolianVert {
        let prepared = prepare(body, FRAME).body;
        let upright = UprightMeasurer::new(&HeuristicTextMeasurer);
        let kinsoku = Kinsoku::default();
        let layout = body_layout(
            &prepared,
            FRAME,
            &kinsoku,
            &ColumnMeasurer::new(&upright),
            1.0,
        );
        let columns = ColumnMeasurer::new(&HeuristicTextMeasurer);
        let placed = placement(&prepared, &layout, &kinsoku, false, &columns);
        shifts_of(&prepared, &layout, &placed)
            .iter()
            .map(|s| s.dy)
            .collect()
    } else {
        Vec::new()
    };
    drawn
        .lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let moved = moves.get(i).copied().unwrap_or(0.0);
            (line.baseline - moved - drawn.block_top) / PX_PER_PT
        })
        .collect()
}

/// The columns of an upright body of 18 pt East Asian text stand the
/// rounded half column plus the rounded centre of the face from the frame's
/// edge, and 21 and then 22 pt apart, for Hangul, kana and both Chinese
/// scripts alike.
#[test]
fn upright_columns_stand_where_the_drawing_puts_them_for_every_script() {
    let centre = HeuristicTextMeasurer.upright_centre(None, None);
    let first = (0.6_f64 * 18.0 + 0.5).floor() + (centre * 18.0 + 0.5).floor();
    for vert in [TextVerticalType::EaVert, TextVerticalType::MongolianVert] {
        for (script, text) in SCRIPTS {
            let columns = columns_pt(&body(vert, text, 18.0));
            assert_eq!(columns.len(), 3, "{vert:?} {script}");
            let got = [columns[0], columns[1] - columns[0], columns[2] - columns[1]];
            for (got, want) in got.iter().zip([first, 21.0, 22.0]) {
                assert!((got - want).abs() < 1e-6, "{vert:?} {script}: {columns:?}");
            }
        }
    }
}

/// A turned body (`vert`, `vert270`) stands its columns where the same
/// body laid horizontal stands its lines, for each script alike: PowerPoint
/// 16.113.4 for Mac turns the horizontal layout, whole points and all
/// (`testing/powerpoint-probes/vertical-text`, `turned`).
#[test]
fn turned_columns_stand_as_horizontal_lines_for_every_script() {
    for (script, text) in SCRIPTS {
        // Two characters, so a horizontal line of the narrower frame holds
        // each paragraph whole at 40 pt.
        let text: String = text.chars().take(2).collect();
        for size in [14.0, 16.0, 18.0, 22.0, 24.0, 32.0, 40.0] {
            let horizontal = columns_pt(&body(TextVerticalType::Horz, &text, size));
            assert_eq!(horizontal.len(), 3, "{script} at {size} pt");
            for vert in [TextVerticalType::Vert, TextVerticalType::Vert270] {
                assert_eq!(
                    columns_pt(&body(vert, &text, size)),
                    horizontal,
                    "{vert:?} {script} at {size} pt"
                );
            }
        }
    }
}

/// Only a body that stands East Asian characters upright takes a column
/// rule; a turned one steps by its line boxes.
#[test]
fn only_an_upright_body_takes_a_column_rule() {
    for vert in [TextVerticalType::Vert, TextVerticalType::Vert270] {
        let b = body(vert, SCRIPTS[0].1, 18.0);
        assert_eq!(
            east_asian_column_rule(&b, 18.0, 1.0, &Faces),
            None,
            "{vert:?}"
        );
    }
}

/// The East Asian rule is read from the body's East Asian characters: a
/// Latin body standing upright is pitched as the same words turned on their
/// side, and a horizontal East Asian body as horizontal Latin words.
#[test]
fn a_latin_or_a_horizontal_body_has_no_drift() {
    assert_eq!(
        columns_pt(&body(TextVerticalType::EaVert, "abc", 18.0)),
        columns_pt(&body(TextVerticalType::Vert, "abc", 18.0))
    );
    assert_eq!(
        columns_pt(&body(TextVerticalType::Horz, SCRIPTS[0].1, 18.0)),
        columns_pt(&body(TextVerticalType::Horz, "abc", 18.0))
    );
    assert_ne!(
        columns_pt(&body(TextVerticalType::EaVert, SCRIPTS[0].1, 18.0)),
        columns_pt(&body(TextVerticalType::EaVert, "abc", 18.0))
    );
}

/// Every character 10 px; the upright centre of the family asked first.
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

    fn get_ascender_ratio(&self, _: Option<&str>, _: Option<&str>) -> f64 {
        0.95
    }

    fn upright_centre(&self, family: Option<&str>, _: Option<&str>) -> f64 {
        if family == Some("East Asian") {
            0.436
        } else {
            0.347
        }
    }
}

/// An upright body's columns stand by its East Asian face, not the Latin face its runs
/// name first: PowerPoint 16.113.4 for Mac stood 18 and 24 pt columns of runs naming
/// Arial and Noto Sans CJK KR 19 and 24 pt from the right inset, where Noto's centre
/// (0.436) puts them and Arial's (0.347) would put them 17 and 22
/// (the feature deck's `text/vertical-pitch`).
#[test]
fn upright_columns_stand_by_the_east_asian_face() {
    let mut b = body(TextVerticalType::EaVert, SCRIPTS[1].1, 18.0);
    for paragraph in &mut b.paragraphs {
        for run in &mut paragraph.runs {
            run.properties.font_family = Some("Latin".to_owned());
            run.properties.font_family_ea = Some("East Asian".to_owned());
        }
    }
    let rule = east_asian_column_rule(&b, 18.0, 1.0, &Faces);
    assert_eq!(
        rule,
        Some(ColumnRule::Upright {
            size_pt: 18.0,
            centre_em: 0.436,
        })
    );
}
