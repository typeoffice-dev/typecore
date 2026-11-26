//! PowerPoint's words and the grapheme clusters a caret steps over.
//!
//! PowerPoint 16.114's text ranges (`testing/powerpoint-probes/word-boundaries`) divide text
//! into words with no dictionary. A run in Japanese or Chinese makes every character a word
//! (Latin letters and digits too); in any other language, East Asian letters (Hangul, Han and
//! kana alike), Latin letters with digits, fullwidth letters, fullwidth digits and punctuation
//! each run together, `'` `’` `-` join two letters and `.` `,` two digits. The white space
//! after a word is part of it.

use unicode_segmentation::UnicodeSegmentation;

/// One word: characters `start` to `end` (left out) of its paragraph, the
/// white space after it from `text_end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Word {
    pub start: usize,
    pub text_end: usize,
    pub end: usize,
}

/// What a character is to a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Space,
    /// Hangul, Han, kana, bopomofo.
    EastAsian,
    Letter,
    Digit,
    WideLetter,
    WideDigit,
    Punct,
}

impl Class {
    fn of(c: char) -> Self {
        let u = u32::from(c);
        if c.is_whitespace() {
            Self::Space
        } else if is_east_asian(u) {
            Self::EastAsian
        } else if (0xFF21..=0xFF3A).contains(&u) || (0xFF41..=0xFF5A).contains(&u) {
            Self::WideLetter
        } else if (0xFF10..=0xFF19).contains(&u) {
            Self::WideDigit
        } else if is_digit(u) {
            Self::Digit
        } else if c.is_alphabetic() {
            Self::Letter
        } else {
            Self::Punct
        }
    }

    /// The kind of word a character of this class runs on in: a letter
    /// and a digit run on together.
    fn kind(self) -> Self {
        match self {
            Self::Digit => Self::Letter,
            other => other,
        }
    }
}

/// Hangul syllables and jamo, Han ideographs (with the iteration mark),
/// hiragana, katakana (fullwidth and halfwidth, its middle dot left to
/// punctuation) and bopomofo.
fn is_east_asian(u: u32) -> bool {
    matches!(u,
        0x1100..=0x11FF | 0x3005 | 0x3007 | 0x3041..=0x30FA | 0x30FC..=0x30FF | 0x3100..=0x312F
        | 0x3130..=0x318F | 0x31A0..=0x31BF | 0x31F0..=0x31FF | 0x3400..=0x4DBF
        | 0x4E00..=0x9FFF | 0xA960..=0xA97F | 0xAC00..=0xD7AF | 0xD7B0..=0xD7FF
        | 0xF900..=0xFAFF | 0xFF66..=0xFF9F | 0xFFA0..=0xFFDC | 0x20000..=0x3FFFF)
}

/// Decimal digits: ASCII, Arabic-Indic, extended Arabic-Indic and
/// Devanagari.
fn is_digit(u: u32) -> bool {
    matches!(u, 0x30..=0x39 | 0x0660..=0x0669 | 0x06F0..=0x06F9 | 0x0966..=0x096F)
}

/// Every grapheme boundary of `text`, in characters, `0` and its length
/// included.
pub fn grapheme_bounds(text: &[char]) -> Vec<usize> {
    let joined: String = text.iter().collect();
    let mut out = Vec::with_capacity(text.len() + 1);
    let mut chars = 0;
    let mut bytes = 0;
    let mut iter = joined.char_indices().peekable();
    for (at, _) in joined.grapheme_indices(true) {
        while bytes < at {
            let Some((_, c)) = iter.next() else { break };
            bytes += c.len_utf8();
            chars += 1;
        }
        out.push(chars);
    }
    out.push(text.len());
    out.dedup();
    out
}

/// `text`'s words as PowerPoint counts them, `each_a_word[i]` whether
/// character `i` is in a run that makes every character a word.
pub fn words(text: &[char], each_a_word: &[bool]) -> Vec<Word> {
    let bounds = grapheme_bounds(text);
    let mut out: Vec<Word> = Vec::new();
    // The kind of word being read, while its text has not ended.
    let mut open: Option<Class> = None;
    for pair in bounds.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let c = text[from];
        let class = Class::of(c);
        let each = each_a_word.get(from).copied().unwrap_or(false);
        if class == Class::Space {
            match out.last_mut() {
                Some(w) if w.end == from => w.end = to,
                _ => out.push(Word {
                    start: from,
                    text_end: to,
                    end: to,
                }),
            }
            open = None;
            continue;
        }
        let joins = !each
            && open.is_some_and(|kind| {
                let before = from.checked_sub(1).map(|i| text[i]);
                let after = text.get(to).copied();
                class.kind() == kind || joins_between(kind, c, before, after)
            });
        match out.last_mut() {
            Some(w) if joins => {
                w.text_end = to;
                w.end = to;
            }
            _ => {
                out.push(Word {
                    start: from,
                    text_end: to,
                    end: to,
                });
                open = Some(class.kind());
            }
        }
        if each {
            open = None;
        }
    }
    out
}

/// Whether `c` joins a word of `kind` between `before` and `after`: an
/// apostrophe or a hyphen between two letters, a full stop or a comma
/// between two digits.
fn joins_between(kind: Class, c: char, before: Option<char>, after: Option<char>) -> bool {
    if kind != Class::Letter {
        return false;
    }
    let is = |x: Option<char>, class: Class| x.is_some_and(|x| Class::of(x) == class);
    match c {
        '\'' | '\u{2019}' | '-' => is(before, Class::Letter) && is(after, Class::Letter),
        '.' | ',' => is(before, Class::Digit) && is(after, Class::Digit),
        _ => false,
    }
}
