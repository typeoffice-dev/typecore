//! Term matching for the deck glossary (`docs/design/deck-inputs.md`, 「덱 용어집」): where a
//! spelling stands in a text, and which spellings of a text are one spelling written two
//! ways.
//!
//! Texts and spellings are compared in NFKC, and in lower case unless the term tells case
//! apart, so halfwidth and fullwidth forms equal each other. In `"word"` mode a term matches
//! where a word begins and ends: Latin words end at white space and punctuation, a Hangul
//! word may carry particles after the term ([`HANGUL_PARTICLES`]), and a Han and kana run is
//! divided by the dictionary segmentation of `icu_segmenter` ([`dictionary`]), which serves Chinese
//! (`Hans`, `Hant`) and Japanese (`Jpan`) alike; a Japanese word may carry particles too
//! ([`JAPANESE_PARTICLES`]).

mod dictionary;
mod fold;
mod particles;
mod spelling;
mod words;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::ops::Range;

use self::fold::Folded;
use self::particles::is_particle_sequence;
use self::words::{Kind, Run, cj_breaks, kind_of, runs};

pub use dictionary::{
    DICTIONARY_SHA256, DictionaryError, DictionaryState, dictionary_state, install_dictionary,
};
pub use particles::{HANGUL_PARTICLES, JAPANESE_PARTICLES};
pub use spelling::{Spelling, differs_beyond_case, spelling_key, spellings};

/// Where a spelling may stand in a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TermMatch {
    /// Where a word begins and ends, a Korean or Japanese particle after it allowed.
    Word,
    /// Where a word begins.
    Prefix,
    /// Anywhere.
    Substring,
}

/// A spelling to find.
#[derive(Debug, Clone, Copy)]
pub struct TermPattern<'a> {
    pub spelling: &'a str,
    pub mode: TermMatch,
    /// Whether the case of Latin letters tells spellings apart.
    pub case_sensitive: bool,
}

/// The word breaks of a folded text: `breaks[i]` is whether a word begins at character `i` or
/// ends before it.
struct Words {
    runs: Vec<Run>,
    breaks: Vec<bool>,
}

impl Words {
    /// The words of `folded`; `inside_cj` asks for the dictionary's breaks inside Han and kana
    /// runs, and fails where the process has no dictionary.
    fn of(folded: &Folded, inside_cj: bool) -> Result<Self, DictionaryMissing> {
        let runs = runs(folded);
        let mut breaks = vec![false; folded.chars.len() + 1];
        for run in &runs {
            breaks[run.range.start] = true;
            breaks[run.range.end] = true;
            if inside_cj && run.kind == Kind::Cj {
                for at in cj_breaks(folded, &run.range).ok_or(DictionaryMissing)? {
                    breaks[at] = true;
                }
            }
        }
        Ok(Words { runs, breaks })
    }

    /// Whether the term ending before character `end` ends a word: at a break, or followed by
    /// the particles of the word's language to the end of the word.
    fn ends_word(&self, folded: &Folded, end: usize) -> bool {
        if self.breaks[end] {
            return true;
        }
        let run = self
            .runs
            .iter()
            .find(|r| r.range.start < end && end < r.range.end);
        let Some(run) = run else {
            return false;
        };
        let rest = &folded.chars[end..run.range.end];
        match run.kind {
            Kind::Hangul => is_particle_sequence(rest, HANGUL_PARTICLES),
            Kind::Cj => is_particle_sequence(rest, JAPANESE_PARTICLES),
            _ => false,
        }
    }
}

/// A term in Han or kana cannot be matched by word here: the process has no word dictionary
/// ([`dictionary_state`]). Findings given without it would differ from the ones a build with
/// it gives, so none are given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DictionaryMissing;

impl std::fmt::Display for DictionaryMissing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the word dictionary of Han and kana text is not loaded")
    }
}

impl std::error::Error for DictionaryMissing {}

/// Whether finding `pattern` reads the word dictionary: its spelling has Han or kana in it and
/// it is not found as a substring.
pub fn needs_dictionary(pattern: &TermPattern<'_>) -> bool {
    pattern.mode != TermMatch::Substring && pattern.spelling.chars().any(|c| kind_of(c) == Kind::Cj)
}

/// The places `pattern` stands in `text`, as byte ranges of `text`, in order and not
/// overlapping; fails when the pattern needs the word dictionary and the process has none.
pub fn find_term(
    text: &str,
    pattern: &TermPattern<'_>,
) -> Result<Vec<Range<usize>>, DictionaryMissing> {
    find_term_in(
        text,
        pattern,
        dictionary_state() != DictionaryState::Missing,
    )
}

/// [`find_term`] where the word dictionary is `dictionary` (available or not).
pub fn find_term_in(
    text: &str,
    pattern: &TermPattern<'_>,
    dictionary: bool,
) -> Result<Vec<Range<usize>>, DictionaryMissing> {
    let needs = needs_dictionary(pattern);
    if needs && !dictionary {
        return Err(DictionaryMissing);
    }
    let needle = Folded::of(pattern.spelling, pattern.case_sensitive).chars;
    if needle.is_empty() {
        return Ok(Vec::new());
    }
    let hay = Folded::of(text, pattern.case_sensitive);
    let mut candidates = Vec::new();
    let mut at = 0;
    while at + needle.len() <= hay.chars.len() {
        if hay.chars[at..at + needle.len()] == needle[..] {
            candidates.push(at);
            at += needle.len();
        } else {
            at += 1;
        }
    }
    if candidates.is_empty() {
        return Ok(Vec::new());
    }
    let words = if pattern.mode == TermMatch::Substring {
        None
    } else {
        Some(Words::of(&hay, needs)?)
    };
    Ok(candidates
        .into_iter()
        .filter(|&start| {
            let end = start + needle.len();
            match (&words, pattern.mode) {
                (Some(w), TermMatch::Prefix) => w.breaks[start],
                (Some(w), TermMatch::Word) => w.breaks[start] && w.ends_word(&hay, end),
                _ => true,
            }
        })
        .map(|start| hay.original(start, start + needle.len()))
        .collect())
}

/// Every pattern of `patterns` found in `text`, by pattern index.
pub fn find_terms(
    text: &str,
    patterns: &[TermPattern<'_>],
) -> Result<BTreeMap<usize, Vec<Range<usize>>>, DictionaryMissing> {
    let mut out = BTreeMap::new();
    for (i, pattern) in patterns.iter().enumerate() {
        let found = find_term(text, pattern)?;
        if !found.is_empty() {
            out.insert(i, found);
        }
    }
    Ok(out)
}
