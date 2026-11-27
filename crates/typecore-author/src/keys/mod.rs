//! Provenance keys (`docs/design/deck-inputs.md`, 「출처 키」): a text that names one literal of
//! a module without its byte position, so a document variant's value or a translation still
//! finds its literal after edits elsewhere in the source.
//!
//! A key is `<module path>#<structure path>@<value path>`. The structure path starts at a
//! top-level declaration (`default` for the default export, the declared name otherwise) and
//! names each JSX element on the way down by its tag and its literal `key`, or its index among
//! its parent's element children (from 0, text not counted) when it has none, as a diagnostic's
//! element path does. The value path is a prop name with the object keys and array indexes
//! below it (`frame.x`, `items[2].label`), the path inside a binding's value, or `$text`, the
//! text of one paragraph ([`TextUnit`]).

mod ensure;
mod text;

use std::error::Error;
use std::fmt;
use std::ops::Range;
use std::str::FromStr;

use typecore_registry::{PathStep, StepName};

use crate::find::{Literal, Value};
use crate::index::StructureIndex;

pub use ensure::ensure_keys;
pub use text::{
    TextUnit, Translated, TranslationError, TranslationPart, clean_jsx_text, parse_translation,
    text_units, translate_unit,
};

/// The value path of a paragraph's text, a translation unit.
pub const TEXT: &str = "$text";

/// A provenance key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProvenanceKey {
    /// The module's deck-relative path.
    pub module: String,
    /// The top-level declaration the structure path starts at.
    pub declaration: String,
    /// The JSX elements from the declaration down to the one the value is written on; none
    /// for a value inside a binding's own value.
    pub steps: Vec<PathStep>,
    pub value: ValuePath,
}

/// What a key names on its element or binding.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValuePath {
    /// The paragraph's text ([`TEXT`]).
    Text,
    /// A prop and the keys and indexes below it, or a path inside a binding's value; empty
    /// for the binding's whole value.
    Path(Vec<ValueStep>),
}

/// One step of a value path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValueStep {
    Name(String),
    Index(usize),
}

impl ValuePath {
    /// The first step's name: the prop a value on an element is written in.
    pub fn prop(&self) -> Option<&str> {
        match self {
            ValuePath::Path(steps) => match steps.first() {
                Some(ValueStep::Name(n)) => Some(n),
                _ => None,
            },
            ValuePath::Text => None,
        }
    }
}

impl fmt::Display for ValuePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValuePath::Text => f.write_str(TEXT),
            ValuePath::Path(steps) => {
                for (i, step) in steps.iter().enumerate() {
                    match step {
                        ValueStep::Name(n) if i == 0 => f.write_str(n)?,
                        ValueStep::Name(n) if is_name(n) => write!(f, ".{n}")?,
                        ValueStep::Name(n) => write!(f, "[{n:?}]")?,
                        ValueStep::Index(i) => write!(f, "[{i}]")?,
                    }
                }
                Ok(())
            }
        }
    }
}

impl fmt::Display for ProvenanceKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{}", self.module, self.declaration)?;
        for step in &self.steps {
            write!(f, "/{step}")?;
        }
        write!(f, "@{}", self.value)
    }
}

/// Whether `name` is written after a `.` in a value path: an identifier.
fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// Why a text is not a provenance key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyError(pub String);

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Error for KeyError {}

impl FromStr for ProvenanceKey {
    type Err = KeyError;

    fn from_str(text: &str) -> Result<Self, KeyError> {
        let error = |why: &str| KeyError(format!("{text:?} is not a provenance key: {why}"));
        let (module, rest) = text
            .split_once('#')
            .ok_or_else(|| error("it has no `#` after the module path"))?;
        if module.is_empty() {
            return Err(error("the module path is empty"));
        }
        let mut reader = Reader { rest };
        let declaration = reader.until(&['/', '@']);
        if declaration.is_empty() {
            return Err(error("the structure path has no declaration"));
        }
        let mut steps = Vec::new();
        while reader.eat('/') {
            let tag = reader.until(&['[']);
            if tag.is_empty() || !reader.eat('[') {
                return Err(error("an element step is `Tag[\"key\"]` or `Tag[n]`"));
            }
            let name = if reader.rest.starts_with('"') {
                StepName::Key(reader.quoted().ok_or_else(|| error("an unclosed key"))?)
            } else {
                let digits = reader.until(&[']']);
                StepName::Index(
                    digits
                        .parse()
                        .map_err(|_| error("an element index is a number"))?,
                )
            };
            if !reader.eat(']') {
                return Err(error("an element step ends in `]`"));
            }
            steps.push(PathStep {
                component: tag.to_string(),
                name,
            });
        }
        if !reader.eat('@') {
            return Err(error("the structure path ends in `@` and a value path"));
        }
        let value = if reader.rest == TEXT {
            ValuePath::Text
        } else {
            ValuePath::Path(value_steps(reader.rest).ok_or_else(|| error("a bad value path"))?)
        };
        Ok(ProvenanceKey {
            module: module.to_string(),
            declaration: declaration.to_string(),
            steps,
            value,
        })
    }
}

/// The steps of a value path written as `name`, `.name`, `[n]` and `["name"]`.
fn value_steps(text: &str) -> Option<Vec<ValueStep>> {
    let mut reader = Reader { rest: text };
    let mut steps = Vec::new();
    while !reader.rest.is_empty() {
        if reader.eat('[') {
            if reader.rest.starts_with('"') {
                steps.push(ValueStep::Name(reader.quoted()?));
            } else {
                steps.push(ValueStep::Index(reader.until(&[']']).parse().ok()?));
            }
            if !reader.eat(']') {
                return None;
            }
        } else {
            if !steps.is_empty() && !reader.eat('.') {
                return None;
            }
            let name = reader.until(&['.', '[']);
            if name.is_empty() {
                return None;
            }
            steps.push(ValueStep::Name(name.to_string()));
        }
    }
    Some(steps)
}

struct Reader<'t> {
    rest: &'t str,
}

impl<'t> Reader<'t> {
    fn until(&mut self, ends: &[char]) -> &'t str {
        let at = self.rest.find(ends).unwrap_or(self.rest.len());
        let (head, tail) = self.rest.split_at(at);
        self.rest = tail;
        head
    }

    fn eat(&mut self, c: char) -> bool {
        match self.rest.strip_prefix(c) {
            Some(tail) => {
                self.rest = tail;
                true
            }
            None => false,
        }
    }

    /// A string in double quotes with Rust's escapes, as an element path writes a key.
    fn quoted(&mut self) -> Option<String> {
        let mut chars = self.rest.char_indices();
        chars.next().filter(|(_, c)| *c == '"')?;
        let mut out = String::new();
        while let Some((i, c)) = chars.next() {
            match c {
                '"' => {
                    self.rest = &self.rest[i + 1..];
                    return Some(out);
                }
                '\\' => match chars.next()?.1 {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '0' => out.push('\0'),
                    'u' => {
                        chars.next().filter(|(_, c)| *c == '{')?;
                        let mut hex = String::new();
                        for (_, c) in chars.by_ref() {
                            if c == '}' {
                                break;
                            }
                            hex.push(c);
                        }
                        out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                    }
                    other => out.push(other),
                },
                c => out.push(c),
            }
        }
        None
    }
}

/// The step an element of `index` takes among its siblings: its literal `key`, else its index
/// among the element children of its parent, or among the top-level elements of its
/// declaration for one no element holds.
fn step(index: &StructureIndex, element: usize) -> PathStep {
    let e = &index.elements[element];
    let key = e.ranges.attribute("key").and_then(|a| match &a.value {
        Some(Value::Literal(l)) => match &l.value {
            Literal::String(s) => Some(s.clone()),
            _ => None,
        },
        _ => None,
    });
    let siblings = siblings(index, element);
    let at = siblings.iter().position(|s| *s == element).unwrap_or(0);
    PathStep::new(e.ranges.name.clone(), key, at)
}

/// The elements standing beside `element` (itself included), in source order.
pub(crate) fn siblings(index: &StructureIndex, element: usize) -> Vec<usize> {
    let e = &index.elements[element];
    match e.parent {
        Some(p) => children_of(index, p),
        None => {
            let declaration = declaration_of(index, e.ranges.range.start);
            index
                .elements
                .iter()
                .enumerate()
                .filter(|(_, o)| {
                    o.parent.is_none()
                        && !o.in_prop
                        && declaration_of(index, o.ranges.range.start) == declaration
                })
                .map(|(i, _)| i)
                .collect()
        }
    }
}

/// The element children of `parent`, in source order.
pub(crate) fn children_of(index: &StructureIndex, parent: usize) -> Vec<usize> {
    index
        .elements
        .iter()
        .enumerate()
        .filter(|(_, e)| e.parent == Some(parent) && !e.in_prop)
        .map(|(i, _)| i)
        .collect()
}

/// The top-level declaration holding `offset`.
fn declaration_of(index: &StructureIndex, offset: usize) -> Option<usize> {
    index
        .declarations
        .iter()
        .position(|d| d.range.start <= offset && offset < d.range.end)
}

/// The declaration and the steps down to `element`; none for an element given as a prop
/// value or held by one, and for one outside every top-level declaration.
pub fn element_steps(index: &StructureIndex, element: usize) -> Option<(String, Vec<PathStep>)> {
    let mut chain = vec![element];
    let mut at = element;
    while let Some(parent) = index.elements[at].parent {
        chain.push(parent);
        at = parent;
    }
    let top = &index.elements[at];
    if top.in_prop || chain.iter().any(|&i| index.elements[i].in_prop) {
        return None;
    }
    let declaration = &index.declarations[declaration_of(index, top.ranges.range.start)?];
    let steps = chain.iter().rev().map(|&i| step(index, i)).collect();
    Some((declaration.name.clone(), steps))
}

/// The element `steps` name below the declaration `declaration`.
fn element_of(index: &StructureIndex, declaration: &str, steps: &[PathStep]) -> Option<usize> {
    let d = index
        .declarations
        .iter()
        .position(|d| d.name == declaration)?;
    let mut candidates: Vec<usize> = index
        .elements
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            e.parent.is_none()
                && !e.in_prop
                && declaration_of(index, e.ranges.range.start) == Some(d)
        })
        .map(|(i, _)| i)
        .collect();
    let mut found = None;
    for want in steps {
        let i = candidates
            .iter()
            .copied()
            .find(|&c| step(index, c) == *want)?;
        found = Some(i);
        candidates = children_of(index, i);
    }
    found
}

/// The path from `value` down to the value whose range is `range`, as object keys and array
/// indexes; none when no value under it has that range.
fn path_to(value: &Value, range: &Range<usize>) -> Option<Vec<ValueStep>> {
    if value.range() == *range {
        return Some(Vec::new());
    }
    match value {
        Value::Object { entries, .. } => entries.iter().rev().find_map(|(k, v)| {
            let mut rest = path_to(v, range)?;
            rest.insert(0, ValueStep::Name(k.clone()));
            Some(rest)
        }),
        Value::Array { items, .. } => items.iter().enumerate().find_map(|(i, v)| {
            let mut rest = path_to(v, range)?;
            rest.insert(0, ValueStep::Index(i));
            Some(rest)
        }),
        _ => None,
    }
}

/// Whether a value is one a key names: a literal, or an object or array literal.
fn is_literal(value: &Value) -> bool {
    matches!(
        value,
        Value::Literal(_) | Value::Object { .. } | Value::Array { .. }
    )
}

/// The key of the literal at `range` of the module at document path `module`: a prop value of a
/// JSX element (a literal, or an object or array literal), a piece of a paragraph's text (the
/// paragraph's `$text`), or a value inside a top-level binding. None for a range that is no
/// literal, and for one on an element given as a prop value.
pub fn provenance_key(
    module: &str,
    index: &StructureIndex,
    range: Range<usize>,
) -> Option<ProvenanceKey> {
    let key = |declaration: String, steps: Vec<PathStep>, value: ValuePath| ProvenanceKey {
        module: module.to_string(),
        declaration,
        steps,
        value,
    };
    // The innermost element around the range.
    let around = index
        .elements
        .iter()
        .enumerate()
        .filter(|(_, e)| e.ranges.range.start <= range.start && range.end <= e.ranges.range.end)
        .map(|(i, _)| i)
        .next_back();
    if let Some(i) = around {
        let e = &index.elements[i];
        for attribute in &e.ranges.attributes {
            if let Some(value) = &attribute.value
                && let Some(mut path) = path_to(value, &range)
            {
                at(value, &path).filter(|v| is_literal(v))?;
                path.insert(0, ValueStep::Name(attribute.name.clone()));
                let (declaration, steps) = element_steps(index, i)?;
                return Some(key(declaration, steps, ValuePath::Path(path)));
            }
        }
        let units = text::unit_elements(index);
        let in_text = e.ranges.parts.iter().any(|p| match p {
            crate::find::ChildPart::Text(t) => t.range == range,
            crate::find::ChildPart::Expression { value, .. } => {
                value.range() == range && matches!(value, Value::Literal(_))
            }
            crate::find::ChildPart::Element(_) => false,
        }) || e.ranges.children.as_ref() == Some(&range);
        if in_text {
            let unit = if units.contains(&i) {
                i
            } else {
                e.parent.filter(|p| units.contains(p))?
            };
            let (declaration, steps) = element_steps(index, unit)?;
            return Some(key(declaration, steps, ValuePath::Text));
        }
        return None;
    }
    let d = &index.declarations[declaration_of(index, range.start)?];
    let value = d.value.as_ref()?;
    let path = path_to(value, &range)?;
    at(value, &path).filter(|v| is_literal(v))?;
    Some(key(d.name.clone(), Vec::new(), ValuePath::Path(path)))
}

/// The value at `path` under `value`: object keys (the last entry of a key written twice, as
/// JavaScript reads it) and array indexes.
fn at<'v>(value: &'v Value, path: &[ValueStep]) -> Option<&'v Value> {
    let Some((first, rest)) = path.split_first() else {
        return Some(value);
    };
    match (value, first) {
        (Value::Object { entries, .. }, ValueStep::Name(n)) => {
            at(&entries.iter().rev().find(|(k, _)| k == n)?.1, rest)
        }
        (Value::Array { items, .. }, ValueStep::Index(i)) => at(items.get(*i)?, rest),
        _ => None,
    }
}

/// The value `key` names in `index`, the module's index as it is now: the literal, object or
/// array literal of a value path, or none where the path reaches no literal.
pub fn resolve_value<'i>(index: &'i StructureIndex, key: &ProvenanceKey) -> Option<&'i Value> {
    let ValuePath::Path(path) = &key.value else {
        return None;
    };
    let value = if key.steps.is_empty() {
        let bound = index
            .declarations
            .iter()
            .find(|d| d.name == key.declaration)?
            .value
            .as_ref()?;
        at(bound, path)?
    } else {
        let element = element_of(index, &key.declaration, &key.steps)?;
        let (Some(ValueStep::Name(prop)), rest) = (path.first(), path.get(1..).unwrap_or(&[]))
        else {
            return None;
        };
        at(
            index.elements[element]
                .ranges
                .attribute(prop)?
                .value
                .as_ref()?,
            rest,
        )?
    };
    is_literal(value).then_some(value)
}

/// The element `key`'s structure path names in `index`.
pub fn resolve_element(index: &StructureIndex, key: &ProvenanceKey) -> Option<usize> {
    element_of(index, &key.declaration, &key.steps)
}

/// The range of the literal `key` names in `index`, the module's index as it is now: a value
/// path's literal (or object or array literal), or a paragraph's children for `$text`. None
/// where the key finds no literal.
pub fn resolve_key(index: &StructureIndex, key: &ProvenanceKey) -> Option<Range<usize>> {
    match key.value {
        ValuePath::Text => {
            let element = element_of(index, &key.declaration, &key.steps)?;
            if !text::unit_elements(index).contains(&element) {
                return None;
            }
            index.elements[element].ranges.children.clone()
        }
        ValuePath::Path(_) => resolve_value(index, key).map(Value::range),
    }
}

#[cfg(test)]
mod tests;
