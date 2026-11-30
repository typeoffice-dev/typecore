//! Planning where an item list breaks.

use super::*;

/// The most words an item at the edge of a spaced run holds. The first
/// item runs back to the run's edge and the last runs on to it, and in
/// running prose that edge can be a whole clause
/// (`…4 · 9개월 차 시연으로 진척을 실물로 확인하며 24개월 안에 인도합니다.`):
/// past this many words the item is prose, and only its word next to the
/// dot is bound to it. A middle item is bounded by its two separators.
pub const EDGE_ITEM_WORDS: usize = 3;

/// Where the first item of a run, ending at `end`, starts: at `from`, or
/// at its last word when it holds more than [`EDGE_ITEM_WORDS`].
pub(super) fn last_words(text: &[char], from: usize, end: usize) -> usize {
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
pub(super) fn first_words(text: &[char], from: usize, end: usize) -> usize {
    if words(&text[from..end]) <= EDGE_ITEM_WORDS {
        return end;
    }
    let mut at = from;
    while at < end && !is_space(text[at]) {
        at += 1;
    }
    at
}

pub(super) fn words(text: &[char]) -> usize {
    text.split(|c| is_space(*c))
        .filter(|w| !w.is_empty())
        .count()
}

/// Adds the item `start..end` with its spaces trimmed, if anything is
/// left of it.
pub(super) fn push_item(
    items: &mut Vec<Range<usize>>,
    text: &[char],
    mut start: usize,
    mut end: usize,
) {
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
