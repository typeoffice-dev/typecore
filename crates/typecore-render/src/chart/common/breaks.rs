//! How much of a text a line takes, and the lines a name is broken into.

use super::pt_px;

/// What parts the lines a name states by itself.
pub(crate) const LINE_BREAK: char = '\n';

/// What stands for the end of a name that is cut.
const ELLIPSIS: char = '…';

/// How much wider than its room a cut name may be with its ellipsis, pt: a name of 70.80 pt stood in
/// 70.74 (`testing/powerpoint-probes/axis-readings`, `turns` slide 25).
const CUT_SLACK: f64 = 0.1;

/// A line of a name as it is set.
///
/// The ellipsis after a name that is cut counts in the room the name is cut to and nowhere else:
/// the name stands, and takes its room, as if it ended where it is cut
/// (`testing/powerpoint-probes/axis-readings`, `kept` and `low`; `side-legend`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NameLine {
    pub text: String,
    /// How many bytes of `text` are the name's own.
    own: usize,
}

impl NameLine {
    /// `kept`, the start of a name that goes on, with the ellipsis after it.
    fn cut(kept: &str) -> Self {
        Self {
            text: format!("{kept}{ELLIPSIS}"),
            own: kept.len(),
        }
    }

    /// The line with the space that follows its name, which a line that is cut does not reach.
    pub(crate) fn spaced(self) -> Self {
        if self.own < self.text.len() {
            return self;
        }
        Self::from(self.text + " ")
    }

    /// The line without the ellipsis.
    pub(crate) fn own(&self) -> &str {
        &self.text[..self.own]
    }
}

impl From<String> for NameLine {
    /// A line that is not cut.
    fn from(text: String) -> Self {
        Self {
            own: text.len(),
            text,
        }
    }
}

/// `name` in at most `most` lines at most `room` px wide, as `width` measures them: broken between
/// words and within a word that is wider, the last cut with an ellipsis where the name goes on.
///
/// Every line is measured by itself, never the rest of the name after it.
pub(crate) fn block(
    name: &str,
    room: f64,
    most: usize,
    width: impl Fn(&str) -> f64,
) -> Vec<NameLine> {
    let cut_room = room + pt_px(CUT_SLACK);
    let mut lines = Vec::new();
    let mut stated = name
        .trim()
        .split(LINE_BREAK)
        .map(str::trim_start)
        .filter(|text| !text.is_empty())
        .peekable();
    while let Some(text) = stated.next() {
        let ends = Ends::of(text);
        let mut start = 0;
        while start < text.len() {
            let mut end = ends.line(text, start, |line| width(line) <= room);
            let goes_on = end < text.len() || stated.peek().is_some();
            if goes_on && lines.len() + 1 >= most {
                let fits = |line: &str| width(&NameLine::cut(line.trim_end()).text) <= cut_room;
                end = ends.line(text, start, fits);
                lines.push(NameLine::cut(text[start..end].trim_end()));
                return lines;
            }
            lines.push(NameLine::from(text[start..end].trim_end().to_owned()));
            start = text.len() - text[end..].trim_start().len();
        }
    }
    if lines.is_empty() {
        lines.push(NameLine::from(name.to_owned()));
    }
    lines
}

/// Where the characters and the words of a text end, in bytes.
struct Ends {
    characters: Vec<usize>,
    words: Vec<usize>,
}

impl Ends {
    fn of(text: &str) -> Self {
        let spaces = text.match_indices(' ').map(|(at, _)| at);
        Self {
            characters: text
                .char_indices()
                .map(|(at, c)| at + c.len_utf8())
                .collect(),
            words: spaces.chain([text.len()]).collect(),
        }
    }

    /// Where a line of `text` that starts at `start` ends: after as many words as `fits` takes, or
    /// after as much of the first one, at least a character, where that is wider.
    fn line(&self, text: &str, start: usize, fits: impl Fn(&str) -> bool) -> usize {
        let before = self.characters.partition_point(|&end| end <= start);
        let left = &self.characters[before..];
        let most = most_that_fit(left.len(), |most| fits(&text[start..left[most - 1]]));
        let Some(&reached) = left.get(most.saturating_sub(1)) else {
            return text.len();
        };
        let words = self.words.partition_point(|&end| end <= reached);
        match words.checked_sub(1).map(|last| self.words[last]) {
            Some(end) if end > start => end,
            _ => reached,
        }
    }
}

/// The most of `count` things a line takes, `fits` saying whether it takes so many.
///
/// A line that does not take some of them takes no more, so the count asked for is doubled until it is
/// too many and halved between after that. No text measured is longer than twice the line, and a line of
/// `n` things is measured about twice as often as `n` has binary digits.
pub(crate) fn most_that_fit(count: usize, fits: impl Fn(usize) -> bool) -> usize {
    let (mut taken, mut asked) = (0, 1);
    while asked <= count && fits(asked) {
        (taken, asked) = (asked, 2 * asked);
    }
    let mut past = asked.min(count + 1);
    while past - taken > 1 {
        let between = usize::midpoint(taken, past);
        if fits(between) {
            taken = between;
        } else {
            past = between;
        }
    }
    taken
}

/// `words` on lines as full as `fits` lets them be, the words of a line a space apart; a word that does
/// not fit is alone on its line.
pub(crate) fn lines_of(words: &[&str], fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut lines = Vec::new();
    let mut left = words;
    while let Some(after_first) = left.len().checked_sub(1) {
        let more = most_that_fit(after_first, |more| fits(&left[..=more].join(" ")));
        let (line, after) = left.split_at(more + 1);
        lines.push(line.join(" "));
        left = after;
    }
    lines
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::Cell;

    use super::*;

    /// Texts of words of `letters` letters and of spaces, which look random and are the same in every run.
    pub(crate) fn texts(count: usize, letters: &str) -> Vec<String> {
        let letters: Vec<char> = letters.chars().collect();
        let mut state = 7_u64;
        let mut below = |sides: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            usize::try_from((state >> 33) % sides as u64).expect("below the sides")
        };
        let mut text = |_| {
            let length = below(60);
            (0..length).map(|_| letters[below(letters.len())]).collect()
        };
        (0..count).map(&mut text).collect()
    }

    /// A width that is not the sum of the widths of the words: a pair of letters stands closer.
    pub(crate) fn width(text: &str) -> f64 {
        let letters: Vec<char> = text.chars().collect();
        let each = letters.iter().map(|c| match c {
            ' ' => 2.25,
            'i' => 2.5,
            'W' => 9.0,
            _ => 5.0,
        });
        let closer = letters
            .windows(2)
            .filter(|pair| pair[0] == ' ' || pair[1] == 'W');
        each.sum::<f64>() - 0.5 * closer.count() as f64
    }

    #[test]
    fn as_many_fit_as_do_one_by_one() {
        for count in 0..40 {
            for most in 0..=count + 1 {
                let asked = Cell::new(0);
                let fits = |many: usize| {
                    asked.set(asked.get() + 1);
                    assert!((1..=count).contains(&many), "{many} of {count}");
                    many <= most
                };
                assert_eq!(most_that_fit(count, fits), most.min(count));
                assert!(asked.get() <= 2 * most.min(count).max(1).ilog2() + 2);
            }
        }
    }

    /// The last of the ends of `text` up to which every one fits, looked for one after another.
    fn one_by_one<'t>(
        ends: impl Iterator<Item = &'t str>,
        fits: impl Fn(&str) -> bool,
    ) -> Option<&'t str> {
        ends.take_while(|head| fits(head)).last()
    }

    /// What of `text` a line takes: its words, or the letters of its first one, tried one by one.
    fn head_of<'t>(text: &'t str, ends: &[&'t str], fits: &dyn Fn(&str) -> bool) -> &'t str {
        one_by_one(ends.iter().copied(), fits).unwrap_or_else(|| {
            let word = text.split(' ').next().unwrap_or_default();
            let letters = word
                .char_indices()
                .map(|(at, c)| &word[..at + c.len_utf8()]);
            let first = letters.clone().next().unwrap_or_default();
            one_by_one(letters, fits).unwrap_or(first)
        })
    }

    #[test]
    fn a_name_is_broken_and_cut_where_it_is_when_its_words_are_tried_one_by_one() {
        for text in texts(400, "iW ab \n") {
            for room in [0.0, 6.0, 20.0, 31.25, 55.0, 90.0] {
                for most in [1, 2, 5, usize::MAX] {
                    let mut set = Vec::new();
                    let mut rest = text.trim();
                    while !rest.is_empty() {
                        let line = rest.split(LINE_BREAK).next().unwrap_or_default();
                        let before = line.match_indices(' ').map(|(at, _)| &line[..at]);
                        let ends: Vec<&str> = before.chain([line]).collect();
                        let taken = head_of(line, &ends, &|part| width(part) <= room);
                        if set.len() + 1 >= most && taken.len() < rest.len() {
                            let ends: Vec<&str> = ends.iter().map(|end| end.trim_end()).collect();
                            let cut = |part: &str| {
                                width(&format!("{part}{ELLIPSIS}")) <= room + pt_px(CUT_SLACK)
                            };
                            set.push(format!("{}{ELLIPSIS}", head_of(line, &ends, &cut)));
                            break;
                        }
                        set.push(taken.trim_end().to_owned());
                        rest = rest[taken.len()..].trim_start();
                    }
                    if set.is_empty() {
                        set.push(text.clone());
                    }
                    let lines = block(&text, room, most, width);
                    let lines: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
                    assert_eq!(lines, set, "{text:?} in {most} lines of {room}");
                }
            }
        }
    }

    /// A name of one word or of many is not measured anew for each line it is broken into.
    #[test]
    fn what_a_name_measures_grows_with_its_letters_and_not_with_its_lines() {
        let measured = |name: &str, on_a_line: usize| {
            let letters = Cell::new(0);
            let lines = block(name, on_a_line as f64, usize::MAX, |line| {
                letters.set(letters.get() + line.len());
                line.len() as f64
            });
            assert!(
                lines.len() >= name.len() / (on_a_line + 1),
                "{}",
                lines.len()
            );
            letters.get()
        };
        for name in ["a".repeat(12_000), "a ".repeat(6_000)] {
            for on_a_line in [1, 10, 6_000] {
                let measured = measured(&name, on_a_line);
                assert!(measured < 200_000, "{measured} on lines of {on_a_line}");
            }
        }
    }

    #[test]
    fn words_break_where_they_do_when_they_are_added_one_by_one() {
        for text in texts(400, "iW ab ") {
            let words: Vec<&str> = text.split(' ').filter(|word| !word.is_empty()).collect();
            for room in [0.0, 9.0, 20.0, 31.25, 55.0, 90.0, 400.0] {
                let mut added: Vec<String> = Vec::new();
                for word in &words {
                    let longer = added.last().map(|line| format!("{line} {word}"));
                    match (longer, added.last_mut()) {
                        (Some(longer), Some(line)) if width(&longer) <= room => *line = longer,
                        _ => added.push((*word).to_owned()),
                    }
                }
                let lines = lines_of(&words, |line| width(line) <= room);
                assert_eq!(lines, added, "{text:?} in {room}");
            }
        }
    }

    /// A line is not measured anew for each word on it.
    #[test]
    fn what_is_measured_grows_with_the_words_and_not_with_the_words_of_a_line() {
        let measured = |on_a_line: usize| {
            let words = vec!["a"; 12_000];
            let letters = Cell::new(0);
            let lines = lines_of(&words, |line| {
                letters.set(letters.get() + line.len());
                line.len() < 2 * on_a_line
            });
            assert_eq!(lines.len(), words.len() / on_a_line);
            letters.get()
        };
        assert!(measured(10) < 200_000, "{}", measured(10));
        assert!(measured(6_000) < 700_000, "{}", measured(6_000));
    }
}
