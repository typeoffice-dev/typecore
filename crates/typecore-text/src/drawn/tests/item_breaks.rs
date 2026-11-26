//! The middle-dot and parenthesis rule over drawn paragraphs.

use slideglance_font::item_breaks::LINE_BREAK;
use slideglance_font::text_model::ParagraphProperties;

use super::*;
use crate::drawn::item_breaks::item_breaks;

const WORDS: &str = "alpha beta (one · two · three)";

fn findings(
    paragraphs: Vec<Vec<TextRun>>,
    width: f64,
) -> Vec<crate::drawn::item_breaks::ItemBreakFinding> {
    let b = body(
        paragraphs
            .into_iter()
            .map(|runs| paragraph(ParagraphProperties::default(), runs))
            .collect(),
    );
    let none = |_: usize, _: usize| false;
    let kinsoku = Kinsoku::default();
    item_breaks(
        &DrawRequest {
            body: &b,
            width,
            height: 540.0,
            correction: 1.0,
            is_table_cell: false,
            kinsoku: &kinsoku,
            equations: None,
            highlighted: &none,
        },
        &dejavu(),
    )
}

/// A width the parenthesised group fits on a line of its own in, and the
/// whole of the words does not.
fn the_groups_own_width() -> f64 {
    let measurer = dejavu();
    let wide = draw_in(
        &body(vec![paragraph(
            ParagraphProperties::default(),
            vec![run("(one · two · three)", 18.0)],
        )]),
        (960.0, 540.0),
        &measurer,
    );
    let line = &wide.lines[0];
    line.words.1 - line.words.0 + 2.0
}

#[test]
fn a_group_that_would_break_inside_moves_whole_to_the_next_line() {
    let width = the_groups_own_width();
    let found = findings(vec![vec![run(WORDS, 18.0)]], width);
    assert_eq!(found.len(), 1, "{found:?}");
    let f = &found[0];
    assert_eq!(f.paragraph, 0);
    assert!(f.changes());
    let fixed: String = WORDS.replace(" (", &format!(" {LINE_BREAK}("));
    assert_eq!(f.fixed, fixed);
    assert_eq!(f.lines.len(), 2);
    assert!(
        f.lines[1].starts_with("two") || f.lines[0].ends_with("·"),
        "{:?}",
        f.lines
    );
    assert_eq!(
        f.fixed_lines.first().map(String::as_str),
        Some("alpha beta")
    );
}

#[test]
fn a_forced_break_the_words_no_longer_need_is_stale_and_one_without_items_is_left_alone() {
    let mut runs = vec![
        run("alpha beta ", 18.0),
        run("\n", 18.0),
        run("(one · two)", 18.0),
    ];
    let found = findings(vec![runs.clone()], 960.0);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].stale, 1);
    assert_eq!(found[0].fixed, "alpha beta (one · two)");
    assert_eq!(found[0].fixed_lines, ["alpha beta (one · two)"]);
    // Words with no dot and no parenthesis are not reviewed.
    runs[2] = run("one two", 18.0);
    assert!(findings(vec![runs], 960.0).is_empty());
}
