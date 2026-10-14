//! F9 of plan 14: where a line breaks under the kinsoku tables, per
//! script, on the bundled Noto Sans CJK KR face (which carries Hangul,
//! kana and Han alike), so the break position is read against real
//! advances and not the heuristic's.
//!
//! Two cases per script: a character that may not open a line is
//! pulled back with the character before it, and one that may not
//! close a line is pushed onto the next. The paragraphs state
//! `hangingPunct="0"`, so nothing is allowed past the column's edge and
//! a full stop that does not fit moves down; with the attribute on, or
//! absent, `PowerPoint` hangs it instead, which `text_wrap`'s own cases
//! hold.
//!
//! The column width for each case is measured from the face: the width
//! of the characters that are meant to fit, plus half a pixel, so the
//! next character is the first that does not.

mod common;

use std::sync::Arc;

use slideglance_font::text_model::{Paragraph, ParagraphProperties, RunProperties, TextRun};
use slideglance_font::{
    FontStyle, OpentypeTextMeasurer, SetFont, TextMeasurer, WrappedLine, font_set_measurer,
    wrap_paragraph,
};
use slideglance_units::Pt;

const FAMILY: &str = "Noto Sans CJK KR";
const SIZE_PT: f64 = 18.0;

fn measurer() -> OpentypeTextMeasurer {
    let bytes = common::font("NotoSansCJKkr-Regular.otf");
    font_set_measurer(&[SetFont {
        bytes: Arc::new(bytes),
        family: Some(FAMILY.to_string()),
    }])
    .expect("the face measures")
}

/// The language each script's sample is set in: `PowerPoint` applies
/// the East Asian rules to a run by its language, and to none in a run
/// naming no East Asian language.
fn language_of(text: &str) -> &'static str {
    if text.chars().any(|c| ('\u{AC00}'..='\u{D7AF}').contains(&c)) {
        "ko-KR"
    } else if text.chars().any(|c| ('\u{3040}'..='\u{30FF}').contains(&c)) {
        "ja-JP"
    } else if text.contains('體') {
        "zh-TW"
    } else {
        "zh-CN"
    }
}

fn paragraph(text: &str) -> Paragraph {
    Paragraph {
        runs: vec![TextRun {
            text: text.to_string(),
            properties: RunProperties {
                lang: Some(language_of(text).to_string()),
                font_size: Some(Pt::new(SIZE_PT)),
                font_family: Some(FAMILY.to_string()),
                font_family_ea: Some(FAMILY.to_string()),
                ..RunProperties::default()
            },
            field_type: None,
        }],
        properties: ParagraphProperties {
            hanging_punctuation: Some(false),
            ..ParagraphProperties::default()
        },
        end_para_run_properties: None,
    }
}

fn width_of(measurer: &dyn TextMeasurer, text: &str) -> f64 {
    measurer.measure_text_width(
        text,
        SIZE_PT,
        FontStyle::default(),
        Some(FAMILY),
        Some(FAMILY),
    )
}

fn line_texts(lines: &[WrappedLine]) -> Vec<String> {
    lines
        .iter()
        .map(|line| line.segments.iter().map(|s| s.text.as_str()).collect())
        .collect()
}

/// Wraps `text` in a column that fits exactly `fits` and returns the lines.
fn wrap_fitting(measurer: &dyn TextMeasurer, text: &str, fits: &str) -> Vec<String> {
    let width = width_of(measurer, fits) + 0.5;
    assert!(
        width_of(measurer, text) > width,
        "the text must overflow the column for a break to happen"
    );
    line_texts(&wrap_paragraph(
        &paragraph(text),
        width,
        SIZE_PT,
        1.0,
        measurer,
    ))
}

/// A character that may not open a line is pulled back with the one
/// before it. The column fits the text up to and not including the
/// full stop, so the greedy break would land in front of it; the
/// tables move the break one character earlier. Korean breaks between
/// words (a Hangul word is never split), so its break moves back to
/// the space.
#[test]
fn a_no_start_character_is_pulled_back_in_every_script() {
    let m = measurer();
    for (script, text, fits, first, second_starts) in [
        (
            "Korean",
            "안녕 하세요。 반갑습니다",
            "안녕 하세요",
            "안녕",
            "하세요。",
        ),
        (
            "Japanese",
            "仮名は文字。漢字と交ぜて",
            "仮名は文字",
            "仮名は文",
            "字。",
        ),
        (
            "Simplified Chinese",
            "简化字是形式。这个方案",
            "简化字是形式",
            "简化字是形",
            "式。",
        ),
        (
            "Traditional Chinese",
            "正體字是形式。這些字形",
            "正體字是形式",
            "正體字是形",
            "式。",
        ),
    ] {
        let lines = wrap_fitting(&m, text, fits);
        assert_eq!(
            lines[0], first,
            "{script}: the line before the full stop: {lines:?}"
        );
        assert!(
            lines[1].starts_with(second_starts),
            "{script}: the full stop went down with its character: {lines:?}"
        );
    }
}

/// A character that may not close a line is pushed onto the next. The
/// column fits the text up to and including the opening bracket, so
/// the greedy break would land after it; the tables move the break in
/// front of it.
#[test]
fn a_no_end_character_is_pushed_down_in_every_script() {
    let m = measurer();
    for (script, text, fits, first, second_starts) in [
        (
            "Korean",
            "안녕 하세요 「반갑」 합니다",
            "안녕 하세요 「",
            "안녕 하세요",
            "「반갑」",
        ),
        (
            "Japanese",
            "仮名は文字「漢字」と交ぜて",
            "仮名は文字「",
            "仮名は文字",
            "「漢字」",
        ),
        (
            "Simplified Chinese",
            "简化字是形式「方案」减少",
            "简化字是形式「",
            "简化字是形式",
            "「方案」",
        ),
        (
            "Traditional Chinese",
            "正體字是形式「字形」承襲",
            "正體字是形式「",
            "正體字是形式",
            "「字形」",
        ),
    ] {
        let lines = wrap_fitting(&m, text, fits);
        assert_eq!(
            lines[0], first,
            "{script}: the bracket left the line's end: {lines:?}"
        );
        assert!(
            lines[1].starts_with(second_starts),
            "{script}: the bracket opens the next line: {lines:?}"
        );
    }
}

/// Without hanging punctuation a full stop that does not fit is not
/// allowed past the column's edge, so the line it would have hung from ends one
/// character earlier. This is the same reading as the pull-back, taken
/// at the width where the full stop alone overflows.
#[test]
fn a_full_stop_that_does_not_fit_moves_down_rather_than_hanging() {
    let m = measurer();
    let text = "仮名は文字。漢字と交ぜて";
    let lines = wrap_fitting(&m, text, "仮名は文字");
    assert_eq!(lines[0], "仮名は文", "{lines:?}");
    assert!(lines[1].starts_with("字。"), "{lines:?}");
    let widest = lines
        .iter()
        .map(|l| width_of(&m, l))
        .fold(0.0_f64, f64::max);
    assert!(
        widest <= width_of(&m, "仮名は文字") + 0.5,
        "no line runs past the column: {widest}"
    );
}
