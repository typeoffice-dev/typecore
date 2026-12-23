//! The items of an array or object literal written as another list of items: those that stay
//! kept as they were written, the separators between them with them.

use std::ops::Range;

use super::{Patch, indentation};

/// One item of a literal as it is to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListItem<'v> {
    /// The item now at this place, where it stands.
    Kept(usize),
    /// An item written as this code.
    New(&'v str),
}

/// The patches that make the items of a literal of `source` those of `becomes`: `items` are the
/// ranges of the ones written between its brackets, whose inside is `inside`, and the kept ones
/// come in the order they are written in. A new item takes the separator its neighbours have;
/// the inside of a literal left with nothing or given its first items is written whole, `pad`
/// between the brackets and the items (a space in an object, nothing in an array).
///
/// # Panics
///
/// When `becomes` keeps an item that is not there, or keeps them out of order.
pub fn items_written(
    file: &str,
    source: &str,
    inside: Range<usize>,
    items: &[Range<usize>],
    pad: &str,
    becomes: &[ListItem<'_>],
) -> Vec<Patch> {
    let kept: Vec<usize> = becomes
        .iter()
        .filter_map(|b| match b {
            ListItem::Kept(i) => Some(*i),
            ListItem::New(_) => None,
        })
        .collect();
    assert!(
        kept.windows(2).all(|w| w[0] < w[1]) && kept.last().is_none_or(|k| *k < items.len()),
        "items are kept in the order they are written in"
    );
    let mut out = Vec::new();
    // The new items before each kept one, and those after the last.
    let mut gaps: Vec<Vec<&str>> = vec![Vec::new()];
    for item in becomes {
        match item {
            ListItem::Kept(_) => gaps.push(Vec::new()),
            ListItem::New(code) => {
                if let Some(gap) = gaps.last_mut() {
                    gap.push(code.trim());
                }
            }
        }
    }
    if kept.is_empty() {
        let new = &gaps[0];
        let text = match (new.is_empty(), items.is_empty()) {
            (true, true) => return out,
            (true, false) => String::new(),
            (false, _) => format!("{pad}{}{pad}", new.join(", ")),
        };
        out.push(Patch::new(file, inside, text));
        return out;
    }
    for (gap, new) in gaps.iter().enumerate() {
        let before = gap.checked_sub(1).map(|k| kept[k]);
        let after = kept.get(gap).copied();
        let first = before.map_or(0, |b| b + 1);
        let end = after.unwrap_or(items.len());
        let gone = (first < end).then_some(first..end);
        let at = separator(source, items, before.unwrap_or(0));
        let written = |new: &[&str]| -> String {
            let indent = indentation(source, items[before.or(after).unwrap_or(0)].start);
            let each: Vec<String> = new.iter().map(|n| super::reindent(n, indent)).collect();
            each.join(&at)
        };
        match (gone, before, after, new.is_empty()) {
            (None, _, _, true) => {}
            (None, _, Some(q), false) => out.push(Patch::insert(
                file,
                items[q].start,
                format!("{}{at}", written(new)),
            )),
            (None, Some(p), None, false) => out.push(Patch::insert(
                file,
                items[p].end,
                format!("{at}{}", written(new)),
            )),
            (Some(gone), _, _, false) => out.push(Patch::new(
                file,
                items[gone.start].start..items[gone.end - 1].end,
                written(new),
            )),
            (Some(gone), _, Some(q), true) => {
                out.push(Patch::new(
                    file,
                    items[gone.start].start..items[q].start,
                    "",
                ));
            }
            (Some(gone), Some(p), None, true) => {
                out.push(Patch::new(file, items[p].end..items[gone.end - 1].end, ""));
            }
            // With an item kept, one stands before or after every gap.
            (_, None, None, _) => {}
        }
    }
    out
}

/// What separates the item at `index` from its neighbour, with no comment that stands there: the
/// text up to the next one, or for the last the text after the one before it.
fn separator(source: &str, items: &[Range<usize>], index: usize) -> String {
    let between = match (items.get(index), items.get(index + 1)) {
        (Some(item), Some(next)) => item.end..next.start,
        (Some(item), None) if index > 0 => items[index - 1].end..item.start,
        (Some(item), None) => {
            // The only item: one on a line of its own keeps new ones on lines of their own.
            let line = source[..item.start].rfind('\n').map_or(0, |i| i + 1);
            let own_line = source[line..item.start].trim().is_empty() && line > 0;
            return match own_line {
                true => format!(",\n{}", indentation(source, item.start)),
                false => ", ".into(),
            };
        }
        _ => return ", ".into(),
    };
    let text = &source[between.clone()];
    let plain =
        text.chars().all(|c| c == ',' || c.is_whitespace()) && text.matches(',').count() == 1;
    match (plain, text.contains('\n')) {
        (true, _) => text.to_string(),
        (false, true) => format!(",\n{}", indentation(source, between.end)),
        (false, false) => ", ".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::array_items;
    use crate::edit::support::apply;
    use ListItem::{Kept, New};

    fn written(source: &str, becomes: &[ListItem<'_>]) -> String {
        let start = source.find('[').unwrap();
        let end = source.rfind(']').unwrap();
        let items = array_items("a.ts", source, start).unwrap();
        let patches = items_written("a.ts", source, start + 1..end, &items, "", becomes);
        apply(source, &patches)
    }

    #[test]
    fn kept_items_stand_as_written_and_new_ones_take_the_separator() {
        let line = "x = [1, 2, 3];";
        assert_eq!(written(line, &[Kept(0), Kept(1), Kept(2)]), line);
        assert_eq!(
            written(
                line,
                &[
                    New("0"),
                    Kept(0),
                    New("a"),
                    New("b"),
                    Kept(1),
                    Kept(2),
                    New("4")
                ]
            ),
            "x = [0, 1, a, b, 2, 3, 4];"
        );
        assert_eq!(written(line, &[Kept(1)]), "x = [2];");
        assert_eq!(written(line, &[Kept(0)]), "x = [1];");
        assert_eq!(written(line, &[Kept(2)]), "x = [3];");
        assert_eq!(
            written(line, &[Kept(0), New("9"), Kept(2)]),
            "x = [1, 9, 3];"
        );
        assert_eq!(written(line, &[Kept(0), New("9")]), "x = [1, 9];");
        assert_eq!(written(line, &[]), "x = [];");
        assert_eq!(written(line, &[New("8"), New("9")]), "x = [8, 9];");
        assert_eq!(written("x = [];", &[New("8"), New("9")]), "x = [8, 9];");
        assert_eq!(written("x = [];", &[]), "x = [];");
    }

    #[test]
    fn items_on_lines_of_their_own_stay_so_and_comments_are_not_copied() {
        let lines = "x = [\n  [1, 2], // first\n  [3, 4],\n];";
        assert_eq!(
            written(lines, &[Kept(0), New("[5, 6]"), Kept(1)]),
            "x = [\n  [1, 2], // first\n  [5, 6],\n  [3, 4],\n];"
        );
        assert_eq!(
            written(lines, &[Kept(0), Kept(1), New("[5, 6]")]),
            "x = [\n  [1, 2], // first\n  [3, 4],\n  [5, 6],\n];"
        );
        assert_eq!(written(lines, &[Kept(1)]), "x = [\n  [3, 4],\n];");
        assert_eq!(written(lines, &[Kept(0)]), "x = [\n  [1, 2],\n];");
        let one = "x = [\n  [1, 2],\n];";
        assert_eq!(
            written(one, &[Kept(0), New("[3, 4]")]),
            "x = [\n  [1, 2],\n  [3, 4],\n];"
        );
        assert_eq!(
            written(one, &[New("[3, 4]"), Kept(0)]),
            "x = [\n  [3, 4],\n  [1, 2],\n];"
        );
    }
}
