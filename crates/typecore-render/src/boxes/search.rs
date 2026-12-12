//! Finding a query in the words a page draws, each occurrence with the
//! boxes covering it and the words around it (SlideGlance 1's
//! `slide_search_boxes`).

use typecore_draw::Rect;
use typecore_text::drawn::char_boxes::CharBox;

use super::text::{SlideText, line_unions};

/// One occurrence of a query in a page's words.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchHit {
    /// The key of the element the words are drawn in.
    pub key: String,
    /// The table cell the occurrence is in, as its row and its place in the
    /// row, both from 0; `None` for a shape's words. `from` and `to` then
    /// count over that cell's text.
    pub cell: Option<(usize, usize)>,
    /// Where the occurrence starts in its element's (or cell's) whole text,
    /// in characters in drawing order.
    pub from: usize,
    /// One past its last character, on the same counting.
    pub to: usize,
    /// The boxes covering it, one a line, in page px.
    pub boxes: Vec<Rect>,
    /// The occurrence with the words around it, as a list of results shows
    /// it.
    pub excerpt: SearchExcerpt,
}

/// An occurrence with up to [`EXCERPT_REACH`] characters of its own body's
/// words on each side, as the page draws them. The characters of two lines
/// are joined by a space where neither side already ends in one, since a
/// line break is where the drawing puts space between two words. The
/// excerpt never reaches into another body, as an occurrence does not.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchExcerpt {
    /// The words before the occurrence.
    pub before: String,
    /// The occurrence as the page draws it, in its own case.
    pub matched: String,
    /// The words after it.
    pub after: String,
    /// Whether the body's words go on before [`Self::before`].
    pub cut_before: bool,
    /// Whether they go on after [`Self::after`].
    pub cut_after: bool,
}

/// How many characters of a body's words an excerpt shows on each side of
/// an occurrence.
pub const EXCERPT_REACH: usize = 24;

impl SlideText<'_> {
    /// Every occurrence of `query` in the words the page draws, in its
    /// shapes and its tables' cells, with the boxes covering each, in the
    /// order the page draws them.
    ///
    /// The comparison is per character and ignores case: two characters
    /// match where their lowercase forms are equal, so an occurrence's
    /// `from` and `to` count the same characters [`SlideText::char_boxes`]
    /// reports; a fold that changes a word's length is not found. An empty
    /// query matches nothing. Occurrences do not overlap: the search
    /// resumes after the one it found. An occurrence never crosses from one
    /// body into the next (two shapes' words are not one sentence however
    /// the page orders them), nor a line break or a paragraph's end, and a
    /// table's cells are searched where the table draws them, row by row.
    /// A field's words (a slide number, a date) are not searched: an
    /// occurrence holding one of them is no occurrence (PowerPoint 16.114,
    /// measured: 「1」 and 「world 1」 are not found where a slide number
    /// field draws the 1).
    #[must_use]
    pub fn search(&self, query: &str) -> Vec<SearchHit> {
        let wanted: Vec<char> = query.chars().collect();
        let mut out = Vec::new();
        if wanted.is_empty() {
            return out;
        }
        for p in &self.placed {
            let text: Vec<char> = p.boxes.iter().map(|b| b.text).collect();
            let mut at = 0;
            while at + wanted.len() <= text.len() {
                let found = text[at..at + wanted.len()]
                    .iter()
                    .zip(&wanted)
                    .all(|(a, b)| same_letter(*a, *b))
                    && unbroken(&p.boxes[at..at + wanted.len()])
                    && !p.boxes[at..at + wanted.len()].iter().any(|b| b.field);
                if !found {
                    at += 1;
                    continue;
                }
                let (from, to) = (at, at + wanted.len());
                out.push(SearchHit {
                    key: p.key.to_owned(),
                    cell: p.cell,
                    from,
                    to,
                    boxes: line_unions(p.at, p.boxes[from..to].iter()),
                    excerpt: excerpt_of(p.boxes, from, to),
                });
                at = to;
            }
        }
        out
    }
}

/// Whether `boxes` stand one after another in one paragraph: no line break
/// and no paragraph's end between two of them, which PowerPoint's find does
/// not run across (PowerPoint 16.114, measured: 「al」, a line break and
/// 「pha」 are no 「alpha」).
fn unbroken(boxes: &[CharBox]) -> bool {
    boxes
        .windows(2)
        .all(|w| w[0].paragraph == w[1].paragraph && w[0].offset + 1 == w[1].offset)
}

/// Whether two characters are the same letter, ignoring case.
fn same_letter(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

/// The characters `boxes[from..to]`, a space standing for each line break
/// between two of them that neither side already spaces.
fn drawn_words(boxes: &[CharBox], from: usize, to: usize) -> String {
    let mut out = String::new();
    let mut last: Option<&CharBox> = None;
    for b in boxes.iter().take(to).skip(from) {
        if last.is_some_and(|prev| breaks_between(prev, b)) {
            out.push(' ');
        }
        out.push(b.text);
        last = Some(b);
    }
    out
}

/// Whether the drawing puts a line break between `a` and the `b` after it
/// that neither character already spaces.
fn breaks_between(a: &CharBox, b: &CharBox) -> bool {
    a.line != b.line && !a.text.is_whitespace() && !b.text.is_whitespace()
}

/// The excerpt of the occurrence `from..to` of `boxes`.
fn excerpt_of(boxes: &[CharBox], from: usize, to: usize) -> SearchExcerpt {
    let start = from.saturating_sub(EXCERPT_REACH);
    let end = to.saturating_add(EXCERPT_REACH).min(boxes.len());
    let mut before = drawn_words(boxes, start, from);
    if from > 0 && breaks_between(&boxes[from - 1], &boxes[from]) {
        before.push(' ');
    }
    let mut after = String::new();
    if to < boxes.len() && to > 0 && breaks_between(&boxes[to - 1], &boxes[to]) {
        after.push(' ');
    }
    after.push_str(&drawn_words(boxes, to, end));
    SearchExcerpt {
        before,
        matched: drawn_words(boxes, from, to),
        after,
        cut_before: start > 0,
        cut_after: end < boxes.len(),
    }
}
