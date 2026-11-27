//! The source edits that give the keyless elements of a provenance key's path a `key`, so the
//! key stops depending on the order of their siblings.

use std::collections::BTreeSet;

use typecore_registry::{KeyFacts, KeyRules, SourceEdit, StepName, wanted_key};

use super::{ProvenanceKey, element_steps, resolve_element, siblings, text_units};
use crate::find::{Literal, Value};
use crate::index::StructureIndex;
use crate::position;

/// The literal string a prop or an object entry under it is written as.
fn literal_string(value: Option<&Value>) -> Option<&str> {
    match value? {
        Value::Literal(l) => match &l.value {
            Literal::String(s) => Some(s),
            _ => None,
        },
        _ => None,
    }
}

/// The edits that give every keyless element on `key`'s path in the module `module` (its
/// source `source`, its index `index`) a `key`, chosen as an import chooses one
/// (`docs/design/import-restructuring.md`, 「키」): the placeholder kind, the first words of its
/// text, its name unless `rules` names a generator's, its component and place among its
/// siblings; unique among its siblings. None when the key finds no element now; empty when
/// every element on the path has a key.
pub fn ensure_keys(
    module: &str,
    source: &str,
    index: &StructureIndex,
    key: &ProvenanceKey,
    rules: &KeyRules,
) -> Option<Vec<SourceEdit>> {
    let target = resolve_element(index, key)?;
    let mut chain = vec![target];
    while let Some(parent) = index.elements[*chain.last()?].parent {
        chain.push(parent);
    }
    let units = text_units(module, index, source);
    let mut edits = Vec::new();
    for &element in chain.iter().rev() {
        if element_steps(index, element)
            .and_then(|(_, steps)| steps.last().cloned())
            .is_some_and(|s| matches!(s.name, StepName::Key(_)))
        {
            continue;
        }
        let e = &index.elements[element];
        let placeholder = e
            .ranges
            .attribute("placeholder")
            .and_then(|a| match &a.value {
                Some(Value::Object { entries, .. }) => Some((
                    entries
                        .iter()
                        .rev()
                        .find(|(k, _)| k == "type")
                        .and_then(|(_, v)| literal_string(Some(v)))
                        .unwrap_or("obj"),
                    entries
                        .iter()
                        .rev()
                        .find(|(k, _)| k == "idx")
                        .map(|(_, v)| source[v.range()].trim())
                        .unwrap_or("0"),
                )),
                _ => None,
            });
        let text: String = units
            .iter()
            .filter(|u| {
                let r = &index.elements[u.element].ranges.range;
                e.ranges.range.start <= r.start && r.end <= e.ranges.range.end
            })
            .map(|u| plain(&u.text))
            .next()
            .unwrap_or_default();
        let name = e
            .ranges
            .attribute("name")
            .and_then(|a| literal_string(a.value.as_ref()));
        let others = siblings(index, element);
        let same_tag = |o: &usize| index.elements[*o].ranges.name == e.ranges.name;
        let ordinal = others
            .iter()
            .filter(|o| same_tag(o))
            .position(|o| *o == element)
            .map_or(1, |i| i + 1);
        let shared_kind = placeholder.is_some_and(|(kind, _)| {
            others.iter().filter(|o| **o != element).any(|o| {
                index.elements[*o]
                    .ranges
                    .attribute("placeholder")
                    .is_some_and(|a| match &a.value {
                        Some(Value::Object { entries, .. }) => entries
                            .iter()
                            .any(|(k, v)| k == "type" && literal_string(Some(v)) == Some(kind)),
                        _ => false,
                    })
            })
        });
        let wanted = wanted_key(
            rules,
            &KeyFacts {
                placeholder,
                text: &text,
                name,
            },
            &e.ranges.name,
            ordinal,
            shared_kind,
        );
        let taken: BTreeSet<String> = others
            .iter()
            .filter(|o| **o != element)
            .filter_map(|o| {
                literal_string(
                    index.elements[*o]
                        .ranges
                        .attribute("key")
                        .and_then(|a| a.value.as_ref()),
                )
                .map(str::to_string)
            })
            .collect();
        let mut chosen = wanted.clone();
        let mut n = 2;
        while taken.contains(&chosen) {
            chosen = format!("{wanted}-{n}");
            n += 1;
        }
        let at = e.ranges.name_range.end;
        let (line, column) = position(source, at);
        edits.push(SourceEdit {
            file: module.to_string(),
            line,
            column,
            end_line: line,
            end_column: column,
            // A slug holds letters, digits and `-` alone, which an attribute string takes.
            text: format!(" key=\"{chosen}\""),
            create: false,
            delete: false,
        });
    }
    Some(edits)
}

/// A unit's text without its run markers and expressions, as a key's slug reads it.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    let mut in_marker = false;
    for c in text.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '<' if depth == 0 => in_marker = true,
            '>' if in_marker => in_marker = false,
            c if depth == 0 && !in_marker => out.push(c),
            _ => {}
        }
    }
    out
}
