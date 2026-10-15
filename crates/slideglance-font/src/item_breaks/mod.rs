//! Where a paragraph's lines may break around middle-dot items and
//! parentheses, and the forced line breaks that hold it there.
//!
//! The rule a Korean document is set by:
//!
//! - **R1.** In a run of items separated by a middle dot (`·`), a line
//!   breaks only at a separator, never inside an item. An item may hold
//!   spaces (`결함 수정`).
//! - **R2.** A parenthesised group that would break inside moves whole
//!   to the next line: the break goes before its opening parenthesis,
//!   even where the parenthesis touches the word before it
//!   (`개발 파트` / `(구현 · 결함 수정 · 강의)`).
//! - **R3.** Only where R2 would add a line does the break go inside the
//!   parentheses, and then only at a separator (R1 holds inside).
//! - **R4.** An item wider than its line on its own may break inside,
//!   only at a word space within it, never inside a word. This is
//!   reported as information, not as a fault.
//!
//! The separator stays at the end of its line (`결함 수정 ·` / `강의`), so
//! a line never opens on a separator. A run of items is the text between
//! two run edges: a semicolon, an ideographic comma, a comma, a full stop
//! or a colon before a space or the end, a parenthesis, a line break, or
//! the text's edge. A dot written with a space on either side separates
//! items, which run from one separator to the next, and at either end of
//! the run to its edge unless that makes the item a clause of more than
//! [`EDGE_ITEM_WORDS`] words, which binds only its word next to the dot;
//! a dot written
//! tight (`하드웨어·소프트웨어`) binds only the words touching it, so the
//! spaces around such a compound are ordinary word breaks. The same rule
//! is kept by the figure library of the `svg-diagrams` skill; the two are
//! kept in step by this text, each with its own case table
//! (`tests/item_breaks_cases.txt` here).
//!
//! PowerPoint has no such rule, so the paragraph carries it as forced
//! line breaks (`<a:br/>`, [`LINE_BREAK`] in the words): a line that ends
//! at one of them is as long as the layout made it and no longer, so
//! PowerPoint sets the same lines whatever its own line breaking.
//! Forced breaks go stale when the words or the box change, so
//! [`review`] takes every break of the kind it inserts out of the
//! paragraph, lays the words out again and inserts what the rule needs
//! now, and a break no longer needed is reported as stale.
//!
//! The module decides from the characters and from a layout the caller
//! supplies ([`Lines`]), so it answers for any box the caller lays words
//! out in: a text box, a table cell.

use std::collections::BTreeSet;
use std::ops::Range;

mod apply;
mod plan;

pub use apply::*;
pub use plan::*;

/// A line break inside a paragraph, as the deck's words spell it.
pub const LINE_BREAK: char = '\u{b}';

/// A paragraph's words laid out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    /// Where every line after the first starts, as an index into the
    /// words, in order, forced and wrapped alike.
    pub starts: Vec<usize>,
    /// The drawn width of every line, the first included, trailing
    /// spaces left out, in whatever unit the layout measures.
    pub widths: Vec<f64>,
}

/// A layout of the paragraph's words: given the positions a line must
/// start at (each an index into the words, the break going before that
/// character), the lines it sets.
pub type Lines<'a> = dyn FnMut(&[usize]) -> Laid + 'a;

/// The most word spaces an over-wide item's cuts are chosen among, and
/// the most lines it is cut into; past either the wrap's own breaks
/// stand, which is the same rule decided one line at a time.
const EVEN_CUT_SPACES: usize = 12;
const EVEN_CUT_LINES: usize = 5;

/// Whether `ch` separates middle-dot items: U+00B7.
#[must_use]
pub fn is_separator(ch: char) -> bool {
    ch == '\u{00B7}'
}

fn is_open(ch: char) -> bool {
    matches!(ch, '(' | '（')
}

fn is_close(ch: char) -> bool {
    matches!(ch, ')' | '）')
}

fn is_space(ch: char) -> bool {
    matches!(ch, ' ' | '\u{00A0}')
}

/// Whether the character at `i` ends a run of items: a semicolon or an
/// ideographic comma anywhere; a comma, a full stop or a colon before a
/// space or the end, so `307,200`, `1.5` and `12:30` stay inside an item;
/// a line break.
fn is_edge(text: &[char], i: usize) -> bool {
    let ch = text[i];
    if matches!(ch, '，' | '、' | ';' | '；' | '\n' | LINE_BREAK) {
        return true;
    }
    // A comma, a full stop and a colon end a run only before a space or the
    // end, so `307,200`, `1.5` and `12:30` stay inside their item.
    matches!(ch, ',' | '.' | ':' | '。' | '：') && text.get(i + 1).is_none_or(|c| c.is_whitespace())
}

/// Whether the dot at `d` is spaced: a space on either side of it.
fn spaced(text: &[char], d: usize) -> bool {
    (d > 0 && is_space(text[d - 1])) || text.get(d + 1).is_some_and(|c| is_space(*c))
}

/// The items and groups of a paragraph's words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Analysis {
    /// Where a line may start after a spaced separator: its first
    /// character after the dot and the spaces.
    pub separator_starts: BTreeSet<usize>,
    /// The spaced separators themselves, which never open a line.
    pub separators: BTreeSet<usize>,
    /// Every item of a spaced run, as the range of its characters with no
    /// space at either end.
    pub items: Vec<Range<usize>>,
    /// Every parenthesised group, from its opening parenthesis to one
    /// past its closing one.
    pub groups: Vec<Range<usize>>,
}

impl Analysis {
    /// The item `at` falls strictly inside, so that a line starting at
    /// `at` would split it.
    fn item_at(&self, at: usize) -> Option<&Range<usize>> {
        self.items.iter().find(|i| i.start < at && at < i.end)
    }

    /// The innermost group a line starting at `at` would split.
    fn group_at(&self, at: usize) -> Option<&Range<usize>> {
        self.groups
            .iter()
            .filter(|g| g.start < at && at < g.end)
            .min_by_key(|g| g.end - g.start)
    }

    /// Whether `group` holds a separator of its own.
    fn has_separator(&self, group: &Range<usize>) -> bool {
        self.separator_starts
            .iter()
            .any(|s| group.start < *s && *s < group.end)
    }

    /// The last separator start inside `group` after `after` and at or
    /// before `at`.
    fn separator_before(&self, group: &Range<usize>, after: usize, at: usize) -> Option<usize> {
        self.separator_starts
            .range(after + 1..=at)
            .rev()
            .copied()
            .find(|s| group.start < *s && *s < group.end)
    }
}

/// The items, separators and groups of `text`.
#[must_use]
pub fn analyse(text: &[char]) -> Analysis {
    let mut out = Analysis::default();
    let mut open = Vec::new();
    for (i, ch) in text.iter().enumerate() {
        if is_open(*ch) {
            open.push(i);
        } else if is_close(*ch)
            && let Some(start) = open.pop()
        {
            out.groups.push(start..i + 1);
        }
    }
    out.groups.sort_by_key(|g| g.start);

    // Runs: stretches between edges, parentheses and the text's ends,
    // each at one depth. A run with a spaced separator is a list, and its
    // items run between its spaced separators and its ends.
    let mut start = 0;
    for i in 0..=text.len() {
        let ends = i == text.len() || is_edge(text, i) || is_open(text[i]) || is_close(text[i]);
        if !ends {
            continue;
        }
        let dots: Vec<usize> = (start..i)
            .filter(|d| is_separator(text[*d]) && spaced(text, *d))
            .collect();
        if !dots.is_empty() {
            let mut from = start;
            for (n, &d) in dots.iter().enumerate() {
                if n == 0 {
                    // The first item runs back to the run's edge unless that
                    // is a clause: then only its word next to the dot.
                    let first = last_words(text, from, d);
                    push_item(&mut out.items, text, first, d);
                } else {
                    push_item(&mut out.items, text, from, d);
                }
                out.separators.insert(d);
                let mut next = d + 1;
                while next < i && is_space(text[next]) {
                    next += 1;
                }
                if next < text.len() {
                    out.separator_starts.insert(next);
                }
                from = next;
            }
            let last = first_words(text, from, i);
            push_item(&mut out.items, text, from, last);
        }
        start = i + 1;
    }
    out.items.sort_by_key(|r| r.start);
    out
}

#[cfg(test)]
mod tests;
