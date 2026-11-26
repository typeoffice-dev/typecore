//! A text as terms are compared in it: every grapheme cluster in NFKC, so a halfwidth
//! katakana and a fullwidth Latin letter equal the characters they stand for, and in lower
//! case unless the term tells case apart. Each folded character remembers the bytes of the
//! original it came from.

use std::ops::Range;

use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

/// A text folded for comparison.
pub(super) struct Folded {
    pub chars: Vec<char>,
    /// For each folded character, the bytes of the original grapheme cluster it came from.
    pub origin: Vec<Range<usize>>,
}

impl Folded {
    pub fn of(text: &str, case_sensitive: bool) -> Self {
        let mut chars = Vec::with_capacity(text.len());
        let mut origin = Vec::with_capacity(text.len());
        for (start, cluster) in text.grapheme_indices(true) {
            let range = start..start + cluster.len();
            for c in cluster.nfkc() {
                if case_sensitive {
                    chars.push(c);
                    origin.push(range.clone());
                } else {
                    for lower in c.to_lowercase() {
                        chars.push(lower);
                        origin.push(range.clone());
                    }
                }
            }
        }
        Folded { chars, origin }
    }

    /// The bytes of the original that folded characters `from` to `to` (left out) came from.
    pub fn original(&self, from: usize, to: usize) -> Range<usize> {
        self.origin[from].start..self.origin[to - 1].end
    }
}
