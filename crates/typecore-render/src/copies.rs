//! What an element draws more than once. A shadow, a reflection and a glow are cast from the whole of
//! it: a build that shows or moves a part of the element leaves them as they stand, so the parts have no
//! key in what casts them ([`unkeyed`]). An element with effects of its own inside a group with effects is
//! drawn once for each, and a group keyed for playback (a paragraph, a word, a chart part) comes back
//! in both, where a list holds a key once ([`keyed_once`]).

use std::collections::BTreeMap;

use typecore_draw::{Group, Item, NodeKey};

use crate::error::RenderError;
use crate::renderer::{copy_key, is_part_key};

/// `items` drawn once more with no part of an element keyed: what stands whatever a build does with
/// the parts.
pub(crate) fn unkeyed(items: &[Item]) -> Vec<Item> {
    let mut items = items.to_vec();
    strip(&mut items);
    items
}

fn strip(items: &mut [Item]) {
    let bare = |group: &mut Group| {
        group.key = group.key.take().filter(|k| !is_part_key(k.as_str()));
        strip(&mut group.items);
    };
    for item in items {
        match item {
            Item::Group(group) => bare(group),
            Item::Warp(warp) => bare(warp.source_mut()),
            _ => {}
        }
    }
}

/// Gives the key of every part of an element in `items` to one group: of the groups of a key the one
/// drawn last keeps it, and those drawn before it are its copies, keyed [`copy_key`]. An element's own key is left as it is: it names one place of the source, and
/// a list that holds it twice is refused.
pub(crate) fn keyed_once(items: &mut [Item]) -> Result<(), RenderError> {
    walk(items, &mut BTreeMap::new())
}

/// `items` from the last drawn to the first; `seen` counts the groups met of each key.
fn walk(items: &mut [Item], seen: &mut BTreeMap<NodeKey, usize>) -> Result<(), RenderError> {
    for item in items.iter_mut().rev() {
        match item {
            Item::Group(group) => renamed(group, seen)?,
            Item::Warp(warp) => renamed(warp.source_mut(), seen)?,
            _ => {}
        }
    }
    Ok(())
}

fn renamed(group: &mut Group, seen: &mut BTreeMap<NodeKey, usize>) -> Result<(), RenderError> {
    if let Some(key) = group.key.as_ref().filter(|k| is_part_key(k.as_str())) {
        let met = seen.entry(key.clone()).or_default();
        *met += 1;
        if *met > 1 {
            group.key = Some(NodeKey::new(copy_key(key.as_str(), *met - 1))?);
        }
    }
    walk(&mut group.items, seen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::copied_key;

    fn group(key: &str, items: Vec<Item>) -> Item {
        let mut group = Group::new(items);
        group.key = Some(NodeKey::new(key).expect("a key"));
        Item::Group(group)
    }

    fn keys(items: &[Item]) -> Vec<String> {
        let mut out = Vec::new();
        for item in items {
            let Item::Group(group) = item else { continue };
            out.extend(group.key.iter().map(|k| k.as_str().to_owned()));
            out.extend(keys(&group.items));
        }
        out
    }

    #[test]
    fn the_last_group_of_a_key_keeps_it_and_each_before_it_is_a_copy() {
        let body = || group("s#p0", vec![group("s#p0w0", Vec::new())]);
        let mut items = vec![
            Item::Group(Group::new(vec![body()])),
            Item::Group(Group::new(vec![body()])),
            body(),
            group("s#p1", Vec::new()),
        ];
        keyed_once(&mut items).expect("keys");
        let keys = keys(&items);
        assert_eq!(
            keys,
            [
                "s#p0*2", "s#p0w0*2", "s#p0*1", "s#p0w0*1", "s#p0", "s#p0w0", "s#p1"
            ]
        );
        let copied: Vec<&str> = keys.iter().map(|k| copied_key(k)).collect();
        assert_eq!(
            copied,
            ["s#p0", "s#p0w0", "s#p0", "s#p0w0", "s#p0", "s#p0w0", "s#p1"]
        );
    }

    #[test]
    fn what_stands_still_keeps_the_keys_of_elements_and_none_of_their_parts() {
        let items = vec![
            group("s", vec![group("s#p0", vec![group("s#p0w0", Vec::new())])]),
            group("s#p1", vec![group("t", Vec::new())]),
        ];
        assert_eq!(keys(&unkeyed(&items)), ["s", "t"]);
        assert_eq!(keys(&items).len(), 5);
    }

    #[test]
    fn the_key_of_an_element_stays_where_it_stands_twice() {
        let mut items = vec![
            group("slides/a/0", Vec::new()),
            group("slides/a/0", Vec::new()),
        ];
        keyed_once(&mut items).expect("keys");
        assert_eq!(keys(&items), ["slides/a/0", "slides/a/0"]);
    }

    #[test]
    fn a_key_that_only_looks_like_a_copy_is_read_as_it_stands() {
        for key in ["slides/a*1/0", "s#p0*", "s#p0*x", "s#p0", "*1", ""] {
            assert_eq!(copied_key(key), key);
        }
    }
}
