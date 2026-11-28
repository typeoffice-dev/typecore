//! A structure index parsed from an earlier text, moved over the edits made since, for a file
//! that does not parse as it is now: what the edits left whole keeps answering where it
//! now stands, and an element an edit cut into is dropped.

use std::ops::Range;

use typecore_author::{
    AttributeRange, ChildPart, ElementRanges, FunctionComponent, ImportBinding, IndexedElement,
    LiteralRange, StructureIndex, TopDeclaration, Value,
};

use crate::text::{Edit, shift};

fn moved(edits: &[Edit], r: &Range<usize>) -> Option<Range<usize>> {
    let start = shift(edits, r.start)?;
    let end = shift(edits, r.end)?;
    Some(start..end.max(start))
}

fn value(edits: &[Edit], v: &Value) -> Option<Value> {
    Some(match v {
        Value::Literal(l) => Value::Literal(literal(edits, l)?),
        Value::Object { range, entries } => Value::Object {
            range: moved(edits, range)?,
            entries: entries
                .iter()
                .map(|(k, v)| Some((k.clone(), value(edits, v)?)))
                .collect::<Option<_>>()?,
        },
        Value::Array { range, items } => Value::Array {
            range: moved(edits, range)?,
            items: items
                .iter()
                .map(|v| value(edits, v))
                .collect::<Option<_>>()?,
        },
        Value::Element(r) => Value::Element(moved(edits, r)?),
        Value::Computed(r) => Value::Computed(moved(edits, r)?),
    })
}

fn literal(edits: &[Edit], l: &LiteralRange) -> Option<LiteralRange> {
    Some(LiteralRange {
        range: moved(edits, &l.range)?,
        value: l.value.clone(),
    })
}

fn element(edits: &[Edit], e: &ElementRanges) -> Option<ElementRanges> {
    Some(ElementRanges {
        range: moved(edits, &e.range)?,
        name: e.name.clone(),
        name_range: moved(edits, &e.name_range)?,
        attributes: e
            .attributes
            .iter()
            .map(|a| {
                Some(AttributeRange {
                    name: a.name.clone(),
                    range: moved(edits, &a.range)?,
                    value: match &a.value {
                        Some(v) => Some(value(edits, v)?),
                        None => None,
                    },
                })
            })
            .collect::<Option<_>>()?,
        children: match &e.children {
            Some(c) => Some(moved(edits, c)?),
            None => None,
        },
        texts: e
            .texts
            .iter()
            .map(|t| literal(edits, t))
            .collect::<Option<_>>()?,
        parts: e
            .parts
            .iter()
            .map(|p| {
                Some(match p {
                    ChildPart::Text(t) => ChildPart::Text(literal(edits, t)?),
                    ChildPart::Expression { range, value: v } => ChildPart::Expression {
                        range: moved(edits, range)?,
                        value: value(edits, v)?,
                    },
                    ChildPart::Element(r) => ChildPart::Element(moved(edits, r)?),
                })
            })
            .collect::<Option<_>>()?,
    })
}

/// `index` moved over `edits`; an element any of whose ranges an edit cut into is left out,
/// and what referred to it refers to nothing.
pub fn shifted(index: &StructureIndex, edits: &[Edit]) -> StructureIndex {
    let mut renumber: Vec<Option<usize>> = Vec::with_capacity(index.elements.len());
    let mut elements = Vec::new();
    for e in &index.elements {
        match element(edits, &e.ranges) {
            Some(ranges) => {
                renumber.push(Some(elements.len()));
                elements.push(IndexedElement {
                    ranges,
                    parent: e.parent,
                    in_prop: e.in_prop,
                    tag: e.tag.clone(),
                    paragraph_run: e.paragraph_run,
                    takes_runs: e.takes_runs,
                });
            }
            None => renumber.push(None),
        }
    }
    let at = |i: Option<usize>| i.and_then(|i| renumber[i]);
    for e in &mut elements {
        e.parent = at(e.parent);
    }
    StructureIndex {
        elements,
        components: index
            .components
            .iter()
            .filter_map(|c| {
                Some(FunctionComponent {
                    name: c.name.clone(),
                    exported: c.exported.clone(),
                    range: moved(edits, &c.range)?,
                    root: at(c.root),
                    children: at(c.children),
                })
            })
            .collect(),
        imports: index
            .imports
            .iter()
            .filter_map(|i| {
                Some(ImportBinding {
                    range: moved(edits, &i.range)?,
                    ..i.clone()
                })
            })
            .collect(),
        declarations: index
            .declarations
            .iter()
            .filter_map(|d| {
                Some(TopDeclaration {
                    name: d.name.clone(),
                    range: moved(edits, &d.range)?,
                    value: match &d.value {
                        Some(v) => Some(value(edits, v)?),
                        None => None,
                    },
                })
            })
            .collect(),
    }
}
