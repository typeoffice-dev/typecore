//! Spellings that are one spelling written two ways (`term-spelling-split`): two surfaces
//! that are the same once normalized (NFKC, case folded, white space, hyphens and middle dots
//! removed), such as `e-mail` and `email` or `데이터 베이스` and `데이터베이스`.

use std::ops::Range;

use super::fold::Folded;
use super::words::{Kind, runs};

/// A spelling in a text: the bytes it was written in and its normalized key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spelling {
    pub range: Range<usize>,
    pub key: String,
}

/// The characters one gap between two words may be, besides white space.
const JOINERS: &[char] = &['-', '‐', '‑', '·', 'ㆍ', '・', '_'];

/// The shortest key worth comparing, in characters.
const SHORTEST_KEY: usize = 2;

/// The most words one spelling joins (`e-mail`, `data base`).
const MOST_WORDS: usize = 2;

fn dropped_from_key(c: char) -> bool {
    c.is_whitespace() || JOINERS.contains(&c)
}

/// The normalized key of a surface: NFKC, lower case, with white space, hyphens and middle
/// dots taken out.
pub fn spelling_key(surface: &str) -> String {
    Folded::of(surface, false)
        .chars
        .into_iter()
        .filter(|c| !dropped_from_key(*c))
        .collect()
}

/// The spellings of `text`: each word, and each pair of words only white space, a hyphen or a
/// middle dot divides, with its key. A word is a run of letters and digits, a Hangul word, or
/// a dictionary word of Han characters and kana.
pub fn spellings(text: &str) -> Vec<Spelling> {
    let folded = Folded::of(text, false);
    let mut words: Vec<Range<usize>> = Vec::new();
    for run in runs(&folded) {
        let letters = folded.chars[run.range.clone()]
            .iter()
            .any(|c| c.is_alphabetic());
        match run.kind {
            // A Han or kana run is one word here, so the findings need no dictionary.
            Kind::Hangul | Kind::Word if letters => words.push(run.range),
            Kind::Cj => words.push(run.range),
            _ => {}
        }
    }
    let gap_joins = |from: usize, to: usize| {
        let gap = &folded.chars[from..to];
        !gap.is_empty()
            && !gap.contains(&'\n')
            && (gap.iter().all(|c| c.is_whitespace())
                || (gap.len() == 1 && JOINERS.contains(&gap[0])))
    };
    let mut out = Vec::new();
    for (i, first) in words.iter().enumerate() {
        let mut end = first.end;
        for count in 1..=MOST_WORDS {
            if count > 1 {
                let Some(next) = words.get(i + count - 1) else {
                    break;
                };
                if !gap_joins(end, next.start) {
                    break;
                }
                end = next.end;
            }
            let key: String = folded.chars[first.start..end]
                .iter()
                .filter(|c| !dropped_from_key(**c))
                .collect();
            if key.chars().count() >= SHORTEST_KEY {
                out.push(Spelling {
                    range: folded.original(first.start, end),
                    key,
                });
            }
        }
    }
    out
}

/// A surface in plain case: all lower case, the first letter in a capital (a word at the start
/// of a sentence), or each word with its first letter in a capital (a title).
fn is_plain_case(surface: &str) -> bool {
    let lower: String = surface.chars().flat_map(char::to_lowercase).collect();
    if surface == lower {
        return true;
    }
    let mut sentence = String::new();
    let mut title = String::new();
    let (mut first_letter, mut word_start) = (true, true);
    for c in surface.chars() {
        if first_letter && c.is_alphabetic() {
            sentence.extend(c.to_uppercase());
            first_letter = false;
        } else {
            sentence.extend(c.to_lowercase());
        }
        if word_start {
            title.extend(c.to_uppercase());
        } else {
            title.extend(c.to_lowercase());
        }
        word_start = !c.is_alphanumeric();
    }
    surface == sentence || surface == title
}

/// Whether two surfaces with the same key are written differently enough to be a split. A
/// difference that is only a word in capitals at the start of a sentence (`Revenue` and
/// `revenue`, `Key Metrics` and `key metrics`) is not.
pub fn differs_beyond_case(a: &str, b: &str) -> bool {
    if a == b {
        return false;
    }
    let lower = |s: &str| -> String { s.chars().flat_map(char::to_lowercase).collect() };
    !(lower(a) == lower(b) && is_plain_case(a) && is_plain_case(b))
}
