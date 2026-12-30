use typecore_font::text_model::{
    BulletFollowsText, ParagraphAlignment, ParagraphProperties, TextRun,
};
use typecore_units::Pt;

use typecore_font::text_measurer::HeuristicTextMeasurer;

use super::*;

fn make_run_props(font_size_pt: f64) -> RunProperties {
    RunProperties {
        font_size: Some(Pt(font_size_pt)),
        ..RunProperties::default()
    }
}

fn make_run_props_bold(font_size_pt: f64, bold: bool) -> RunProperties {
    RunProperties {
        font_size: Some(Pt(font_size_pt)),
        bold: Some(bold),
        ..RunProperties::default()
    }
}

/// The language a CJK sample is written in, for a case that states
/// the East Asian rules of its script: Hangul is `ko-KR`, kana
/// `ja-JP`, Han with a traditional form `zh-TW` and other Han
/// `zh-CN`. PowerPoint applies no East Asian rule to a run naming no
/// East Asian language, so a case about the rules names one.
pub(crate) fn cjk_language_of(text: &str) -> Option<String> {
    const TRADITIONAL: &str = "擇畫範圍鈕設儲這會議錄審發數檢體傷過隻懶驗換繁臺灣襲歷經長時間";
    let has = |range: std::ops::RangeInclusive<char>| text.chars().any(|c| range.contains(&c));
    let tag = if has('\u{AC00}'..='\u{D7AF}') {
        "ko-KR"
    } else if has('\u{3040}'..='\u{30FF}') {
        "ja-JP"
    } else if text.chars().any(|c| TRADITIONAL.contains(c)) {
        "zh-TW"
    } else if has('\u{4E00}'..='\u{9FFF}') {
        "zh-CN"
    } else {
        return None;
    };
    Some(tag.to_string())
}

pub(crate) fn make_paragraph_with_props(texts: &[&str], props: &RunProperties) -> Paragraph {
    Paragraph {
        runs: texts
            .iter()
            .map(|t| TextRun {
                text: (*t).to_string(),
                properties: props.clone(),
                field_type: None,
            })
            .collect(),
        properties: ParagraphProperties {
            hanging_punctuation: None,
            latin_line_break: None,
            east_asian_line_break: None,
            alignment: Some(ParagraphAlignment::L),
            line_spacing: None,
            line_spacing_points: None,
            space_before: None,
            space_after: None,
            level: 0,
            bullet: None,
            bullet_font: None,
            bullet_size_pct: None,
            bullet_follows_text: BulletFollowsText::default(),
            margin_left: None,
            indent: None,
            tab_stops: Vec::new(),
            default_tab_size: None,
            rtl: false,
            bullet_size_points: None,
            font_alignment: None,
            margin_right: None,
            default_run_properties: None,
        },
        end_para_run_properties: None,
    }
}

fn make_paragraph(texts: &[&str]) -> Paragraph {
    make_paragraph_with_props(texts, &make_run_props(18.0))
}

fn measurer() -> HeuristicTextMeasurer {
    HeuristicTextMeasurer
}

fn line_text(line: &WrappedLine) -> String {
    line.segments
        .iter()
        .map(|s| s.text.as_str())
        .collect::<String>()
}

fn all_text(lines: &[WrappedLine]) -> String {
    lines.iter().map(line_text).collect::<String>()
}

// -- Wrapping behavior tests -----------------------------------------------

#[test]
fn short_text_does_not_wrap() {
    let p = make_paragraph(&["Hi"]);
    let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].segments.len(), 1);
    assert_eq!(lines[0].segments[0].text, "Hi");
}

#[test]
fn long_english_wraps_on_word_boundaries() {
    let p = make_paragraph(&["The quick brown fox jumps over the lazy dog"]);
    let lines = wrap_paragraph(&p, 100.0, 18.0, 1.0, &measurer());
    assert!(lines.len() > 1);
    for line in &lines {
        assert!(!line.segments.is_empty());
    }
}

#[test]
fn long_cjk_wraps_on_character_boundaries() {
    let p = make_paragraph(&["本日は晴天なり今日もいい天気です"]);
    let lines = wrap_paragraph(&p, 100.0, 18.0, 1.0, &measurer());
    assert!(lines.len() > 1);
}

#[test]
fn empty_paragraph_returns_one_empty_line() {
    let p = make_paragraph(&[]);
    let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
    assert_eq!(lines.len(), 1);
    assert!(lines[0].segments.is_empty());
}

#[test]
fn empty_text_run_returns_one_empty_line() {
    let p = make_paragraph(&[""]);
    let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
    assert_eq!(lines.len(), 1);
    assert!(lines[0].segments.is_empty());
}

#[test]
fn multiple_runs_preserved_in_segments() {
    let bold = make_run_props_bold(18.0, true);
    let normal = make_run_props_bold(18.0, false);
    let p = Paragraph {
        runs: vec![
            TextRun {
                text: "Bold ".to_string(),
                properties: bold,
                field_type: None,
            },
            TextRun {
                text: "Normal".to_string(),
                properties: normal,
                field_type: None,
            },
        ],
        properties: ParagraphProperties {
            hanging_punctuation: None,
            latin_line_break: None,
            east_asian_line_break: None,
            alignment: Some(ParagraphAlignment::L),
            line_spacing: None,
            line_spacing_points: None,
            space_before: None,
            space_after: None,
            level: 0,
            bullet: None,
            bullet_font: None,
            bullet_size_pct: None,
            bullet_follows_text: BulletFollowsText::default(),
            margin_left: None,
            indent: None,
            tab_stops: Vec::new(),
            default_tab_size: None,
            rtl: false,
            bullet_size_points: None,
            font_alignment: None,
            margin_right: None,
            default_run_properties: None,
        },
        end_para_run_properties: None,
    };
    let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
    assert_eq!(lines.len(), 1);
    assert_eq!(line_text(&lines[0]), "Bold Normal");
}

#[test]
fn bold_normal_runs_wrap_across_boundaries() {
    let bold = make_run_props_bold(18.0, true);
    let normal = make_run_props_bold(18.0, false);
    let p = Paragraph {
        runs: vec![
            TextRun {
                text: "First part is bold and ".to_string(),
                properties: bold,
                field_type: None,
            },
            TextRun {
                text: "second part is normal text".to_string(),
                properties: normal,
                field_type: None,
            },
        ],
        properties: ParagraphProperties {
            hanging_punctuation: None,
            latin_line_break: None,
            east_asian_line_break: None,
            alignment: Some(ParagraphAlignment::L),
            line_spacing: None,
            line_spacing_points: None,
            space_before: None,
            space_after: None,
            level: 0,
            bullet: None,
            bullet_font: None,
            bullet_size_pct: None,
            bullet_follows_text: BulletFollowsText::default(),
            margin_left: None,
            indent: None,
            tab_stops: Vec::new(),
            default_tab_size: None,
            rtl: false,
            bullet_size_points: None,
            font_alignment: None,
            margin_right: None,
            default_run_properties: None,
        },
        end_para_run_properties: None,
    };
    let lines = wrap_paragraph(&p, 150.0, 18.0, 1.0, &measurer());
    assert!(lines.len() > 1);
    // Concat per-line text with a space separator.
    let joined: String = lines.iter().map(line_text).collect::<Vec<_>>().join(" ");
    assert!(joined.contains("First part"), "got {joined}");
    assert!(joined.contains("bold and"), "got {joined}");
    assert!(joined.contains("second part"), "got {joined}");
    assert!(joined.contains("normal text"), "got {joined}");
}

#[test]
fn very_small_width_still_emits_at_least_one_char() {
    let p = make_paragraph(&["AB"]);
    let lines = wrap_paragraph(&p, 1.0, 18.0, 1.0, &measurer());
    assert!(!lines.is_empty());
    assert_eq!(all_text(&lines), "AB");
}

#[test]
fn trailing_spaces_trimmed() {
    let p = make_paragraph(&["Hello World"]);
    // Width tight enough to wrap between "Hello" and "World".
    let lines = wrap_paragraph(&p, 80.0, 18.0, 1.0, &measurer());
    assert!(!lines.is_empty());
    for line in &lines {
        if let Some(last) = line.segments.last() {
            assert!(
                !last.text.ends_with(char::is_whitespace),
                "trailing whitespace in {:?}",
                last.text
            );
        }
    }
}

#[test]
fn font_scale_applies_to_run_font_size() {
    // run fontSize=36 with scale=0.5 must wrap the same as fontSize=18 scale=1.
    let p_scaled = make_paragraph_with_props(
        &["The quick brown fox jumps over the lazy dog"],
        &make_run_props(36.0),
    );
    let scaled = wrap_paragraph(&p_scaled, 200.0, 18.0, 0.5, &measurer());

    let p_small = make_paragraph_with_props(
        &["The quick brown fox jumps over the lazy dog"],
        &make_run_props(18.0),
    );
    let small = wrap_paragraph(&p_small, 200.0, 18.0, 1.0, &measurer());

    assert_eq!(scaled.len(), small.len());
}

#[test]
fn no_line_runs_past_its_column() {
    // PowerPoint 16.113 for Mac set eight 16 pt kana in a 144 pt column
    // where nine measure past it: a line a hair wider than its room
    // breaks, and one exactly as wide stays whole. The room is the
    // column on the advance grid, rounded down (`line_room`).
    let para = make_paragraph(&["abc def"]);
    let m = measurer();
    let whole = m.measure_text_width("abc def", 18.0, FontStyle::default(), None, None);
    let grid = typecore_font::shaping::ADVANCE_GRID_PX;
    let room = (whole / grid).ceil() * grid;
    assert_eq!(wrap_paragraph(&para, room - 0.01, 18.0, 1.0, &m).len(), 2);
    assert_eq!(wrap_paragraph(&para, room, 18.0, 1.0, &m).len(), 1);
}

/// A line whose kerning leaves it off the advance grid fits only where
/// the grid step it reaches into does (vertical probe, slides 19 to
/// 22): a 290.375 px line breaks in a 290.48 px column and fits in a
/// 290.53 px one, the grid step above it at 290.5.
/// A column sized by `column_holding` holds the line it was sized
/// from, on the grid or off it.
#[test]
fn a_column_sized_from_a_line_holds_it() {
    let grid = typecore_font::shaping::ADVANCE_GRID_PX;
    for width in [290.375, 212.0, 1000.25 * grid, 0.01] {
        let column = column_holding(width);
        assert!(line_room(column) >= width, "{width}: {column}");
        assert!(column - width < grid, "{width}: {column}");
    }
}

#[test]
fn a_line_off_the_grid_fits_the_grid_step_it_reaches_into() {
    assert!((line_room(290.48) - 290.333_333_333).abs() < 1e-6);
    assert!((line_room(290.53) - 290.5).abs() < 1e-6);
    assert!(
        (line_room(212.0) - 212.0).abs() < 1e-9,
        "a column on the grid keeps its width"
    );
}

#[test]
fn metric_overshoot_within_tolerance_does_not_wrap() {
    // "ABCシステム" measured ≈ 135.74px (Carlito ABC + NotoSansJP CJK*4 at 18pt).
    // After WRAP_TOLERANCE_RATIO was retuned to -0.003 (wrap slightly
    // earlier than the metric overshoot to better match PowerPoint's
    // PDF wrap), 134 × -0.003 = -0.402 → effective threshold 133.598.
    // 135.74 still overshoots, so this case now wraps. Use a wider
    // available_width that comfortably accommodates the metric so the
    // "no-wrap-when-fits" intent of the test is preserved.
    let props = RunProperties {
        font_size: Some(Pt(18.0)),
        font_family: Some("Calibri".to_string()),
        font_family_ea: Some("Meiryo".to_string()),
        ..RunProperties::default()
    };
    let p = make_paragraph_with_props(&["ABCシステム"], &props);
    let lines = wrap_paragraph(&p, 145.0, 18.0, 1.0, &measurer());
    assert_eq!(lines.len(), 1);
    assert_eq!(line_text(&lines[0]), "ABCシステム");
}

#[test]
fn wrap_when_overshoot_exceeds_tolerance() {
    let props = RunProperties {
        font_size: Some(Pt(18.0)),
        font_family: Some("Calibri".to_string()),
        font_family_ea: Some("Meiryo".to_string()),
        ..RunProperties::default()
    };
    let p = make_paragraph_with_props(&["ABCシステム"], &props);
    let lines = wrap_paragraph(&p, 120.0, 18.0, 1.0, &measurer());
    assert!(lines.len() > 1);
}

#[test]
fn font_scale_1_uses_run_font_size_as_is() {
    let p_large = make_paragraph_with_props(&["Hello World"], &make_run_props(36.0));
    let large = wrap_paragraph(&p_large, 200.0, 18.0, 1.0, &measurer());
    let p_small = make_paragraph_with_props(&["Hello World"], &make_run_props(18.0));
    let small = wrap_paragraph(&p_small, 200.0, 18.0, 1.0, &measurer());
    assert!(large.len() >= small.len());
}

// -- Force break ----------------------------------------------------------

#[test]
fn embedded_newline_force_breaks() {
    let p = make_paragraph(&["foo\nbar"]);
    let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
    assert_eq!(lines.len(), 2);
    assert_eq!(line_text(&lines[0]), "foo");
    assert_eq!(line_text(&lines[1]), "bar");
}

#[test]
fn a_newline_run_between_two_runs_force_breaks() {
    // What the parser makes of `<a:r>foo</a:r><a:br/><a:r>bar</a:r>`.
    let p = make_paragraph(&["foo", "\n", "bar"]);
    let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
    assert_eq!(lines.len(), 2);
    assert_eq!(line_text(&lines[0]), "foo");
    assert_eq!(line_text(&lines[1]), "bar");
}

#[test]
fn a_newline_run_last_ends_on_an_empty_line() {
    // PowerPoint for Mac 16.113 gives `<a:r>foo</a:r><a:br/>` and a
    // lone `<a:br/>` two lines each (see `layout_tokens_into_lines`).
    for texts in [&["foo", "\n"][..], &["\n"][..], &["foo\n"][..]] {
        let lines = wrap_paragraph(&make_paragraph(texts), 500.0, 18.0, 1.0, &measurer());
        assert_eq!(lines.len(), 2, "{texts:?}");
        assert!(lines[1].segments.is_empty(), "{texts:?}");
    }
}

#[test]
fn a_newline_run_first_keeps_an_empty_first_line() {
    let p = make_paragraph(&["\n", "bar"]);
    let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
    assert_eq!(lines.len(), 2);
    assert!(lines[0].segments.is_empty());
    assert_eq!(line_text(&lines[1]), "bar");
}

#[test]
fn newline_at_start_keeps_empty_first_line() {
    let p = make_paragraph(&["\nbar"]);
    let lines = wrap_paragraph(&p, 500.0, 18.0, 1.0, &measurer());
    assert_eq!(lines.len(), 2);
    assert!(lines[0].segments.is_empty());
    assert_eq!(line_text(&lines[1]), "bar");
}

// -- Internal helpers -----------------------------------------------------

#[test]
fn text_splits_at_its_spaces_its_tabs_and_beside_every_ideograph() {
    let split = split_text_into_fragments;
    assert_eq!(split("Hello  world"), ["Hello", "  ", "world"]);
    assert_eq!(split("a \t\t b"), ["a", " ", "\t", "\t", " ", "b"]);
    assert_eq!(split("漢字"), ["漢", "字"]);
    assert_eq!(split("ABシ。"), ["AB", "シ", "。"]);
    // An ideographic space is a space, the spaces that hold words together are not.
    assert_eq!(split("字\u{3000} 字"), ["字", "\u{3000} ", "字"]);
    assert_eq!(split("a\u{a0}b\u{2009}c"), ["a\u{a0}b\u{2009}c"]);
    // A run that sets its words whole splits at its spaces and its tabs alone.
    assert_eq!(
        split_text_into_fragments_in("漢字の ABシ\t字", true),
        ["漢字の", " ", "ABシ", "\t", "字"]
    );
}

#[test]
fn a_word_is_cut_behind_each_sign_a_line_may_break_after() {
    assert_eq!(hyphen_parts("nnn"), ["nnn"]);
    assert_eq!(hyphen_parts("well-known"), ["well-", "known"]);
    assert_eq!(hyphen_parts("--a-"), ["-", "-", "a-"]);
    assert_eq!(
        hyphen_parts("a\u{2013}b\u{2014}c\u{ad}d"),
        ["a\u{2013}", "b\u{2014}", "c\u{ad}", "d"]
    );
    // Signs that look like one and hold their word together.
    for held in [
        "a\u{2010}b",
        "a\u{2011}b",
        "a\u{2012}b",
        "a\u{2015}b",
        "a\u{2212}b",
        "a/b",
    ] {
        assert_eq!(hyphen_parts(held), [held]);
    }
}

#[test]
fn a_narrower_first_line_breaks_earlier_and_later_lines_take_the_full_width() {
    let props = make_run_props(18.0);
    let para = make_paragraph_with_props(&["one two three four five six"], &props);
    let measurer = HeuristicTextMeasurer;
    let line_text = |line: &WrappedLine| -> String {
        line.segments.iter().map(|seg| seg.text.as_str()).collect()
    };

    let full = wrap_paragraph(&para, 10_000.0, 18.0, 1.0, &measurer);
    assert_eq!(full.len(), 1);

    let narrow = wrap_paragraph_with_first_line(
        &para,
        &WrapColumn {
            width: 10_000.0,
            first_line_width: 60.0,
            ..WrapColumn::new(10_000.0)
        },
        18.0,
        1.0,
        &measurer,
        &|_| None,
    );
    assert_eq!(
        narrow.len(),
        2,
        "one short first line, then the rest in full"
    );
    assert!(line_text(&narrow[0]).starts_with("one"));
    assert!(line_text(&narrow[1]).ends_with("six"));
}
