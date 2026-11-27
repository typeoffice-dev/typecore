//! A `key` given to an element written without one, so a reference that names elements by key
//! (an `Animate` effect's `target`) can name it. The key is chosen as an import chooses one
//! ([`ensure_keys`]: placeholder kind, the first words of its text, its name, its component
//! and place) and is unique in the module, which `key-duplicate` asks of a part.

use std::collections::BTreeSet;

use typecore_registry::{KeyRules, Source};

use super::{EditError, Patch, fail};
use crate::find::{Literal, Value, offset};
use crate::index::index;
use crate::keys::{ProvenanceKey, ValuePath, element_steps, ensure_keys};
use crate::library::Product;

/// What giving an element a key came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementKey {
    /// The element's key, the one it had or the one the patches give.
    pub key: String,
    /// The patch that writes the key; none when the element already has it.
    pub patch: Option<Patch>,
}

/// The key of the element of `source` (the module at document path `path`) that starts at `at`, and
/// the patch that gives it one when it has none. A key the element computes is refused: it is
/// not written there. An element no top-level declaration holds, or one given as a prop value,
/// has no path a key can name and is refused.
pub fn ensure_element_key(
    path: &str,
    source: &str,
    at: &Source,
    rules: &KeyRules,
    product: Product,
) -> Result<ElementKey, EditError> {
    let index = index(path, source, product).map_err(|d| {
        EditError(
            d.first()
                .map_or_else(|| format!("{path} does not parse"), ToString::to_string),
        )
    })?;
    let Some(start) = offset(source, at.line, at.column) else {
        return fail(format!("{at}: no element starts here"));
    };
    let Some(element) = index.element_starting_at(start) else {
        return fail(format!("{at}: no element starts here"));
    };
    let ranges = &index.elements[element].ranges;
    match ranges.attribute("key").and_then(|a| a.value.as_ref()) {
        Some(Value::Literal(l)) => {
            if let Literal::String(s) = &l.value {
                return Ok(ElementKey {
                    key: s.clone(),
                    patch: None,
                });
            }
            return fail(format!("{at}: the key is not a string"));
        }
        Some(_) => {
            return fail(format!(
                "{at}: the key is computed, not written on the element"
            ));
        }
        None => {}
    }
    let Some((declaration, steps)) = element_steps(&index, element) else {
        return fail(format!("{at}: the element has no path a key can name"));
    };
    let key = ProvenanceKey {
        module: path.to_string(),
        declaration,
        steps,
        value: ValuePath::Path(Vec::new()),
    };
    let Some(edits) = ensure_keys(path, source, &index, &key, rules) else {
        return fail(format!("{at}: no element starts here"));
    };
    let name_end = ranges.name_range.end;
    let Some(edit) = edits
        .into_iter()
        .find(|e| offset(source, e.line, e.column).is_some_and(|o| o == name_end))
    else {
        return fail(format!("{at}: the element has no key to give"));
    };
    let wanted = edit
        .text
        .trim()
        .strip_prefix("key=\"")
        .and_then(|t| t.strip_suffix('"'))
        .map(str::to_string);
    let Some(wanted) = wanted else {
        return fail(format!("{at}: unexpected key edit {:?}", edit.text));
    };
    // `ensure_keys` keeps a key unique among the element's siblings; a part wants it unique in
    // the part.
    let taken: BTreeSet<String> = index
        .elements
        .iter()
        .filter_map(
            |e| match e.ranges.attribute("key").and_then(|a| a.value.as_ref()) {
                Some(Value::Literal(l)) => match &l.value {
                    Literal::String(s) => Some(s.clone()),
                    _ => None,
                },
                _ => None,
            },
        )
        .collect();
    let mut chosen = wanted.clone();
    let mut n = 2;
    while taken.contains(&chosen) {
        chosen = format!("{wanted}-{n}");
        n += 1;
    }
    Ok(ElementKey {
        patch: Some(Patch::insert(path, name_end, format!(" key=\"{chosen}\""))),
        key: chosen,
    })
}
