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

/// The most words an item at the edge of a spaced run holds. The first
/// item runs back to the run's edge and the last runs on to it, and in
/// running prose that edge can be a whole clause
/// (`…4 · 9개월 차 시연으로 진척을 실물로 확인하며 24개월 안에 인도합니다.`):
/// past this many words the item is prose, and only its word next to the
/// dot is bound to it. A middle item is bounded by its two separators.
pub const EDGE_ITEM_WORDS: usize = 3;

/// Where the first item of a run, ending at `end`, starts: at `from`, or
/// at its last word when it holds more than [`EDGE_ITEM_WORDS`].
fn last_words(text: &[char], from: usize, end: usize) -> usize {
    if words(&text[from..end]) <= EDGE_ITEM_WORDS {
        return from;
    }
    let mut end = end;
    while end > from && is_space(text[end - 1]) {
        end -= 1;
    }
    let mut at = end;
    while at > from && !is_space(text[at - 1]) {
        at -= 1;
    }
    at
}

/// Where the last item of a run, starting at `from`, ends: at `end`, or
/// after its first word when it holds more than [`EDGE_ITEM_WORDS`].
fn first_words(text: &[char], from: usize, end: usize) -> usize {
    if words(&text[from..end]) <= EDGE_ITEM_WORDS {
        return end;
    }
    let mut at = from;
    while at < end && !is_space(text[at]) {
        at += 1;
    }
    at
}

fn words(text: &[char]) -> usize {
    text.split(|c| is_space(*c))
        .filter(|w| !w.is_empty())
        .count()
}

/// Adds the item `start..end` with its spaces trimmed, if anything is
/// left of it.
fn push_item(items: &mut Vec<Range<usize>>, text: &[char], mut start: usize, mut end: usize) {
    while start < end && is_space(text[start]) {
        start += 1;
    }
    while end > start && is_space(text[end - 1]) {
        end -= 1;
    }
    if start < end {
        items.push(start..end);
    }
}

/// What a line start inside the rule's reach needs.
enum Need {
    /// Force a line to start here instead.
    Break(usize),
    /// The break stands: inside a group that cannot move without adding
    /// a line, at a place the rule allows.
    Stands,
    /// R4: an item wider than its line on its own, broken at a space
    /// inside it; information, not a fault.
    Overwide,
}

/// The forced breaks the rule needs in `text`, which holds none of the
/// kind this module inserts ([`strip`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Where a forced line break goes, as the index of the character the
    /// new line starts with, in order.
    pub breaks: Vec<usize>,
    /// Line starts inside an item wider than its line on its own (R4),
    /// where the item breaks at a word space.
    pub overwide: Vec<usize>,
}

/// The forced breaks `text` needs, decided against `lines`, its layout.
///
/// Lines are taken in order: the first line start that breaks the rule
/// gets a forced break at the latest place the rule allows on its line,
/// and the words are laid out again before the next one is read, so a
/// break decided earlier moves the lines after it.
pub fn plan(text: &[char], lines: &mut Lines<'_>) -> Plan {
    let analysis = analyse(text);
    let mut out = Plan::default();
    if analysis.items.is_empty() && analysis.groups.is_empty() {
        return out;
    }
    let mut standing: BTreeSet<usize> = BTreeSet::new();
    // Each pass either forces one break before the first wrong start or
    // ends, and a forced break is never taken back, so the passes are
    // bounded by the characters.
    for _ in 0..=text.len() {
        let starts = lines(&out.breaks).starts;
        let mut previous = 0;
        let mut forced: Option<Vec<usize>> = None;
        for &at in &starts {
            let given = out.breaks.contains(&at)
                || at.checked_sub(1).and_then(|i| text.get(i)) == Some(&LINE_BREAK)
                || standing.contains(&at);
            if !given {
                match need(&analysis, at, previous, &out.breaks, lines) {
                    None | Some(Need::Stands) => {
                        standing.insert(at);
                    }
                    Some(Need::Break(to)) => {
                        forced = Some(vec![to]);
                        break;
                    }
                    Some(Need::Overwide) => {
                        // R4: the item that opens this line is cut at the
                        // word spaces that leave its lines most even.
                        let cuts = item_opening(&analysis, at, previous)
                            .and_then(|item| even_cut(text, &analysis, &item, &out.breaks, lines))
                            .filter(|cuts| cuts.iter().any(|c| !out.breaks.contains(c)));
                        if let Some(cuts) = cuts {
                            forced = Some(cuts);
                            break;
                        }
                        out.overwide.push(at);
                        standing.insert(at);
                    }
                }
            }
            previous = at;
        }
        match forced {
            Some(to) => {
                out.breaks.extend(to);
                out.breaks.sort_unstable();
                out.breaks.dedup();
                // A start accepted against the old layout is asked again.
                standing.clear();
                out.overwide.clear();
            }
            None => break,
        }
    }
    // A forced break inside an item is an R4 cut.
    for b in &out.breaks {
        if analysis.item_at(*b).is_some() && !out.overwide.contains(b) {
            out.overwide.push(*b);
        }
    }
    out.overwide.sort_unstable();
    out
}

/// The item that opens the line starting at `previous` and that the line
/// starting at `at` breaks inside, or whose separator opens that line.
fn item_opening(analysis: &Analysis, at: usize, previous: usize) -> Option<Range<usize>> {
    let item = if analysis.separators.contains(&at) {
        analysis.items.iter().rev().find(|i| i.end <= at)
    } else {
        analysis.item_at(at)
    }?;
    (item.start == previous).then(|| item.clone())
}

/// R4: where an item wider than its line is cut, at its word spaces (the
/// ones outside parentheses where it has any): of the cuts giving the
/// fewest lines, the one whose widest line is narrowest. A cut is taken
/// only where the layout sets the item exactly at it. `None` where no
/// cut within the bounds holds the item.
fn even_cut(
    text: &[char],
    analysis: &Analysis,
    item: &Range<usize>,
    breaks: &[usize],
    lines: &mut Lines<'_>,
) -> Option<Vec<usize>> {
    let spaces: Vec<usize> = (item.start + 1..item.end)
        .filter(|p| is_space(text[p - 1]) && !is_space(text[*p]))
        .collect();
    let outside: Vec<usize> = spaces
        .iter()
        .copied()
        .filter(|p| analysis.group_at(*p).is_none())
        .collect();
    let spaces = if outside.is_empty() { spaces } else { outside };
    if spaces.is_empty() || spaces.len() > EVEN_CUT_SPACES {
        return None;
    }
    for n in 1..=spaces.len().min(EVEN_CUT_LINES) {
        let mut best: Option<(f64, Vec<usize>)> = None;
        for combo in combinations(&spaces, n) {
            let mut with: Vec<usize> = breaks.to_vec();
            with.extend(combo.iter().copied());
            with.sort_unstable();
            with.dedup();
            let laid = lines(&with);
            let inside_ok = laid
                .starts
                .iter()
                .filter(|s| item.start < **s && **s < item.end)
                .all(|s| combo.contains(s));
            if !inside_ok {
                continue;
            }
            // The widths of the item's own pieces, laid out with a break
            // after the item too, so its last piece stands alone: the
            // piece it opens and each one a cut opens.
            let mut alone = with.clone();
            if item.end < text.len() {
                alone.push(item.end);
                alone.sort_unstable();
                alone.dedup();
            }
            let pieces = lines(&alone);
            let widest = std::iter::once(0)
                .chain(pieces.starts.iter().copied())
                .zip(pieces.widths.iter().copied())
                .filter(|(start, _)| *start == item.start || combo.contains(start))
                .map(|(_, width)| width)
                .fold(0.0_f64, f64::max);
            if best.as_ref().is_none_or(|(w, _)| widest < *w) {
                best = Some((widest, combo));
            }
        }
        if let Some((_, combo)) = best {
            return Some(combo);
        }
    }
    None
}

/// Every choice of `k` of `pool`, in order.
fn combinations(pool: &[usize], k: usize) -> Vec<Vec<usize>> {
    if k == 0 {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    for (i, first) in pool.iter().enumerate() {
        for mut rest in combinations(&pool[i + 1..], k - 1) {
            rest.insert(0, *first);
            out.push(rest);
        }
    }
    out
}

/// What the line starting at `at`, on a line that starts at `previous`,
/// needs; `None` where the rule does not reach it.
fn need(
    analysis: &Analysis,
    at: usize,
    previous: usize,
    breaks: &[usize],
    lines: &mut Lines<'_>,
) -> Option<Need> {
    // A line never opens on a separator. One that does is read as a break
    // inside the item before the dot, which has to go down with it.
    let opens_on_dot = analysis.separators.contains(&at);
    let item = if opens_on_dot {
        analysis.items.iter().rev().find(|i| i.end <= at).cloned()
    } else {
        analysis.item_at(at).cloned()
    };
    let group = analysis.group_at(at).cloned();
    if item.is_none() && group.is_none() {
        return None;
    }
    let mut count = |extra: Option<usize>| {
        let mut with: Vec<usize> = breaks.to_vec();
        with.extend(extra);
        with.sort_unstable();
        with.dedup();
        lines(&with).starts.len()
    };
    if let Some(group) = group {
        let at_separator =
            !opens_on_dot && analysis.separator_starts.contains(&at) && item.is_none();
        let inside = if at_separator {
            Some(at)
        } else {
            analysis.separator_before(&group, previous, at)
        };
        if group.start > previous {
            // R2: the group moves whole unless that costs a line the
            // break inside it does not.
            let moved = count(Some(group.start));
            return Some(match inside {
                Some(s) if s == at => {
                    if moved <= count(None) {
                        Need::Break(group.start)
                    } else {
                        Need::Stands
                    }
                }
                Some(s) => {
                    if moved <= count(Some(s)) {
                        Need::Break(group.start)
                    } else {
                        Need::Break(s)
                    }
                }
                None if item.is_some() || analysis.has_separator(&group) => {
                    Need::Break(group.start)
                }
                None => {
                    if moved <= count(None) {
                        Need::Break(group.start)
                    } else {
                        Need::Stands
                    }
                }
            });
        }
        // The group starts this line or an earlier one, so it cannot move
        // whole: R3.
        return Some(match inside {
            Some(s) if s == at => Need::Stands,
            Some(s) => Need::Break(s),
            None if item.is_some() || analysis.has_separator(&group) => Need::Overwide,
            None => Need::Stands,
        });
    }
    let item = item?;
    Some(if item.start > previous {
        Need::Break(item.start)
    } else {
        Need::Overwide
    })
}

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

#[cfg(test)]
mod tests {
    use super::*;

    /// A greedy layout of fixed-width characters: every character one
    /// unit wide, breaks at spaces, a column `width` units wide, a forced
    /// start wherever asked and after each [`LINE_BREAK`]. Trailing
    /// spaces do not count against the column, as in the real wrap.
    fn greedy(text: &[char], width: usize) -> impl FnMut(&[usize]) -> Laid + '_ {
        move |forced: &[usize]| {
            let starts = greedy_starts(text, width, forced);
            let mut widths = Vec::new();
            let mut from = 0;
            for s in starts.iter().copied().chain(std::iter::once(text.len())) {
                let line: String = text[from..s].iter().filter(|c| **c != LINE_BREAK).collect();
                #[allow(clippy::cast_precision_loss)]
                widths.push(line.trim_end().chars().count() as f64);
                from = s;
            }
            Laid { starts, widths }
        }
    }

    fn greedy_starts(text: &[char], width: usize, forced: &[usize]) -> Vec<usize> {
        {
            let mut starts = Vec::new();
            let mut line_start = 0;
            let mut last_space: Option<usize> = None;
            let mut i = 0;
            while i < text.len() {
                if i > line_start && (forced.contains(&i) || text[i - 1] == LINE_BREAK) {
                    starts.push(i);
                    line_start = i;
                    last_space = None;
                }
                let ch = text[i];
                if ch == ' ' {
                    last_space = Some(i);
                } else if ch != LINE_BREAK && i + 1 - line_start > width {
                    let at = match last_space {
                        Some(s) if s + 1 > line_start => s + 1,
                        _ => i,
                    };
                    if at > line_start {
                        starts.push(at);
                        line_start = at;
                        last_space = None;
                        i = at;
                        continue;
                    }
                }
                i += 1;
            }
            starts
        }
    }

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    fn render(text: &[char], width: usize) -> Vec<String> {
        let starts = greedy_starts(text, width, &[]);
        let mut out = Vec::new();
        let mut from = 0;
        for s in starts.into_iter().chain(std::iter::once(text.len())) {
            let line: String = text[from..s].iter().filter(|c| **c != LINE_BREAK).collect();
            out.push(line.trim_end().to_owned());
            from = s;
        }
        out
    }

    /// One row of `tests/item_breaks_cases.txt`.
    struct Case {
        width: usize,
        words: String,
        lines: Vec<String>,
        overwide: usize,
    }

    fn cases() -> Vec<Case> {
        include_str!("../tests/item_breaks_cases.txt")
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .map(|l| {
                let cols: Vec<&str> = l.split(" | ").collect();
                assert_eq!(cols.len(), 4, "a case has four columns: {l}");
                Case {
                    width: cols[0].trim().parse().expect("a width"),
                    words: cols[1].to_owned(),
                    lines: cols[2].split(" / ").map(str::to_owned).collect(),
                    overwide: cols[3].trim().parse().expect("a count"),
                }
            })
            .collect()
    }

    /// Every case of the table: the lines the rule's breaks give, and how
    /// many starts it reports under R4. The table holds at least one case
    /// of each rule, so a rule that stops acting turns a row red.
    #[test]
    fn every_case_of_the_table_is_set_as_written() {
        let cases = cases();
        assert!(
            cases.len() >= 10,
            "the table was read: {} cases",
            cases.len()
        );
        let mut wrong = Vec::new();
        for case in &cases {
            let words = chars(&case.words);
            let found = review(&words, &mut greedy(&strip(&words).0, case.width));
            let lines = render(&found.fixed, case.width);
            let want = if case.lines == ["="] {
                render(&words, case.width)
            } else {
                case.lines.clone()
            };
            if lines != want || found.plan.overwide.len() != case.overwide {
                wrong.push(format!(
                    "{} at {}: {:?} with {} R4 starts, the table says {:?} with {}",
                    case.words,
                    case.width,
                    lines,
                    found.plan.overwide.len(),
                    want,
                    case.overwide
                ));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// The fixed words of the R1 case, as written into the deck: the space
    /// after the dot gives way to the break, so the line ends on the dot.
    #[test]
    fn a_break_after_a_spaced_dot_takes_the_space() {
        let words = chars("가나다 · 결함 수정 · 라");
        let found = review(&words, &mut greedy(&strip(&words).0, 9));
        assert_eq!(found.fixed, chars("가나다 ·\u{b}결함 수정 · 라"));
    }

    #[test]
    fn items_and_groups_are_read_from_the_words() {
        let t = chars("개발 파트(구현 · 결함 수정 · 강의)");
        let a = analyse(&t);
        let items: Vec<String> = a
            .items
            .iter()
            .map(|r| t[r.clone()].iter().collect())
            .collect();
        assert_eq!(items, vec!["구현", "결함 수정", "강의"]);
        assert_eq!(a.groups.len(), 1);
        // A tight dot makes no items.
        assert!(analyse(&chars("하드웨어·소프트웨어 구성")).items.is_empty());
    }

    /// A forced break the words no longer need is stale and goes; one
    /// the rule still needs stays where it is.
    #[test]
    fn a_stale_forced_break_is_reported_and_taken_out() {
        let t = chars("가나다 ·\u{b}결함 수정 · 라");
        let stripped = strip(&t).0;
        assert_eq!(stripped, chars("가나다 · 결함 수정 · 라"));
        let wide = review(&t, &mut greedy(&stripped, 40));
        assert!(wide.changed());
        assert_eq!(wide.stale().len(), 1);
        assert_eq!(wide.fixed, stripped);
        let narrow = review(&t, &mut greedy(&stripped, 9));
        assert!(!narrow.changed(), "{narrow:?}");
        assert_eq!(narrow.fixed, t);
    }

    /// An R4 cut inside an item a separator opens is the module's own: in
    /// a column wide enough for the item it is stale and gives its space
    /// back, and at the width that needs it, it stays.
    #[test]
    fn an_r4_cut_is_taken_out_when_the_item_fits() {
        let t = chars("가 ·\u{b}가나다\u{b}라마바사 아 · 자");
        let stripped = strip(&t).0;
        assert_eq!(stripped, chars("가 · 가나다 라마바사 아 · 자"));
        let wide = review(&t, &mut greedy(&stripped, 40));
        assert_eq!(wide.stale().len(), 2, "{wide:?}");
        assert_eq!(wide.fixed, stripped);
        let narrow = review(&t, &mut greedy(&stripped, 8));
        assert!(!narrow.changed(), "{narrow:?}");
    }

    /// An author's own break (not after a separator, not before a
    /// parenthesis, not inside an item a separator opens) is never taken
    /// out.
    #[test]
    fn an_author_break_elsewhere_is_kept() {
        let t = chars("첫째 줄\u{b}둘째 · 셋째");
        let r = review(&t, &mut greedy(&strip(&t).0, 40));
        assert_eq!(r.stripped, t);
        assert!(!r.changed());
    }
}
