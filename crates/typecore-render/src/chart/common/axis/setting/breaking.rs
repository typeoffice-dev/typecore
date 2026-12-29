//! Where a name breaks into lines and where one that is too long is cut.

use super::{NameLine, Setter};
use crate::chart::common::breaks::{lines_of, most_that_fit};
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
                head(line, |head| self.width(head) <= width)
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

    /// `text`, the first line of a name that goes on, cut to `width` with an ellipsis.
    fn cut(&self, text: &str, width: f64) -> NameLine {
        let fits = |kept: &str| self.width(&NameLine::cut(kept).text) <= width + pt_px(CUT_SLACK);
        NameLine::cut(kept(text, fits))
    }
}

/// How many bytes of `text`, which does not fit whole, a line takes: whole words, or as much of the first
/// one as `fits`, at least a character.
fn head(text: &str, fits: impl Fn(&str) -> bool) -> usize {
    let ends: Vec<usize> = text.match_indices(' ').map(|(at, _)| at).collect();
    let words = most_that_fit(ends.len(), |words| fits(&text[..ends[words - 1]]));
    match words.checked_sub(1).map(|last| ends[last]) {
        Some(end) if end > 0 => end,
        _ => letters(first_word(text), fits),
    }
}

/// What of `text` a line that is cut keeps: up to the last word that `fits`, or as much of the first one
/// where none does.
fn kept(text: &str, fits: impl Fn(&str) -> bool) -> &str {
    let ends = text.match_indices(' ').map(|(at, _)| at);
    let ends: Vec<usize> = ends.chain([text.len()]).collect();
    let words = |words: usize| text[..ends[words - 1]].trim_end();
    match most_that_fit(ends.len(), |most| fits(words(most))) {
        0 => &text[..letters(first_word(text), fits)],
        most => words(most),
    }
}

fn first_word(text: &str) -> &str {
    text.split(' ').next().unwrap_or(text)
}

/// The bytes of the most characters of `word`, at least one, that `fit`.
fn letters(word: &str, fit: impl Fn(&str) -> bool) -> usize {
    let ends: Vec<usize> = word
        .char_indices()
        .map(|(at, c)| at + c.len_utf8())
        .collect();
    let fits = ends.partition_point(|&end| fit(&word[..end]));
    ends.get(fits.saturating_sub(1)).copied().unwrap_or(0)
}

/// The words of `name`: what stands between its spaces.
pub(super) fn words(name: &str) -> impl Iterator<Item = &str> {
    name.split([' ', LINE_BREAK])
        .filter(|word| !word.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::common::breaks::tests::{texts, width};

    /// The last of the words' ends of `text` up to which every one fits, looked for one after another.
    fn one_by_one<'t>(
        ends: impl Iterator<Item = &'t str>,
        fits: impl Fn(&str) -> bool,
    ) -> Option<&'t str> {
        ends.take_while(|head| fits(head)).last()
    }

    #[test]
    fn a_line_takes_the_words_it_does_when_they_are_tried_one_by_one() {
        for text in texts(400, "iW ab ").iter().map(|text| text.trim()) {
            let first = text.split(' ').next().unwrap_or_default();
            for room in [0.0, 6.0, 20.0, 31.25, 55.0, 90.0] {
                let fits = |part: &str| width(part) <= room;
                let before = |(at, _): (usize, &str)| &text[..at];
                let words = one_by_one(text.match_indices(' ').map(before), fits);
                let words = words.map_or_else(|| letters(first, fits), str::len);
                assert_eq!(head(text, fits), words, "{text:?} in {room}");
                let heads = text.match_indices(' ').map(before).chain([text]);
                let words = one_by_one(heads.map(str::trim_end), fits);
                let words = words.unwrap_or_else(|| &text[..letters(first, fits)]);
                assert_eq!(kept(text, fits), words, "{text:?} cut to {room}");
            }
        }
    }
}
