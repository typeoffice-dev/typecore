//! Where a name breaks into lines and where one that is too long is cut.

use super::{NameLine, Setter};
use crate::chart::common::pt_px;

/// What parts the lines a name states by itself.
pub(super) const LINE_BREAK: char = '\n';

/// What stands for the end of a name that is cut.
const ELLIPSIS: char = '…';

/// How much wider than its room a cut name may be with its ellipsis, pt: a name of 70.80 pt stood in
/// 70.74 (`turns` slide 25).
const CUT_SLACK: f64 = 0.1;

impl NameLine {
    /// `kept`, the start of a name that goes on, with the ellipsis after it.
    fn cut(kept: &str) -> Self {
        Self {
            text: format!("{kept}{ELLIPSIS}"),
            own: kept.len(),
        }
    }
}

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
        let mut lines: Vec<String> = Vec::new();
        for word in words(name) {
            let longer = lines.last().map(|line| format!("{line} {word}"));
            match (longer, lines.last_mut()) {
                (Some(longer), Some(line)) if self.width(&longer) <= width => *line = longer,
                _ => lines.push(word.to_owned()),
            }
        }
        if lines.is_empty() {
            lines.push(name.to_owned());
        }
        lines
    }

    /// `name` in at most `most` lines at most `width` px wide, broken between words and within a
    /// word that is wider, the last cut with an ellipsis where the name goes on.
    pub(super) fn block(&self, name: &str, width: f64, most: usize) -> Vec<NameLine> {
        let mut lines = Vec::new();
        let mut rest = name.trim();
        while !rest.is_empty() {
            let line = rest.split(LINE_BREAK).next().unwrap_or(rest);
            let whole = self.width(line) <= width;
            if lines.len() + 1 >= most && !(whole && line.len() == rest.len()) {
                lines.push(self.cut(line, width));
                break;
            }
            let taken = if whole {
                line.len()
            } else {
                self.head(line, width)
            };
            let (line, tail) = rest.split_at(taken);
            lines.push(NameLine::from(line.trim_end().to_owned()));
            rest = tail.trim_start();
        }
        if lines.is_empty() {
            lines.push(NameLine::from(name.to_owned()));
        }
        lines
    }

    /// How many bytes of `text`, which is wider than `width`, a line takes: whole words, or as
    /// much of the first one as fits, at least a character.
    fn head(&self, text: &str, width: f64) -> usize {
        let mut fitting = 0;
        for (at, _) in text.match_indices(' ') {
            if self.width(&text[..at]) > width {
                break;
            }
            fitting = at;
        }
        if fitting > 0 {
            return fitting;
        }
        let first = text.find(' ').unwrap_or(text.len());
        self.letters(&text[..first], |head| self.width(head) <= width)
    }

    /// The bytes of the most characters of `word`, at least one, that `fit`.
    fn letters(&self, word: &str, fit: impl Fn(&str) -> bool) -> usize {
        let ends: Vec<usize> = word
            .char_indices()
            .map(|(at, c)| at + c.len_utf8())
            .collect();
        let fits = ends.partition_point(|&end| fit(&word[..end]));
        ends.get(fits.saturating_sub(1)).copied().unwrap_or(0)
    }

    /// `text`, the first line of a name that goes on, cut to `width` with an ellipsis: after the
    /// last word that leaves room for it, within the first where none does.
    fn cut(&self, text: &str, width: f64) -> NameLine {
        let fits = |kept: &str| self.width(&NameLine::cut(kept).text) <= width + pt_px(CUT_SLACK);
        let mut kept = None;
        let ends = text.match_indices(' ').map(|(at, _)| at);
        for at in ends.chain([text.len()]) {
            let head = text[..at].trim_end();
            if !fits(head) {
                break;
            }
            kept = Some(head);
        }
        NameLine::cut(kept.unwrap_or_else(|| {
            let first = text.find(' ').unwrap_or(text.len());
            &text[..self.letters(&text[..first], fits)]
        }))
    }
}

/// The words of `name`: what stands between its spaces.
pub(super) fn words(name: &str) -> impl Iterator<Item = &str> {
    name.split([' ', LINE_BREAK])
        .filter(|word| !word.is_empty())
}
