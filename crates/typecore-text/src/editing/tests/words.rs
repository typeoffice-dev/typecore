//! PowerPoint's words, read back from its text ranges.

use super::*;
use crate::editing::words::words;
use crate::editing::{TextSpan, each_char_a_word};

/// PowerPoint 16.114's words of every probe case
/// (`testing/powerpoint-probes/word-boundaries/readings.json`), each case's text in one run of
/// its language.
#[test]
fn words_are_the_words_powerpoint_reads() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/powerpoint-probes/word-boundaries/readings.json"
    );
    let readings: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("readings.json")).expect("json");
    let cases = readings.as_array().expect("a list of cases");
    assert!(cases.len() >= 30, "every case was read");
    let mut wrong = Vec::new();
    for case in cases {
        let text: Vec<char> = case["text"].as_str().expect("text").chars().collect();
        let lang = case["lang"].as_str().expect("lang");
        let each = vec![each_char_a_word(lang); text.len()];
        let ours: Vec<String> = words(&text, &each)
            .iter()
            .map(|w| text[w.start..w.end].iter().collect())
            .collect();
        let theirs: Vec<String> = case["words"]
            .as_array()
            .expect("words")
            .iter()
            .map(|w| w.as_str().expect("a word").to_owned())
            .collect();
        if ours != theirs {
            wrong.push(format!(
                "{}: ours {ours:?}, PowerPoint {theirs:?}",
                case["case"]
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_double_click_selects_a_word_and_the_space_after_it() {
    let b = body(
        vec![
            paragraph(vec![run("한국어 문장을", "ko-KR")]),
            paragraph(vec![run("我们编辑", "zh-CN")]),
            paragraph(vec![run("我們編輯", "zh-TW")]),
            paragraph(vec![run("日本語", "ja-JP"), run("と한글", "ko-KR")]),
            paragraph(Vec::new()),
        ],
        TextVerticalType::Horz,
    );
    let e = edit(&b, (2000.0, 400.0));
    let word = |p, o| {
        let r: TextSpan = e.word_at(TextPos::new(p, o));
        (r.start.offset, r.end.offset)
    };
    assert_eq!(word(0, 1), (0, 4), "the space after it included");
    assert_eq!(word(0, 3), (0, 4));
    assert_eq!(word(0, 7), (4, 7), "at the end, the last word");
    assert_eq!(word(1, 2), (2, 3), "Chinese a character at a time");
    assert_eq!(word(2, 0), (0, 1));
    assert_eq!(
        word(3, 1),
        (1, 2),
        "the Japanese run's characters each a word"
    );
    assert_eq!(
        word(3, 4),
        (3, 6),
        "the Korean run's East Asian letters one word"
    );
    assert_eq!(word(4, 0), (0, 0), "an empty paragraph");
    assert_eq!(
        e.paragraph_at(TextPos::new(0, 2)),
        TextSpan::between(TextPos::new(0, 0), TextPos::new(0, 7))
    );
}
