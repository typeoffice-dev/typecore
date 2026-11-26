//! The words of a folded text, by script.
//!
//! Latin and other alphabetic letters with digits run together (`'`, `’` and `-` join two
//! letters, `.` and `,` two digits), and a Hangul run is one word (an eojeol, which a
//! particle may end). A run of Han characters and kana has no spaces: it is divided by
//! the dictionary segmentation of `icu_segmenter` ([`super::dictionary`]), which divides Chinese and Japanese alike
//! (`Hans`, `Hant` and `Jpan` text).

use std::ops::Range;

use super::dictionary::word_breaks;
use super::fold::Folded;

/// What a character is to a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Hangul,
    /// Han characters, kana and bopomofo.
    Cj,
    /// Other letters and digits.
    Word,
    Space,
    Other,
}

pub(super) fn kind_of(c: char) -> Kind {
    let u = u32::from(c);
    if c.is_whitespace() {
        Kind::Space
    } else if matches!(u, 0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xAC00..=0xD7FF | 0xFFA0..=0xFFDC)
    {
        Kind::Hangul
    } else if matches!(u,
        0x3005 | 0x3007 | 0x3041..=0x30FA | 0x30FC..=0x30FF | 0x3100..=0x312F | 0x31A0..=0x31BF
        | 0x31F0..=0x31FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF66..=0xFF9F
        | 0x20000..=0x3FFFF)
    {
        Kind::Cj
    } else if c.is_alphanumeric() {
        Kind::Word
    } else {
        Kind::Other
    }
}

/// A maximal run of one kind of character: folded characters `start` to `end` (left out).
#[derive(Clone, Debug)]
pub(super) struct Run {
    pub range: Range<usize>,
    pub kind: Kind,
}

/// The runs of `folded`, in order, covering it. A joiner between two letters or digits stays in
/// the word; white space and every other character is a run of its own kind.
pub(super) fn runs(folded: &Folded) -> Vec<Run> {
    let chars = &folded.chars;
    let mut kinds: Vec<Kind> = chars.iter().map(|c| kind_of(*c)).collect();
    for i in 1..chars.len().saturating_sub(1) {
        let (before, after) = (chars[i - 1], chars[i + 1]);
        let joins = match chars[i] {
            '\'' | '’' | '-' => before.is_alphabetic() && after.is_alphabetic(),
            '.' | ',' => before.is_ascii_digit() && after.is_ascii_digit(),
            _ => false,
        };
        if joins && kinds[i - 1] == Kind::Word && kinds[i + 1] == Kind::Word {
            kinds[i] = Kind::Word;
        }
    }
    let mut out: Vec<Run> = Vec::new();
    for (i, kind) in kinds.iter().enumerate() {
        match out.last_mut() {
            Some(run)
                if run.kind == *kind && matches!(kind, Kind::Hangul | Kind::Cj | Kind::Word) =>
            {
                run.range.end = i + 1;
            }
            _ => out.push(Run {
                range: i..i + 1,
                kind: *kind,
            }),
        }
    }
    out
}

/// The character offsets inside the Han and kana run `range` where the dictionary puts a word
/// break, the run's two ends left out; `None` where the process has no dictionary.
pub(super) fn cj_breaks(folded: &Folded, range: &Range<usize>) -> Option<Vec<usize>> {
    let text: String = folded.chars[range.clone()].iter().collect();
    let mut char_at = Vec::with_capacity(text.len() + 1);
    for (index, c) in text.chars().enumerate() {
        char_at.extend(std::iter::repeat_n(index, c.len_utf8()));
    }
    char_at.push(range.len());
    let breaks = word_breaks(&text)?;
    Some(
        breaks
            .into_iter()
            .filter_map(|byte| char_at.get(byte).copied())
            .filter(|c| *c != 0 && *c != range.len())
            .map(|c| range.start + c)
            .collect(),
    )
}
