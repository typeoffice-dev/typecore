use slideglance_color::{ResolvedColor, Rgb};
use slideglance_font::text_model::{
    BodyProperties, Paragraph, ParagraphProperties, RunProperties, TextBody, TextRun,
};
use typecore_text::applied::{ParagraphPaint, RunPaint};
use typecore_text::editing::{TextPos, TextSpan};

use super::{Composed, compose};

fn props(bold: bool) -> RunProperties {
    RunProperties {
        bold: Some(bold),
        ..RunProperties::default()
    }
}

fn run(text: &str, bold: bool) -> TextRun {
    TextRun {
        text: text.to_owned(),
        properties: props(bold),
        field_type: None,
    }
}

fn paragraph(runs: Vec<TextRun>) -> Paragraph {
    Paragraph {
        runs,
        properties: ParagraphProperties::default(),
        end_para_run_properties: Some(props(true)),
    }
}

fn body(paragraphs: Vec<Paragraph>) -> TextBody {
    TextBody {
        paragraphs,
        body_properties: BodyProperties::default(),
    }
}

/// One paint a run, coloured by the run's place so a test can tell which run's paint a run
/// took: red `n` for run `n`, and blue for the end mark.
fn paints(body: &TextBody) -> Vec<ParagraphPaint<'static>> {
    let colour = |r: u8, b: u8| ResolvedColor {
        rgb: Rgb { r, g: 0, b },
        alpha: 1.0,
    };
    body.paragraphs
        .iter()
        .map(|p| ParagraphPaint {
            runs: (0..p.runs.len())
                .map(|n| RunPaint {
                    highlight: Some(colour(n as u8, 0)),
                    ..RunPaint::default()
                })
                .collect(),
            end: RunPaint {
                highlight: Some(colour(0, 255)),
                ..RunPaint::default()
            },
            bullet: None,
        })
        .collect()
}

fn span(a: (usize, usize), b: (usize, usize)) -> TextSpan {
    TextSpan::between(TextPos::new(a.0, a.1), TextPos::new(b.0, b.1))
}

fn texts(body: &TextBody) -> Vec<Vec<(String, bool)>> {
    body.paragraphs
        .iter()
        .map(|p| {
            p.runs
                .iter()
                .map(|r| (r.text.clone(), r.properties.bold == Some(true)))
                .collect()
        })
        .collect()
}

fn owned(runs: &[(&str, bool)]) -> Vec<(String, bool)> {
    runs.iter().map(|(t, b)| ((*t).to_owned(), *b)).collect()
}

#[test]
fn a_composition_goes_into_the_one_run_of_its_paragraph() {
    let mut b = body(vec![paragraph(vec![run("분기 보고", false)])]);
    let mut p = paints(&b);
    compose(
        &mut b,
        &mut p,
        &[Composed {
            range: span((0, 2), (0, 2)),
            text: "한",
        }],
    );
    assert_eq!(texts(&b), vec![owned(&[("분기한 보고", false)])]);
    assert_eq!(p[0].runs.len(), 1, "a paint a run, still");
}

#[test]
fn text_takes_the_format_of_the_character_before_it_and_the_first_at_a_start() {
    let base = body(vec![paragraph(vec![run("ab", true), run("cd", false)])]);
    let cases = [
        ((0, 2), owned(&[("abX", true), ("cd", false)])),
        ((0, 0), owned(&[("Xab", true), ("cd", false)])),
        ((0, 3), owned(&[("ab", true), ("cXd", false)])),
        ((0, 4), owned(&[("ab", true), ("cdX", false)])),
    ];
    for (at, want) in cases {
        let mut b = base.clone();
        let mut p = paints(&b);
        compose(
            &mut b,
            &mut p,
            &[Composed {
                range: span(at, at),
                text: "X",
            }],
        );
        assert_eq!(texts(&b)[0], want, "at {at:?}");
    }
}

#[test]
fn a_replaced_selection_takes_the_format_of_its_first_character() {
    let mut b = body(vec![paragraph(vec![run("ab", true), run("cd", false)])]);
    let mut p = paints(&b);
    // "bc" selected: the text takes "b"'s format, bold.
    compose(
        &mut b,
        &mut p,
        &[Composed {
            range: span((0, 1), (0, 3)),
            text: "한글",
        }],
    );
    assert_eq!(texts(&b)[0], owned(&[("a한글", true), ("d", false)]));
    assert_eq!(p[0].runs.len(), 2);
}

#[test]
fn an_empty_paragraph_writes_a_run_in_its_end_mark_and_paint() {
    let mut b = body(vec![paragraph(Vec::new())]);
    let mut p = paints(&b);
    compose(
        &mut b,
        &mut p,
        &[Composed {
            range: span((0, 0), (0, 0)),
            text: "あ",
        }],
    );
    assert_eq!(texts(&b)[0], owned(&[("あ", true)]));
    assert_eq!(p[0].runs.len(), 1);
    assert_eq!(p[0].runs[0], p[0].end, "the end mark's paint");
}

#[test]
fn a_range_over_paragraphs_joins_them_into_the_first() {
    let mut first = paragraph(vec![run("one", false)]);
    first.end_para_run_properties = Some(props(false));
    let mut b = body(vec![
        first,
        paragraph(vec![run("two", true)]),
        paragraph(vec![run("three", false)]),
    ]);
    let mut p = paints(&b);
    compose(
        &mut b,
        &mut p,
        &[Composed {
            range: span((0, 1), (2, 2)),
            text: "中",
        }],
    );
    assert_eq!(texts(&b), vec![owned(&[("o中ree", false)])]);
    assert_eq!(b.paragraphs[0].end_para_run_properties, Some(props(false)));
    assert_eq!(p.len(), 1, "a paint a paragraph");
    assert_eq!(p[0].runs.len(), b.paragraphs[0].runs.len());
}

#[test]
fn a_new_paragraph_and_a_line_break_split_where_they_are_written() {
    let mut b = body(vec![paragraph(vec![run("ab", false)])]);
    let mut p = paints(&b);
    compose(
        &mut b,
        &mut p,
        &[Composed {
            range: span((0, 1), (0, 1)),
            text: "x\ny\u{b}z",
        }],
    );
    assert_eq!(
        texts(&b),
        vec![
            owned(&[("ax", false)]),
            owned(&[("y", false), ("\n", false), ("zb", false)])
        ]
    );
    assert_eq!(p.len(), 2);
    assert_eq!(p[1].runs.len(), 3);
}

#[test]
fn edits_are_made_in_order_each_on_what_the_one_before_left() {
    let mut b = body(vec![paragraph(vec![run("ac", false)])]);
    let mut p = paints(&b);
    // A commit "b" after "a", then a composition replacing nothing after the "b".
    compose(
        &mut b,
        &mut p,
        &[
            Composed {
                range: span((0, 1), (0, 1)),
                text: "b",
            },
            Composed {
                range: span((0, 2), (0, 2)),
                text: "한",
            },
        ],
    );
    assert_eq!(texts(&b)[0], owned(&[("ab한c", false)]));
}

#[test]
fn a_field_keeps_its_run_and_text_written_beside_it_takes_a_run_of_its_own() {
    let mut field = run("7", false);
    field.field_type = Some("slidenum".to_owned());
    let mut b = body(vec![paragraph(vec![field])]);
    let mut p = paints(&b);
    compose(
        &mut b,
        &mut p,
        &[Composed {
            range: span((0, 1), (0, 1)),
            text: "쪽",
        }],
    );
    assert_eq!(texts(&b)[0], owned(&[("7", false), ("쪽", false)]));
    assert_eq!(
        b.paragraphs[0].runs[0].field_type.as_deref(),
        Some("slidenum")
    );
    assert_eq!(b.paragraphs[0].runs[1].field_type, None);
    assert_eq!(p[0].runs.len(), 2);
}

#[test]
fn a_range_past_the_words_is_held_at_their_end() {
    let mut b = body(vec![paragraph(vec![run("ab", false)])]);
    let mut p = paints(&b);
    compose(
        &mut b,
        &mut p,
        &[Composed {
            range: span((3, 9), (3, 9)),
            text: "c",
        }],
    );
    assert_eq!(texts(&b)[0], owned(&[("abc", false)]));
}
