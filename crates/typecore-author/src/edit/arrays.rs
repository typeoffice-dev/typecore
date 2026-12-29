//! Elements of an array literal added, removed and reordered, each separator kept as it was
//! written.

use std::collections::BTreeSet;
use std::ops::Range;

use oxc::ast::AstKind;
use oxc::ast::ast::ArrayExpressionElement;
use oxc::span::GetSpan;

use super::{EditError, Patch, fail, indentation, parsed, reindent};

/// The elements of the array literal of `source` starting at `start`, by their ranges. An
/// array with a hole (`[a, , b]`) answers an error: its elements have no place to keep.
pub fn array_items(path: &str, source: &str, start: usize) -> Result<Vec<Range<usize>>, EditError> {
    let found = parsed(path, source, |_, semantic| {
        semantic.nodes().iter().find_map(|n| match n.kind() {
            AstKind::ArrayExpression(a) if a.span.start as usize == start => Some(
                a.elements
                    .iter()
                    .map(|e| match e {
                        ArrayExpressionElement::Elision(_) => None,
                        e => Some(e.span().start as usize..e.span().end as usize),
                    })
                    .collect::<Option<Vec<_>>>(),
            ),
            _ => None,
        })
    })?;
    match found {
        Some(Some(items)) => Ok(items),
        Some(None) => fail(format!("{path}: the array at byte {start} has a hole")),
        None => fail(format!("{path}: no array literal starts at byte {start}")),
    }
}

/// What separates the element at `index` from its neighbour: the text up to the next
/// element, or for the last the text after the one before it.
fn separator<'s>(source: &'s str, items: &[Range<usize>], index: usize) -> &'s str {
    if let Some(next) = items.get(index + 1) {
        &source[items[index].end..next.start]
    } else if index > 0 {
        &source[items[index - 1].end..items[index].start]
    } else {
        ", "
    }
}

/// Puts `value` (a TSX expression) at `index` of the array literal starting at `start`, or,
/// with no value, a copy of the element at `index` right after it.
pub fn array_add(
    path: &str,
    source: &str,
    start: usize,
    index: usize,
    value: Option<&str>,
) -> Result<Patch, EditError> {
    let items = array_items(path, source, start)?;
    let n = items.len();
    match value {
        None => {
            let Some(item) = items.get(index) else {
                return fail(format!(
                    "{path}: the array at byte {start} has {n} elements, so none at {index} to copy"
                ));
            };
            let text = &source[item.clone()];
            Ok(Patch::insert(
                path,
                item.end,
                format!("{}{text}", separator(source, &items, index)),
            ))
        }
        Some(value) => {
            if index > n {
                return fail(format!(
                    "{path}: the array at byte {start} has {n} elements, so there is no place {index}"
                ));
            }
            Ok(put(path, source, &items, index, value)
                .unwrap_or_else(|| Patch::insert(path, start + 1, value.trim())))
        }
    }
}

/// Puts `text` at `index` of the parts of a literal that stand at `items`, with the separator
/// its neighbour has; none where there is no part to stand beside.
pub(super) fn put(
    path: &str,
    source: &str,
    items: &[Range<usize>],
    index: usize,
    text: &str,
) -> Option<Patch> {
    let last = items.len().checked_sub(1)?;
    let at = index.min(last);
    let text = reindent(text.trim(), indentation(source, items[at].start));
    let sep = separator(source, items, at);
    Some(if index <= last {
        Patch::insert(path, items[index].start, format!("{text}{sep}"))
    } else {
        Patch::insert(path, items[last].end, format!("{sep}{text}"))
    })
}

/// The bytes the part at `index` of a literal that opens at `start` and closes with `close`
/// takes with one separator: the one that follows it, or the one before it for the last. The
/// brackets around an only part close on nothing.
pub(super) fn cut(
    source: &str,
    start: usize,
    close: char,
    items: &[Range<usize>],
    index: usize,
) -> Option<Range<usize>> {
    let item = items.get(index)?;
    Some(if let Some(next) = items.get(index + 1) {
        item.start..next.start
    } else if index > 0 {
        items[index - 1].end..item.end
    } else {
        let end = source[item.end..]
            .find(close)
            .map_or(item.end, |i| item.end + i);
        start + 1..end
    })
}

/// Takes the element at `index` out of the array literal starting at `start`, with the
/// separator that follows it (the one before it for the last element).
pub fn array_remove(
    path: &str,
    source: &str,
    start: usize,
    index: usize,
) -> Result<Patch, EditError> {
    let items = array_items(path, source, start)?;
    let n = items.len();
    cut(source, start, ']', &items, index).map_or_else(
        || {
            fail(format!(
                "{path}: the array at byte {start} has {n} elements, so none at {index}"
            ))
        },
        |range| Ok(Patch::new(path, range, "")),
    )
}

/// Takes the elements at `indexes` out of the array literal starting at `start`, each with one
/// separator as [`array_remove`] takes one out: the patches of neighbours touch and do not
/// overlap.
pub fn array_remove_all(
    path: &str,
    source: &str,
    start: usize,
    indexes: &BTreeSet<usize>,
) -> Result<Vec<Patch>, EditError> {
    let items = array_items(path, source, start)?;
    let n = items.len();
    if let Some(none) = indexes.iter().find(|&&index| index >= n) {
        return fail(format!(
            "{path}: the array at byte {start} has {n} elements, so none at {none}"
        ));
    }
    // Those that close the array go with the separator before them.
    let kept = |i: &usize| !indexes.contains(i);
    let tail = (0..n).rev().find(kept).map_or(0, |last| last + 1);
    let mut cuts: Vec<Range<usize>> = indexes
        .range(..tail)
        .map(|&i| items[i].start..items[i + 1].start)
        .collect();
    if tail < n {
        let last = items[n - 1].end;
        cuts.push(match tail.checked_sub(1) {
            Some(before) => items[before].end..last,
            None => start + 1..source[last..].find(']').map_or(last, |i| last + i),
        });
    }
    Ok(cuts
        .into_iter()
        .map(|range| Patch::new(path, range, ""))
        .collect())
}

/// Moves the element at `from` of the array literal starting at `start` to `to`, its index
/// once moved, as [`array_reorder`] writes the new order.
pub fn array_move(
    path: &str,
    source: &str,
    start: usize,
    from: usize,
    to: usize,
) -> Result<Vec<Patch>, EditError> {
    let items = array_items(path, source, start)?;
    let n = items.len();
    if from >= n || to >= n {
        return fail(format!(
            "{path}: the array at byte {start} has {n} elements, so no move from {from} to {to}"
        ));
    }
    let mut order: Vec<usize> = (0..n).collect();
    let moved = order.remove(from);
    order.insert(to, moved);
    Ok(reordered(path, source, &items, &order))
}

/// Writes the elements of the array literal starting at `start` in `order`, the element now at
/// `order[i]` at place `i`. Each element whose place changes is written into the place, so
/// separators, line breaks and comments between elements stay where they were.
pub fn array_reorder(
    path: &str,
    source: &str,
    start: usize,
    order: &[usize],
) -> Result<Vec<Patch>, EditError> {
    let items = array_items(path, source, start)?;
    let mut sorted = order.to_vec();
    sorted.sort_unstable();
    if !sorted.iter().copied().eq(0..items.len()) {
        return fail(format!(
            "{path}: {order:?} is no order of the {} elements of the array at byte {start}",
            items.len()
        ));
    }
    Ok(reordered(path, source, &items, order))
}

/// The patches that write each of `items` whose place `order` changes into its new place.
fn reordered(path: &str, source: &str, items: &[Range<usize>], order: &[usize]) -> Vec<Patch> {
    order
        .iter()
        .enumerate()
        .filter(|(place, item)| place != *item)
        .map(|(place, item)| {
            let text = reindent(
                &super::lifted(source, &items[*item]),
                indentation(source, items[place].start),
            );
            Patch::new(path, items[place].clone(), text)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::support::apply;

    const LINES: &str =
        "const items = [\n  { label: \"a\" },\n  { label: \"b\" },\n  { label: \"c\" },\n];\n";
    const INLINE: &str = "const xs = [1, 2, 3];";

    fn at(s: &str) -> usize {
        s.find('[').unwrap()
    }

    #[test]
    fn an_added_element_copies_its_neighbours_separator() {
        let copy = apply(
            LINES,
            &[array_add("a.ts", LINES, at(LINES), 1, None).unwrap()],
        );
        assert_eq!(
            copy,
            "const items = [\n  { label: \"a\" },\n  { label: \"b\" },\n  { label: \"b\" },\n  { label: \"c\" },\n];\n"
        );
        let last = apply(
            LINES,
            &[array_add("a.ts", LINES, at(LINES), 2, None).unwrap()],
        );
        assert!(
            last.ends_with("  { label: \"c\" },\n  { label: \"c\" },\n];\n"),
            "{last}"
        );
        let put = apply(
            LINES,
            &[array_add("a.ts", LINES, at(LINES), 3, Some("{ label: \"d\" }")).unwrap()],
        );
        assert!(
            put.ends_with("  { label: \"c\" },\n  { label: \"d\" },\n];\n"),
            "{put}"
        );
        let first = apply(
            INLINE,
            &[array_add("a.ts", INLINE, at(INLINE), 0, Some("0")).unwrap()],
        );
        assert_eq!(first, "const xs = [0, 1, 2, 3];");
        let empty = "const xs = [];";
        assert_eq!(
            apply(
                empty,
                &[array_add("a.ts", empty, at(empty), 0, Some("1")).unwrap()]
            ),
            "const xs = [1];"
        );
        assert!(array_add("a.ts", INLINE, at(INLINE), 5, Some("9")).is_err());
        assert!(array_add("a.ts", INLINE, at(INLINE), 3, None).is_err());
    }

    #[test]
    fn a_removed_element_takes_one_separator() {
        let remove = |s: &str, i| apply(s, &[array_remove("a.ts", s, at(s), i).unwrap()]);
        assert_eq!(remove(INLINE, 0), "const xs = [2, 3];");
        assert_eq!(remove(INLINE, 1), "const xs = [1, 3];");
        assert_eq!(remove(INLINE, 2), "const xs = [1, 2];");
        assert_eq!(
            remove(LINES, 2),
            "const items = [\n  { label: \"a\" },\n  { label: \"b\" },\n];\n"
        );
        assert_eq!(remove("x = [\n  1,\n];", 0), "x = [];");
    }

    #[test]
    fn removed_elements_take_one_separator_each() {
        let remove = |s: &str, indexes: &[usize]| {
            let indexes = indexes.iter().copied().collect();
            array_remove_all("a.ts", s, at(s), &indexes).map(|patches| apply(s, &patches))
        };
        for s in [INLINE, LINES] {
            assert_eq!(remove(s, &[]).unwrap(), s);
            for one in 0..3 {
                let alone = apply(s, &[array_remove("a.ts", s, at(s), one).unwrap()]);
                assert_eq!(remove(s, &[one]).unwrap(), alone);
            }
        }
        assert_eq!(remove(INLINE, &[0, 1]).unwrap(), "const xs = [3];");
        assert_eq!(remove(INLINE, &[1, 2]).unwrap(), "const xs = [1];");
        assert_eq!(remove(INLINE, &[0, 2]).unwrap(), "const xs = [2];");
        assert_eq!(remove(INLINE, &[0, 1, 2]).unwrap(), "const xs = [];");
        assert_eq!(
            remove(LINES, &[0, 2]).unwrap(),
            "const items = [\n  { label: \"b\" },\n];\n"
        );
        assert_eq!(
            remove(LINES, &[1, 2]).unwrap(),
            "const items = [\n  { label: \"a\" },\n];\n"
        );
        assert_eq!(remove(LINES, &[0, 1, 2]).unwrap(), "const items = [];\n");
        assert!(remove(INLINE, &[0, 3]).is_err());
    }

    #[test]
    fn a_moved_element_leaves_the_separators_in_place() {
        let moved = |s: &str, f, t| apply(s, &array_move("a.ts", s, at(s), f, t).unwrap());
        assert_eq!(moved(INLINE, 0, 2), "const xs = [2, 3, 1];");
        assert_eq!(moved(INLINE, 2, 0), "const xs = [3, 1, 2];");
        assert_eq!(
            moved(LINES, 2, 0),
            "const items = [\n  { label: \"c\" },\n  { label: \"a\" },\n  { label: \"b\" },\n];\n"
        );
        assert!(array_move("a.ts", INLINE, at(INLINE), 0, 3).is_err());
        assert!(array_items("a.ts", "x = [1, , 2];", 4).is_err());
    }

    #[test]
    fn elements_take_the_order_given() {
        let put = |s: &str, order: &[usize]| array_reorder("a.ts", s, at(s), order);
        assert_eq!(
            apply(INLINE, &put(INLINE, &[2, 0, 1]).unwrap()),
            "const xs = [3, 1, 2];"
        );
        assert_eq!(
            apply(LINES, &put(LINES, &[1, 0, 2]).unwrap()),
            "const items = [\n  { label: \"b\" },\n  { label: \"a\" },\n  { label: \"c\" },\n];\n"
        );
        // An element that keeps its place is not written.
        assert_eq!(put(LINES, &[1, 0, 2]).unwrap().len(), 2);
        assert!(put(INLINE, &[0, 1, 2]).unwrap().is_empty());
        // Every element once.
        for order in [&[0, 1][..], &[0, 1, 1], &[0, 1, 3], &[0, 1, 2, 3]] {
            assert!(put(INLINE, order).is_err(), "{order:?}");
        }
    }
}
