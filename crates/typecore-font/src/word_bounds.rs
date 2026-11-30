//! The word a double click selects: the Unicode word (UAX #29) at a
//! caret offset.
//!
//! The boundaries are the ones the line wrap already honours
//! ([`crate::text_wrap`]): a Latin or Hangul run is one word, each Han
//! ideograph and each Hiragana character stands alone, and a Katakana run
//! is one word. UAX #29 also keeps an apostrophe inside a word
//! (`don't`), a decimal point inside a number (`3.14`) and an underscore
//! inside an identifier (`foo_bar`), which a character-class scan does
//! not.
//!
//! Offsets are UTF-16 code units, the unit the page counts a caret in.

use unicode_segmentation::UnicodeSegmentation;

/// A range of UTF-16 code units, `start` at or before `end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WordSpan {
    /// The first code unit of the word.
    pub start: usize,
    /// The code unit after the word's last.
    pub end: usize,
}

/// Whether a UAX #29 segment is a word rather than spaces or punctuation.
fn is_word(segment: &str) -> bool {
    segment.chars().any(|ch| ch.is_alphanumeric() || ch == '_')
}

/// The word at `offset` in `text`, both counted in UTF-16 code units.
///
/// The word the caret stands before is taken first, then the word it
/// stands after, so a caret at the end of a word selects that word and a
/// caret between two ideographs selects the one after it. A caret between
/// two non-words (two spaces, a space and a comma) selects nothing: the
/// span is empty at `offset`. An offset past the end is read at the end.
#[must_use]
pub fn word_around(text: &str, offset: usize) -> WordSpan {
    let mut at = 0usize;
    let mut after: Option<WordSpan> = None;
    let mut before: Option<WordSpan> = None;
    let total: usize = text.encode_utf16().count();
    let offset = offset.min(total);
    for segment in text.split_word_bounds() {
        let start = at;
        let end = start + segment.encode_utf16().count();
        at = end;
        if !is_word(segment) {
            continue;
        }
        let span = WordSpan { start, end };
        if start <= offset && offset < end {
            after = Some(span);
            break;
        }
        if start < offset && offset <= end {
            before = Some(span);
        }
        if start > offset {
            break;
        }
    }
    after.or(before).unwrap_or(WordSpan {
        start: offset,
        end: offset,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(text: &str, offset: usize) -> (usize, usize) {
        let w = word_around(text, offset);
        (w.start, w.end)
    }

    // The cases the editor's character-class scan answered, answered alike.

    #[test]
    fn a_caret_inside_a_word_selects_it() {
        assert_eq!(span("one two three", 9), (8, 13));
        assert_eq!(span("one two three", 5), (4, 7));
    }

    #[test]
    fn a_caret_at_a_word_edge_selects_the_word_it_touches() {
        // After `one`, before the space: the word before.
        assert_eq!(span("one two three", 3), (0, 3));
        // After the space, before `two`: the word after.
        assert_eq!(span("one two three", 4), (4, 7));
    }

    #[test]
    fn a_caret_between_two_spaces_selects_nothing() {
        assert_eq!(span("a  b c", 2), (2, 2));
    }

    #[test]
    fn hangul_is_one_word_per_eojeol() {
        assert_eq!(span("안녕 하세요 여러분", 4), (3, 6));
    }

    #[test]
    fn an_underscore_joins_a_word() {
        assert_eq!(span("foo_bar baz qux", 1), (0, 7));
    }

    /// The emoji is two code units, so a scheme counting characters
    /// answers `(1, 3)`; the range stops short of the end so the words
    /// after it tell the counts apart too.
    #[test]
    fn offsets_count_utf16_code_units() {
        assert_eq!(span("🙂ab cd ef", 3), (2, 4));
        assert_eq!(span("🙂ab cd ef", 6), (5, 7));
    }

    #[test]
    fn an_offset_past_the_end_reads_at_the_end() {
        assert_eq!(span("one two", 99), (4, 7));
    }

    // Where UAX #29 answers differently from a character-class scan, on
    // purpose.

    #[test]
    fn an_apostrophe_and_a_decimal_point_stay_inside_the_word() {
        assert_eq!(span("don't stop now", 1), (0, 5));
        assert_eq!(span("pi is 3.14 or so", 7), (6, 10));
    }

    /// Each ideograph and each Hiragana character is its own unit, as
    /// the line wrap breaks them; a Katakana run is one word.
    #[test]
    fn han_and_hiragana_stand_alone_and_katakana_joins() {
        assert_eq!(span("漢字かなカタカナ", 1), (1, 2));
        assert_eq!(span("漢字かなカタカナ", 2), (2, 3));
        assert_eq!(span("漢字かなカタカナ", 5), (4, 8));
        // Simplified and Traditional Chinese read the same way.
        assert_eq!(span("汉字與漢字", 3), (3, 4));
    }
}
