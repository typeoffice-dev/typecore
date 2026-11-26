//! Where a wrapped line may begin and end: the space a break consumes,
//! and the break opportunities a run boundary does not create.

use super::*;
use slideglance_font::text_measurer::HeuristicTextMeasurer;
use slideglance_font::text_model::TextRun;
use slideglance_units::Pt;

const KO: Option<&str> = Some("ko-KR");

/// The lines `runs`, each a text and its `lang`, wrap into at
/// `width`, at 12 pt.
fn lines_of(runs: &[(&str, Option<&str>)], width: f64) -> Vec<String> {
    let mut paragraph = super::tests::make_paragraph_with_props(&[""], &RunProperties::default());
    paragraph.runs = runs
        .iter()
        .map(|(text, lang)| TextRun {
            text: (*text).to_owned(),
            properties: RunProperties {
                font_size: Some(Pt(12.0)),
                lang: lang.map(str::to_owned),
                ..RunProperties::default()
            },
            field_type: None,
        })
        .collect();
    wrap_paragraph(&paragraph, width, 12.0, 1.0, &HeuristicTextMeasurer)
        .into_iter()
        .map(|line| {
            line.segments
                .iter()
                .map(|s| s.text.as_str())
                .collect::<String>()
        })
        .collect()
}

/// `text` split as the builder splits it for a deck with a numeral
/// family: every Roman numeral a run of its own with no language,
/// the words around it runs in `lang`
/// (`slideglance_layout::nodes::text_style::numeral_pieces` and
/// `script_lang`).
fn numeral_runs(text: &str, lang: Option<&'static str>) -> Vec<(String, Option<&'static str>)> {
    let numeral = |c: char| ('\u{2160}'..='\u{216B}').contains(&c);
    let mut out: Vec<(String, Option<&'static str>)> = Vec::new();
    for ch in text.chars() {
        let run_lang = if numeral(ch) { None } else { lang };
        match out.last_mut() {
            Some((words, last)) if *last == run_lang && !numeral(ch) => words.push(ch),
            _ => out.push((ch.to_string(), run_lang)),
        }
    }
    out
}

fn numeral_lines(text: &str, width: f64) -> Vec<String> {
    let runs = numeral_runs(text, KO);
    let borrowed: Vec<(&str, Option<&str>)> = runs.iter().map(|(t, l)| (t.as_str(), *l)).collect();
    lines_of(&borrowed, width)
}

#[test]
fn the_numeral_runs_split_where_the_builder_splits() {
    assert_eq!(
        numeral_runs("참조(Ⅶ-3·Ⅶ-5)", KO),
        [
            ("참조(".to_owned(), KO),
            ("Ⅶ".to_owned(), None),
            ("-3·".to_owned(), KO),
            ("Ⅶ".to_owned(), None),
            ("-5)".to_owned(), KO),
        ]
    );
}

#[test]
fn a_space_after_a_hung_comma_does_not_open_the_next_line() {
    // The comma overruns the column and hangs; the space after it is
    // the break, so it hangs with it.
    assert_eq!(
        lines_of(
            &[(
                "전남 광주통합특별시 나주시 우정로 56, 2층 비204호(빛가람동)",
                KO
            )],
            269.0
        ),
        [
            "전남 광주통합특별시 나주시 우정로 56,",
            "2층 비204호(빛가람동)"
        ]
    );
}

#[test]
fn a_space_after_a_hung_closing_parenthesis_does_not_open_the_next_line() {
    assert_eq!(
        lines_of(
            &[("정해진 기간(14개월) 후 수행하고 결과를 보고한다", KO)],
            131.0
        ),
        ["정해진 기간(14개월)", "후 수행하고", "결과를 보고한다"]
    );
}

#[test]
fn a_comma_that_fits_still_breaks_at_the_space_after_it() {
    // The form the hanging fix leaves alone: the comma fits, the next
    // word does not, and the break falls at the space between them
    // with the space at the end of the first line.
    assert_eq!(
        lines_of(
            &[(
                "전남 광주통합특별시 나주시 우정로 56, 2층 비204호(빛가람동)",
                KO
            )],
            285.0
        ),
        [
            "전남 광주통합특별시 나주시 우정로 56,",
            "2층 비204호(빛가람동)"
        ]
    );
    assert_eq!(
        lines_of(&[("one, two three", None)], 50.0),
        ["one,", "two", "three"]
    );
}

#[test]
fn a_line_the_author_breaks_keeps_its_leading_space() {
    // A forced break is not a wrap: what follows it is the author's.
    assert_eq!(lines_of(&[("가,\n  나다", KO)], 200.0), ["가,", "  나다"]);
}

#[test]
fn an_opening_bracket_before_a_numeral_run_does_not_end_a_line() {
    assert_eq!(
        numeral_lines(
            "인터페이스는 다음과 같이 처리한다(Ⅴ-2 01 인터페이스 전체 맵과 목록)",
            248.0
        ),
        [
            "인터페이스는 다음과 같이",
            "처리한다(Ⅴ-2 01 인터페이스 전체",
            "맵과 목록)"
        ]
    );
    assert_eq!(
        numeral_lines("장애 시 처리 절차(Ⅳ-1 04 태스크 분배와 절체)", 126.0),
        ["장애 시 처리", "절차(Ⅳ-1 04", "태스크 분배와", "절체)"]
    );
}

#[test]
fn a_middle_dot_before_a_numeral_run_does_not_end_a_line() {
    assert_eq!(
        numeral_lines("관련 참조(Ⅶ-3·Ⅶ-5)", 104.0),
        ["관련", "참조(Ⅶ-3·Ⅶ-5)"]
    );
}

#[test]
fn a_group_wider_than_its_column_breaks_where_the_width_puts_it() {
    // The form the run-boundary rule yields to: the bracketed group
    // has no break opportunity inside it and does not fit the column
    // on a line of its own, so it splits where the width does, as a
    // Korean word too wide for its column splits by character.
    assert_eq!(numeral_lines("참조(Ⅶ-3·Ⅶ-5)", 79.0), ["참조(Ⅶ-3·Ⅶ", "-5)"]);
}

#[test]
fn no_break_falls_before_a_hyphen_glued_to_a_numeral() {
    assert_eq!(
        numeral_lines("장애 시 처리 절차(Ⅳ-1 04 태스크 분배와 절체)", 136.0),
        ["장애 시 처리", "절차(Ⅳ-1 04 태스크", "분배와 절체)"]
    );
    assert_eq!(
        numeral_lines("실측은 Ⅳ-2 03 절에 따른다", 60.0),
        ["실측은", "Ⅳ-2 03", "절에", "따른다"]
    );
    assert_eq!(
        numeral_lines("관련 참조(Ⅶ-3·Ⅶ-5)", 114.0),
        ["관련", "참조(Ⅶ-3·Ⅶ-5)"]
    );
}

#[test]
fn no_break_falls_before_a_hyphen_glued_to_a_syllable() {
    // UAX #14 LB21: no break before a hyphen-minus, whatever the
    // run's language, so a run naming none holds it too.
    assert_eq!(
        lines_of(&[("가나다-1 라마", None)], 46.0),
        ["가나", "다-1 라", "마"]
    );
}

#[test]
fn a_spaced_hyphen_and_a_script_change_still_break() {
    // The forms the run-boundary rule leaves alone: a hyphen after a
    // space, and ideographs followed by a Latin run, which UAX #14
    // breaks between (ID / AL).
    assert_eq!(
        lines_of(&[("가나다 - 라마", None)], 46.0),
        ["가나다", "- 라마"]
    );
    assert_eq!(
        lines_of(&[("가나다 - 라마", None)], 56.0),
        ["가나다 -", "라마"]
    );
    assert_eq!(
        lines_of(&[("漢字漢字", Some("ja-JP")), ("abcdef", None)], 61.0),
        ["漢字漢字", "abcdef"]
    );
}

#[test]
fn a_word_split_across_runs_stays_whole() {
    // A style change inside a word is not a break opportunity: the
    // Latin word and the Korean 어절 each wrap as one.
    assert_eq!(
        lines_of(&[("aaa bbb", None), ("ccc", None)], 63.0),
        ["aaa", "bbbccc"]
    );
    assert_eq!(
        lines_of(&[("가나 다라", KO), ("마바", KO)], 66.0),
        ["가나", "다라마바"]
    );
}
