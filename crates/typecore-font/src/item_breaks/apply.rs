//! Applying, stripping and reviewing a planned break.

use super::*;

/// Whether the break at `at` of `text` (a [`LINE_BREAK`]) is one this
/// module inserts: after a separator, before an opening parenthesis, or
/// inside an item (an R4 cut, which took a word space's place).
#[must_use]
pub fn is_managed(text: &[char], at: usize) -> bool {
    text.get(at) == Some(&LINE_BREAK)
        && (at.checked_sub(1).is_some_and(|i| is_separator(text[i]))
            || text.get(at + 1).is_some_and(|c| is_open(*c))
            || is_cut(text, at))
}

/// Whether the break at `at` stands inside an item, read with every line
/// break taken for the space it would be.
///
/// Only an item a separator opens counts: the first item of a run reaches
/// back to the run's edge, and a break there is as likely an author's
/// own line before a list (`제목↵가 · 나`) as a cut, so it is kept.
fn is_cut(text: &[char], at: usize) -> bool {
    let spaced: Vec<char> = text
        .iter()
        .map(|c| if *c == LINE_BREAK { ' ' } else { *c })
        .collect();
    let analysis = analyse(&spaced);
    analysis
        .item_at(at)
        .is_some_and(|item| analysis.separator_starts.contains(&item.start))
}

/// `text` without the breaks [`is_managed`] owns, and where each stood:
/// the index, in the answer, of the character the line started with. A
/// break after a spaced separator gives the space it stood in back, and
/// so does an R4 cut.
#[must_use]
pub fn strip(text: &[char]) -> (Vec<char>, Vec<usize>) {
    let (out, _, at) = strip_tagged(text, &vec![(); text.len()]);
    (out, at)
}

/// [`strip`], carrying a tag for each character (the run it came from),
/// a space given back taking the tag of the character before it.
#[must_use]
pub fn strip_tagged<T: Clone>(text: &[char], tags: &[T]) -> (Vec<char>, Vec<T>, Vec<usize>) {
    let mut out = Vec::with_capacity(text.len());
    let mut out_tags = Vec::with_capacity(text.len());
    let mut at = Vec::new();
    for (i, (ch, tag)) in text.iter().zip(tags).enumerate() {
        if is_managed(text, i) {
            // `a ·↵b` was `a · b`: the dot has a space before it. An R4 cut
            // took a word space's place.
            let after_dot = i >= 1 && is_separator(text[i - 1]);
            let spaced = after_dot && i >= 2 && text[i - 2] == ' ';
            let cut = !after_dot && !text.get(i + 1).is_some_and(|c| is_open(*c));
            if spaced || cut {
                out.push(' ');
                out_tags.push(tags[i.saturating_sub(1)].clone());
            }
            at.push(out.len());
            continue;
        }
        out.push(*ch);
        out_tags.push(tag.clone());
    }
    (out, out_tags, at)
}

/// `text` with a forced break before each of `breaks`; a break after a
/// spaced separator takes the space's place, so the line ends on the dot,
/// and so does an R4 cut inside an item.
#[must_use]
pub fn apply(text: &[char], breaks: &[usize]) -> Vec<char> {
    apply_tagged(text, &vec![(); text.len()], breaks).0
}

/// [`apply`], carrying a tag for each character, a break taking the tag
/// of the character after it.
#[must_use]
pub fn apply_tagged<T: Clone>(text: &[char], tags: &[T], breaks: &[usize]) -> (Vec<char>, Vec<T>) {
    let analysis = analyse(text);
    let mut out = Vec::with_capacity(text.len() + breaks.len());
    let mut out_tags = Vec::with_capacity(text.len() + breaks.len());
    for (i, (ch, tag)) in text.iter().zip(tags).enumerate() {
        if breaks.contains(&i) {
            let after_dot = out.len() >= 2 && is_separator(out[out.len() - 2]);
            let cut = analysis.item_at(i).is_some();
            if out.last() == Some(&' ') && (after_dot || cut) {
                out.pop();
                out_tags.pop();
            }
            out.push(LINE_BREAK);
            out_tags.push(tag.clone());
        }
        out.push(*ch);
        out_tags.push(tag.clone());
    }
    (out, out_tags)
}

/// What [`review`] found in one paragraph.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Review {
    /// The words without the managed breaks.
    pub stripped: Vec<char>,
    /// Where the paragraph's managed breaks stand now, in `stripped`.
    pub present: Vec<usize>,
    /// What the rule needs.
    pub plan: Plan,
    /// The paragraph as it should read: `stripped` with the plan's breaks.
    pub fixed: Vec<char>,
}

impl Review {
    /// Whether the paragraph's breaks are not the ones the rule needs:
    /// a line breaks where the rule forbids, or a forced break is stale.
    #[must_use]
    pub fn changed(&self) -> bool {
        self.present != self.plan.breaks
    }

    /// The managed breaks the paragraph holds and no longer needs.
    #[must_use]
    pub fn stale(&self) -> Vec<usize> {
        self.present
            .iter()
            .copied()
            .filter(|b| !self.plan.breaks.contains(b))
            .collect()
    }
}

/// Reviews one paragraph whose words, forced breaks included, are
/// `text`. `lines` lays out the words without the managed breaks (the
/// stripped words of the answer) with a line forced to start at each
/// index it is given.
pub fn review(text: &[char], lines: &mut Lines<'_>) -> Review {
    let (stripped, present) = strip(text);
    let plan = plan(&stripped, lines);
    let fixed = apply(&stripped, &plan.breaks);
    Review {
        stripped,
        present,
        plan,
        fixed,
    }
}
