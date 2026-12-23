//! A value as its expression writes it: every key, entry and item where it stands, so an edit
//! changes one part of it and leaves every other as it was written. What the expression's
//! literals do not tell (a spread, a computed key, a value from elsewhere) is said to be so.

use std::collections::BTreeMap;
use std::ops::Range;

use oxc::ast::AstKind;
use oxc::ast::ast::{
    ArrayExpression, ArrayExpressionElement, Expression, ObjectExpression, ObjectPropertyKind,
};
use oxc::span::{GetSpan, Span};
use typecore_registry::Prop;

use super::{EditError, parsed};
use crate::find::{Literal, Value, value};

/// A value as written.
#[derive(Debug, Clone, PartialEq)]
pub enum WrittenValue {
    /// A literal: replacing its range changes the value and nothing else.
    Literal { range: Range<usize>, value: Literal },
    /// An object literal, its entries in the order written.
    Object {
        range: Range<usize>,
        entries: Vec<WrittenEntry>,
        /// Whether the entries are all it gives: no spread, method or computed key stands
        /// among them.
        whole: bool,
    },
    /// An array literal, its items in order.
    Array {
        range: Range<usize>,
        items: Vec<WrittenItem>,
        /// Whether the items are all it gives: no spread or hole stands among them.
        whole: bool,
    },
    /// A value the expression does not write: a name, a call, an operation, an element.
    Elsewhere(Range<usize>),
}

/// One item of an array literal.
#[derive(Debug, Clone, PartialEq)]
pub struct WrittenItem {
    /// The whole item, with the brackets or the type written around its value.
    pub range: Range<usize>,
    pub value: WrittenValue,
}

/// One entry of an object literal.
#[derive(Debug, Clone, PartialEq)]
pub struct WrittenEntry {
    /// The key it is read by.
    pub key: String,
    /// The key as written, with its quotes.
    pub name: Range<usize>,
    /// The whole entry; for one written as a name alone (`{ size }`) the name.
    pub range: Range<usize>,
    pub value: WrittenValue,
}

impl WrittenValue {
    /// The value's whole range.
    pub fn range(&self) -> Range<usize> {
        match self {
            WrittenValue::Literal { range, .. }
            | WrittenValue::Object { range, .. }
            | WrittenValue::Array { range, .. }
            | WrittenValue::Elsewhere(range) => range.clone(),
        }
    }

    /// The value at `path` under this one: keys of object literals, indexes of array literals.
    pub fn at<S: AsRef<str>>(&self, path: &[S]) -> Option<&WrittenValue> {
        let Some((first, rest)) = path.split_first() else {
            return Some(self);
        };
        match self {
            WrittenValue::Object { entries, .. } => entries
                .iter()
                .rev()
                .find(|e| e.key == first.as_ref())?
                .value
                .at(rest),
            WrittenValue::Array { items, .. } => items
                .get(first.as_ref().parse::<usize>().ok()?)?
                .value
                .at(rest),
            _ => None,
        }
    }

    /// The value itself, where all of it is written here.
    pub fn prop(&self) -> Option<Prop> {
        Some(match self {
            WrittenValue::Literal { value, .. } => match value {
                Literal::String(s) => Prop::String(s.clone()),
                Literal::Number(n) => Prop::Number(*n),
                Literal::Bool(b) => Prop::Bool(*b),
                Literal::Null => Prop::Null,
            },
            WrittenValue::Object {
                entries,
                whole: true,
                ..
            } => Prop::Object(
                entries
                    .iter()
                    .map(|e| Some((e.key.clone(), e.value.prop()?)))
                    .collect::<Option<BTreeMap<_, _>>>()?,
            ),
            WrittenValue::Array {
                items, whole: true, ..
            } => Prop::List(
                items
                    .iter()
                    .map(|i| i.value.prop())
                    .collect::<Option<_>>()?,
            ),
            _ => return None,
        })
    }
}

/// The object or array literal that stands at `range` of `source`, with everything in it; any
/// other expression there is answered as a value from elsewhere.
///
/// # Errors
///
/// A source that does not parse.
pub fn written_value(
    path: &str,
    source: &str,
    range: &Range<usize>,
) -> Result<WrittenValue, EditError> {
    let found = parsed(path, source, |_, semantic| {
        semantic.nodes().iter().find_map(|n| match n.kind() {
            AstKind::ObjectExpression(o) if bytes(o.span) == *range => Some(object(o)),
            AstKind::ArrayExpression(a) if bytes(a.span) == *range => Some(array(a)),
            _ => None,
        })
    })?;
    Ok(found.unwrap_or_else(|| WrittenValue::Elsewhere(range.clone())))
}

fn bytes(span: Span) -> Range<usize> {
    span.start as usize..span.end as usize
}

fn read(expression: &Expression<'_>) -> WrittenValue {
    match expression.get_inner_expression() {
        Expression::ObjectExpression(o) => object(o),
        Expression::ArrayExpression(a) => array(a),
        other => match value(other) {
            Value::Literal(l) => WrittenValue::Literal {
                range: l.range,
                value: l.value,
            },
            other => WrittenValue::Elsewhere(other.range()),
        },
    }
}

fn object(o: &ObjectExpression<'_>) -> WrittenValue {
    let entries: Vec<WrittenEntry> = o
        .properties
        .iter()
        .filter_map(|p| match p {
            ObjectPropertyKind::ObjectProperty(p) if !p.computed && !p.method => {
                Some(WrittenEntry {
                    key: p.key.static_name()?.to_string(),
                    name: bytes(p.key.span()),
                    range: bytes(p.span),
                    value: read(&p.value),
                })
            }
            _ => None,
        })
        .collect();
    WrittenValue::Object {
        range: bytes(o.span),
        whole: entries.len() == o.properties.len(),
        entries,
    }
}

fn array(a: &ArrayExpression<'_>) -> WrittenValue {
    let items: Vec<WrittenItem> = a
        .elements
        .iter()
        .filter_map(|item| match item {
            ArrayExpressionElement::SpreadElement(_) | ArrayExpressionElement::Elision(_) => None,
            e => Some(WrittenItem {
                range: bytes(e.span()),
                value: read(e.to_expression()),
            }),
        })
        .collect();
    WrittenValue::Array {
        range: bytes(a.span),
        whole: items.len() == a.elements.len(),
        items,
    }
}

#[cfg(test)]
mod tests {
    use typecore_registry::node::object;

    use super::*;

    /// The value the expression after `= ` of `source` writes.
    fn of(source: &str) -> WrittenValue {
        let start = source.find("= ").unwrap() + 2;
        let end = source.rfind(';').unwrap();
        written_value("a.tsx", source, &(start..end)).unwrap()
    }

    #[test]
    fn entries_and_items_are_told_where_they_stand() {
        let source = "x = { a: 1, \"b-c\": [true, { d: \"é\" }], e };";
        let v = of(source);
        let WrittenValue::Object { entries, whole, .. } = &v else {
            panic!("{v:?}")
        };
        assert!(whole);
        let said: Vec<(&str, &str, &str)> = entries
            .iter()
            .map(|e| {
                (
                    e.key.as_str(),
                    &source[e.name.clone()],
                    &source[e.range.clone()],
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                ("a", "a", "a: 1"),
                ("b-c", "\"b-c\"", "\"b-c\": [true, { d: \"é\" }]"),
                ("e", "e", "e"),
            ]
        );
        let d = v.at(&["b-c", "1", "d"]).unwrap();
        assert_eq!(&source[d.range()], "\"é\"");
        assert_eq!(v.at(&["b-c", "2"]), None);
        // The name alone is a value from elsewhere, so the whole is not told; the list is.
        assert!(matches!(
            v.at(&["e"]),
            Some(WrittenValue::Elsewhere(r)) if &source[r.clone()] == "e"
        ));
        assert_eq!(v.prop(), None);
        assert_eq!(
            v.at(&["b-c"]).unwrap().prop(),
            Some(Prop::List(vec![
                Prop::Bool(true),
                object([("d", Prop::String("é".into()))]),
            ]))
        );
    }

    #[test]
    fn what_the_literals_do_not_tell_is_said() {
        let whole = |source: &str| match of(source) {
            WrittenValue::Object { whole, entries, .. } => (whole, entries.len()),
            WrittenValue::Array { whole, items, .. } => (whole, items.len()),
            other => panic!("{other:?}"),
        };
        assert_eq!(whole("x = { ...base, a: 1 };"), (false, 1));
        assert_eq!(whole("x = { [name]: 1, a: 2 };"), (false, 1));
        assert_eq!(whole("x = { a() { return 1; } };"), (false, 0));
        assert_eq!(whole("x = [1, ...rest];"), (false, 1));
        assert_eq!(whole("x = [1, , 2];"), (false, 2));
        let source = "x = [[1], (2)];";
        assert_eq!(whole(source), (true, 2));
        let WrittenValue::Array { items, .. } = of(source) else {
            panic!("a list")
        };
        assert_eq!(&source[items[1].range.clone()], "(2)");
        assert_eq!(&source[items[1].value.range()], "2");
    }

    #[test]
    fn a_literal_and_a_value_from_elsewhere_are_told_apart() {
        let source = "x = [-1.5, `a`, rows, data.map((d) => [d]), <P />];";
        let v = of(source);
        let said: Vec<Result<Prop, &str>> = (0..5)
            .map(|i| {
                let item = v.at(&[i.to_string()]).unwrap();
                item.prop().ok_or(&source[item.range()])
            })
            .collect();
        assert_eq!(
            said,
            [
                Ok(Prop::Number(-1.5)),
                Ok(Prop::String("a".into())),
                Err("rows"),
                Err("data.map((d) => [d])"),
                Err("<P />"),
            ]
        );
        assert!(matches!(of("x = rows;"), WrittenValue::Elsewhere(_)));
    }
}
