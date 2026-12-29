//! Where a name breaks into lines and where one that is too long is cut.

use super::Setter;
use crate::chart::common::breaks::{LINE_BREAK, NameLine, block, lines_of};

impl Setter<'_, '_, '_> {
    /// `name` broken between its words into lines at most `width` px wide, a word that is wider on
    /// a line of its own.
    pub(super) fn broken(&self, name: &str, width: f64) -> Vec<NameLine> {
        name.split(LINE_BREAK)
            .flat_map(|line| self.broken_line(line, width))
            .map(NameLine::from)
            .collect()
    }

    fn broken_line(&self, name: &str, width: f64) -> Vec<String> {
        if self.width(name) <= width {
            return vec![name.to_owned()];
        }
        let words: Vec<&str> = words(name).collect();
        let mut lines = lines_of(&words, |line| self.width(line) <= width);
        if lines.is_empty() {
            lines.push(name.to_owned());
        }
        lines
    }

    /// `name` in at most `most` lines at most `width` px wide, broken between words and within a
    /// word that is wider, the last cut with an ellipsis where the name goes on.
    pub(super) fn block(&self, name: &str, width: f64, most: usize) -> Vec<NameLine> {
        block(name, width, most, |line| self.width(line))
    }
}

/// The words of `name`: what stands between its spaces.
pub(super) fn words(name: &str) -> impl Iterator<Item = &str> {
    name.split([' ', LINE_BREAK])
        .filter(|word| !word.is_empty())
}
