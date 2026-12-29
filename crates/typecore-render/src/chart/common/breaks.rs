//! How much of a text a line takes.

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
