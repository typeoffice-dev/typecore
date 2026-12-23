//! Entries of an object literal put in and taken out, each separator kept as it was written.

use std::ops::Range;

use oxc::ast::AstKind;
use oxc::ast::ast::ObjectPropertyKind;
use oxc::span::GetSpan;

use super::arrays::{cut, put};
use super::{EditError, Patch, fail, is_identifier, js_string, parsed};

/// One entry of an object literal: a key with its value, a name standing for both, or a spread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectEntry {
    /// The key, written as a name, a string or a number; none for a computed key and a spread.
    pub key: Option<String>,
    /// The whole entry.
    pub range: Range<usize>,
}

/// The entries of the object literal of `source` starting at `start`, in the order written.
///
/// # Errors
///
/// A module that does not parse, and a `start` at which no object literal starts.
pub fn object_entries(
    path: &str,
    source: &str,
    start: usize,
) -> Result<Vec<ObjectEntry>, EditError> {
    parsed(path, source, |_, semantic| {
        semantic.nodes().iter().find_map(|n| match n.kind() {
            AstKind::ObjectExpression(o) if o.span.start as usize == start => Some(
                o.properties
                    .iter()
                    .map(|p| ObjectEntry {
                        key: match p {
                            ObjectPropertyKind::ObjectProperty(p) if !p.computed => {
                                p.key.static_name().map(|k| k.to_string())
                            }
                            _ => None,
                        },
                        range: p.span().start as usize..p.span().end as usize,
                    })
                    .collect(),
            ),
            _ => None,
        })
    })?
    .map_or_else(
        || fail(format!("{path}: no object literal starts at byte {start}")),
        Ok,
    )
}

fn ranges(entries: &[ObjectEntry]) -> Vec<Range<usize>> {
    entries.iter().map(|e| e.range.clone()).collect()
}

/// Puts the entry that gives `key` the TSX expression `value` at `index` of the entries of the
/// object literal starting at `start`.
///
/// # Errors
///
/// What [`object_entries`] refuses, an index past the entries, and a key the object has.
pub fn object_put(
    path: &str,
    source: &str,
    start: usize,
    index: usize,
    key: &str,
    value: &str,
) -> Result<Patch, EditError> {
    let entries = object_entries(path, source, start)?;
    let n = entries.len();
    if index > n {
        return fail(format!(
            "{path}: the object at byte {start} has {n} entries, so there is no place {index}"
        ));
    }
    if entries.iter().any(|e| e.key.as_deref() == Some(key)) {
        return fail(format!("{path}: the object at byte {start} has {key}"));
    }
    let name = if is_identifier(key) {
        key.to_string()
    } else {
        js_string(key)
    };
    let entry = format!("{name}: {}", value.trim());
    Ok(put(path, source, &ranges(&entries), index, &entry)
        .unwrap_or_else(|| Patch::insert(path, start + 1, format!(" {entry} "))))
}

/// Takes the entry `key` out of the object literal starting at `start`, with the separator that
/// follows it (the one before it for the last entry).
///
/// # Errors
///
/// What [`object_entries`] refuses, and a key the object does not write.
pub fn object_remove(
    path: &str,
    source: &str,
    start: usize,
    key: &str,
) -> Result<Patch, EditError> {
    let entries = object_entries(path, source, start)?;
    entries
        .iter()
        .position(|e| e.key.as_deref() == Some(key))
        .and_then(|index| cut(source, start, '}', &ranges(&entries), index))
        .map_or_else(
            || fail(format!("{path}: the object at byte {start} has no {key}")),
            |range| Ok(Patch::new(path, range, "")),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::support::apply;

    const INLINE: &str = "const box = { x: 1, \"y-at\": 2, z };";
    const LINES: &str = "const box = {\n  x: 1,\n  y: { at: 2 },\n};\n";

    fn at(s: &str) -> usize {
        s.find('{').unwrap()
    }

    #[test]
    fn an_entry_is_put_at_its_place_with_its_neighbours_separator() {
        let put = |s: &str, index, key, value| {
            apply(
                s,
                &[object_put("a.ts", s, at(s), index, key, value).unwrap()],
            )
        };
        assert_eq!(
            put(INLINE, 1, "w", "0"),
            "const box = { x: 1, w: 0, \"y-at\": 2, z };"
        );
        assert_eq!(
            put(INLINE, 3, "line-end", "\"a\""),
            "const box = { x: 1, \"y-at\": 2, z, \"line-end\": \"a\" };"
        );
        assert_eq!(
            put(LINES, 2, "z", "3"),
            "const box = {\n  x: 1,\n  y: { at: 2 },\n  z: 3,\n};\n"
        );
        assert_eq!(put("const box = {};", 0, "x", "1"), "const box = { x: 1 };");
        assert!(object_put("a.ts", INLINE, at(INLINE), 4, "w", "0").is_err());
        assert!(object_put("a.ts", INLINE, at(INLINE), 0, "x", "0").is_err());
    }

    #[test]
    fn an_entry_taken_out_takes_one_separator() {
        let remove = |s: &str, key| apply(s, &[object_remove("a.ts", s, at(s), key).unwrap()]);
        assert_eq!(remove(INLINE, "x"), "const box = { \"y-at\": 2, z };");
        assert_eq!(remove(INLINE, "y-at"), "const box = { x: 1, z };");
        assert_eq!(remove(INLINE, "z"), "const box = { x: 1, \"y-at\": 2 };");
        assert_eq!(remove(LINES, "y"), "const box = {\n  x: 1,\n};\n");
        assert_eq!(remove("const box = { x: 1 };", "x"), "const box = {};");
        assert!(object_remove("a.ts", INLINE, at(INLINE), "w").is_err());
        assert!(object_entries("a.ts", INLINE, 0).is_err());
    }
}
