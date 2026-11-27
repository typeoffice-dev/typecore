//! A paragraph's text divided into the units an effect plays it by (`p:iterate@type`): words as
//! PowerPoint's text ranges count them ([`typecore_text::editing`]'s word rule, the white space after a
//! word part of it), and letters, one grapheme cluster each, white space left out: PowerPoint
//! 16.114 played a fade by letter with no turn for a space (`testing/vrt/cases/playback-units`). The slide show counts a shape's
//! units from its text and the renderer groups the drawn glyphs by the same units, so both ask
//! this one division.

use std::ops::Range;

use slideglance_font::text_model::Paragraph;

use crate::editing::each_char_a_word;
use crate::editing::{words::grapheme_bounds, words::words};

/// What an effect plays a text by, one unit after another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TextUnit {
    /// `p:iterate type="wd"`.
    Word,
    /// `p:iterate type="lt"`.
    Letter,
}

/// A paragraph's characters, run after run, and whether each is a word of its own (a run in
/// Japanese or Chinese).
#[must_use]
pub fn paragraph_chars(paragraph: &Paragraph) -> (Vec<char>, Vec<bool>) {
    let mut text = Vec::new();
    let mut each_a_word = Vec::new();
    for run in &paragraph.runs {
        let each = run.properties.lang.as_deref().is_some_and(each_char_a_word);
        for c in run.text.chars() {
            text.push(c);
            each_a_word.push(each);
        }
    }
    (text, each_a_word)
}

/// The units `unit` divides `text` into, in characters, in order; `each_a_word[i]` whether
/// character `i` is a word of its own. A word runs to the end of the white space after it.
#[must_use]
pub fn units(text: &[char], each_a_word: &[bool], unit: TextUnit) -> Vec<Range<usize>> {
    match unit {
        TextUnit::Word => words(text, each_a_word)
            .into_iter()
            .map(|w| w.start..w.end)
            .collect(),
        TextUnit::Letter => grapheme_bounds(text)
            .windows(2)
            .map(|pair| pair[0]..pair[1])
            .filter(|r| text[r.clone()].iter().any(|c| !c.is_whitespace()))
            .collect(),
    }
}

/// The units `unit` divides `paragraph` into.
#[must_use]
pub fn paragraph_units(paragraph: &Paragraph, unit: TextUnit) -> Vec<Range<usize>> {
    let (text, each_a_word) = paragraph_chars(paragraph);
    units(&text, &each_a_word, unit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    fn spans(text: &str, each: bool, unit: TextUnit) -> Vec<String> {
        let text = chars(text);
        let flags = vec![each; text.len()];
        units(&text, &flags, unit)
            .into_iter()
            .map(|r| text[r].iter().collect())
            .collect()
    }

    /// A word keeps the white space after it, and punctuation stands as a word of its own
    /// unless an apostrophe or a hyphen joins two letters.
    #[test]
    fn words_keep_their_trailing_space() {
        assert_eq!(
            spans("Alpha bravo, charlie-delta.", false, TextUnit::Word),
            ["Alpha ", "bravo", ", ", "charlie-delta", "."]
        );
    }

    /// CJK equality: Hangul, kana and Han run together as one word in a run outside Japanese
    /// and Chinese, and every character is a word in a Japanese or Chinese run.
    #[test]
    fn east_asian_words_follow_the_run_language() {
        assert_eq!(
            spans("가나다 라마", false, TextUnit::Word),
            ["가나다 ", "라마"]
        );
        assert_eq!(spans("かなカナ", false, TextUnit::Word), ["かなカナ"]);
        assert_eq!(spans("漢字", true, TextUnit::Word), ["漢", "字"]);
    }

    /// A letter is a grapheme cluster: a base and its combining mark stay one unit, and white
    /// space is no letter.
    #[test]
    fn letters_are_grapheme_clusters() {
        assert_eq!(
            spans("e\u{301}a 가", false, TextUnit::Letter),
            ["e\u{301}", "a", "가"]
        );
    }
}
