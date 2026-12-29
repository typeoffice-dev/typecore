//! What a node's source position names in its source text: the JSX element written there,
//! its attributes, and the literals they hold, as the byte ranges a source patch replaces.
//!
//! Every node of an evaluated tree records where its JSX element starts (the positions
//! [`transform`](crate::transform) hands the JSX runtime), and so does every call in its call
//! stack. [`element_at`] parses the source again and answers the element starting at such a
//! position. A value written as a literal in the element, directly or inside an object or
//! array literal, answers its range; a computed value answers its range with no literal.

use std::ops::Range;

use oxc::allocator::Allocator;
use oxc::ast::ast::{
    ArrayExpressionElement, Expression, JSXAttributeItem, JSXAttributeName, JSXAttributeValue,
    JSXChild, JSXElement, JSXExpression, ObjectPropertyKind, UnaryOperator,
};
use oxc::ast_visit::{Visit, walk};
use oxc::parser::Parser;
use oxc::span::{GetSpan, SourceType, Span};
use typecore_registry::{Code, Diagnostic, Source};

use crate::syntax;

/// A JSX element in its source.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementRanges {
    /// The whole element, from `<` to the end of its closing tag.
    pub range: Range<usize>,
    /// The tag name as written (`Card`, `S.Card`, `div`).
    pub name: String,
    /// The tag name in the opening tag.
    pub name_range: Range<usize>,
    /// The attributes in the order written; a spread attribute is left out.
    pub attributes: Vec<AttributeRange>,
    /// Between the opening and the closing tag, where children go; none for a
    /// self-closing element.
    pub children: Option<Range<usize>>,
    /// The children written as literals: JSX text, which holds its whitespace as written,
    /// and literal expressions (`{"text"}`, `{12}`).
    pub texts: Vec<LiteralRange>,
    /// Every child in the order written: JSX text, `{...}` expressions and elements.
    pub parts: Vec<ChildPart>,
}

/// One child of an element as written.
#[derive(Debug, Clone, PartialEq)]
pub enum ChildPart {
    /// JSX text, holding its whitespace as written.
    Text(LiteralRange),
    /// A `{...}` expression: the whole container, braces included, and its expression.
    Expression { range: Range<usize>, value: Value },
    /// A JSX element or fragment.
    Element(Range<usize>),
}

impl ChildPart {
    /// The part's whole range.
    pub fn range(&self) -> Range<usize> {
        match self {
            ChildPart::Text(t) => t.range.clone(),
            ChildPart::Expression { range, .. } | ChildPart::Element(range) => range.clone(),
        }
    }
}

impl ElementRanges {
    /// The attribute named `name`.
    pub fn attribute(&self, name: &str) -> Option<&AttributeRange> {
        self.attributes.iter().find(|a| a.name == name)
    }

    /// The value at `path` under an attribute: the attribute's name, then the keys of the
    /// object literals and the indexes of the array literals inside its value.
    pub fn value_at(&self, path: &[&str]) -> Option<&Value> {
        let (first, rest) = path.split_first()?;
        self.attribute(first)?.value.as_ref()?.at(rest)
    }
}

/// One attribute of an element.
#[derive(Debug, Clone, PartialEq)]
pub struct AttributeRange {
    /// The name as written (`frame`, `xml:space`).
    pub name: String,
    /// The whole attribute, name and value.
    pub range: Range<usize>,
    /// Its value; none for a bare attribute (`hidden`), which is `true`.
    pub value: Option<Value>,
}

/// A value written in a source.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// A literal: replacing its range changes the value and nothing else.
    Literal(LiteralRange),
    /// An object literal, with its entries whose keys are written as names or strings.
    Object {
        range: Range<usize>,
        entries: Vec<(String, Value)>,
    },
    /// An array literal, with its elements; a spread or a hole is left out.
    Array {
        range: Range<usize>,
        items: Vec<Value>,
    },
    /// A JSX element given as a value (`icon={<Shape/>}`).
    Element(Range<usize>),
    /// A computed value: an identifier, a call, an operation. It has no provenance and is
    /// not edited where it is used.
    Computed(Range<usize>),
}

impl Value {
    /// The value's whole range.
    pub fn range(&self) -> Range<usize> {
        match self {
            Value::Literal(l) => l.range.clone(),
            Value::Object { range, .. }
            | Value::Array { range, .. }
            | Value::Element(range)
            | Value::Computed(range) => range.clone(),
        }
    }

    /// The value at `path` under this one: keys of object literals, indexes of array literals.
    pub fn at(&self, path: &[&str]) -> Option<&Value> {
        let Some((first, rest)) = path.split_first() else {
            return Some(self);
        };
        match self {
            Value::Object { entries, .. } => entries
                .iter()
                .rev()
                .find(|(k, _)| k == first)
                .and_then(|(_, v)| v.at(rest)),
            Value::Array { items, .. } => items.get(first.parse::<usize>().ok()?)?.at(rest),
            _ => None,
        }
    }

    /// Where the literals `reads` holds for are written in what `entries` lead to under this one:
    /// keys of object literals, the outermost first. An item of an array literal stands where the
    /// array does.
    pub fn literals(
        &self,
        entries: &[&str],
        reads: &dyn Fn(&Literal) -> bool,
    ) -> Vec<Range<usize>> {
        let mut out = Vec::new();
        self.literals_into(entries, reads, &mut out);
        out
    }

    fn literals_into(
        &self,
        entries: &[&str],
        reads: &dyn Fn(&Literal) -> bool,
        out: &mut Vec<Range<usize>>,
    ) {
        match (self, entries) {
            (Value::Literal(l), []) if reads(&l.value) => out.push(l.range.clone()),
            (Value::Array { items, .. }, _) => {
                for item in items {
                    item.literals_into(entries, reads, out);
                }
            }
            (Value::Object { entries: held, .. }, [first, rest @ ..]) => {
                for (_, value) in held.iter().filter(|(key, _)| key == first) {
                    value.literals_into(rest, reads, out);
                }
            }
            _ => {}
        }
    }
}

/// A literal and its range.
#[derive(Debug, Clone, PartialEq)]
pub struct LiteralRange {
    pub range: Range<usize>,
    pub value: Literal,
}

/// What a literal holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    /// A string literal, a template literal with no substitutions or JSX text, unescaped.
    String(String),
    /// A number literal, negated when written with a leading `-`.
    Number(f64),
    Bool(bool),
    Null,
}

/// The byte offset of `(line, column)` in `source`, both from 1, the column in UTF-16 code
/// units: the inverse of [`position`](crate::position). Answers none past the end of a line
/// or of the source.
pub fn offset(source: &str, line: u32, column: u32) -> Option<usize> {
    let line_start = if line <= 1 {
        0
    } else {
        source
            .match_indices('\n')
            .nth(usize::try_from(line).ok()? - 2)?
            .0
            + 1
    };
    column_offset(source, line_start, column)
}

/// The byte offset of `column` (from 1, in UTF-16 code units) of the line of `source` that
/// starts at byte `line_start`: none past the line's end.
pub(crate) fn column_offset(source: &str, line_start: usize, column: u32) -> Option<usize> {
    let mut units = column.checked_sub(1)?;
    for (i, c) in source.get(line_start..)?.char_indices() {
        if units == 0 {
            return Some(line_start + i);
        }
        if c == '\n' {
            return None;
        }
        units = units.checked_sub(u32::try_from(c.len_utf16()).ok()?)?;
    }
    (units == 0).then_some(source.len())
}

/// The JSX element of `source` that starts at `at` (a node's source or a call of its call
/// stack). `path` gives the source type by its extension. A source that does not parse
/// answers its `syntax` diagnostics; a position where no element starts answers none.
pub fn element_at(
    path: &str,
    source: &str,
    at: &Source,
) -> Result<Option<ElementRanges>, Vec<Diagnostic>> {
    let source_type = SourceType::from_path(path)
        .map_err(|e| vec![Diagnostic::new(Code::Syntax, e.to_string()).at(Some(at.clone()))])?;
    let Some(start) = offset(source, at.line, at.column) else {
        return Ok(None);
    };
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();
    let errors = syntax(path, source, &parsed.diagnostics);
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut finder = Finder {
        source,
        start,
        found: None,
    };
    finder.visit_program(&parsed.program);
    Ok(finder.found)
}

struct Finder<'s> {
    source: &'s str,
    start: usize,
    found: Option<ElementRanges>,
}

impl<'a> Visit<'a> for Finder<'_> {
    fn visit_jsx_element(&mut self, element: &JSXElement<'a>) {
        if self.found.is_some() {
            return;
        }
        if element.span.start as usize == self.start {
            self.found = Some(ranges(self.source, element));
            return;
        }
        walk::walk_jsx_element(self, element);
    }
}

fn range(span: Span) -> Range<usize> {
    span.start as usize..span.end as usize
}

pub(crate) fn ranges(source: &str, element: &JSXElement<'_>) -> ElementRanges {
    let opening = &element.opening_element;
    let name_span = opening.name.span();
    let attributes = opening
        .attributes
        .iter()
        .filter_map(|item| match item {
            JSXAttributeItem::Attribute(a) => Some(AttributeRange {
                name: match &a.name {
                    JSXAttributeName::Identifier(id) => id.name.to_string(),
                    JSXAttributeName::NamespacedName(n) => {
                        format!("{}:{}", n.namespace.name, n.name.name)
                    }
                },
                range: range(a.span),
                value: a.value.as_ref().map(|v| match v {
                    JSXAttributeValue::StringLiteral(s) => Value::Literal(LiteralRange {
                        range: range(s.span),
                        value: Literal::String(s.value.to_string()),
                    }),
                    JSXAttributeValue::ExpressionContainer(c) => match &c.expression {
                        JSXExpression::EmptyExpression(e) => Value::Computed(range(e.span)),
                        e => value(e.to_expression()),
                    },
                    JSXAttributeValue::Element(e) => Value::Element(range(e.span)),
                    JSXAttributeValue::Fragment(f) => Value::Element(range(f.span)),
                }),
            }),
            JSXAttributeItem::SpreadAttribute(_) => None,
        })
        .collect();
    let texts = element
        .children
        .iter()
        .filter_map(|child| match child {
            JSXChild::Text(t) => Some(LiteralRange {
                range: range(t.span),
                value: Literal::String(t.value.to_string()),
            }),
            JSXChild::ExpressionContainer(c) => match &c.expression {
                JSXExpression::EmptyExpression(_) => None,
                e => match value(e.to_expression()) {
                    Value::Literal(l) => Some(l),
                    _ => None,
                },
            },
            _ => None,
        })
        .collect();
    let parts = element
        .children
        .iter()
        .filter_map(|child| match child {
            JSXChild::Text(t) => Some(ChildPart::Text(LiteralRange {
                range: range(t.span),
                value: Literal::String(t.value.to_string()),
            })),
            JSXChild::ExpressionContainer(c) => match &c.expression {
                JSXExpression::EmptyExpression(_) => None,
                e => Some(ChildPart::Expression {
                    range: range(c.span),
                    value: value(e.to_expression()),
                }),
            },
            JSXChild::Element(e) => Some(ChildPart::Element(range(e.span))),
            JSXChild::Fragment(f) => Some(ChildPart::Element(range(f.span))),
            JSXChild::Spread(s) => Some(ChildPart::Expression {
                range: range(s.span),
                value: Value::Computed(range(s.expression.span())),
            }),
        })
        .collect();
    ElementRanges {
        range: range(element.span),
        name: source[range(name_span)].to_string(),
        name_range: range(name_span),
        attributes,
        children: element
            .closing_element
            .as_ref()
            .map(|c| opening.span.end as usize..c.span.start as usize),
        texts,
        parts,
    }
}

/// A value as written: a literal, an object or array literal, an element or computed.
pub(crate) fn value(expression: &Expression<'_>) -> Value {
    let e = expression.get_inner_expression();
    let literal = |value| {
        Value::Literal(LiteralRange {
            range: range(e.span()),
            value,
        })
    };
    match e {
        Expression::StringLiteral(s) => literal(Literal::String(s.value.to_string())),
        Expression::NumericLiteral(n) => literal(Literal::Number(n.value)),
        Expression::BooleanLiteral(b) => literal(Literal::Bool(b.value)),
        Expression::NullLiteral(_) => literal(Literal::Null),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
            match t.quasis.first().and_then(|q| q.value.cooked.as_ref()) {
                Some(cooked) => literal(Literal::String(cooked.to_string())),
                None => Value::Computed(range(t.span)),
            }
        }
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::UnaryNegation => {
            match u.argument.get_inner_expression() {
                Expression::NumericLiteral(n) => literal(Literal::Number(-n.value)),
                _ => Value::Computed(range(u.span)),
            }
        }
        Expression::ObjectExpression(o) => Value::Object {
            range: range(o.span),
            entries: o
                .properties
                .iter()
                .filter_map(|p| match p {
                    ObjectPropertyKind::ObjectProperty(p) if !p.computed && !p.method => {
                        Some((p.key.static_name()?.to_string(), value(&p.value)))
                    }
                    _ => None,
                })
                .collect(),
        },
        Expression::ArrayExpression(a) => Value::Array {
            range: range(a.span),
            items: a
                .elements
                .iter()
                .filter_map(|item| match item {
                    ArrayExpressionElement::SpreadElement(_)
                    | ArrayExpressionElement::Elision(_) => None,
                    e => Some(value(e.to_expression())),
                })
                .collect(),
        },
        Expression::JSXElement(el) => Value::Element(range(el.span)),
        Expression::JSXFragment(f) => Value::Element(range(f.span)),
        other => Value::Computed(range(other.span())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literals_are_found_in_the_entry_they_stand_in_and_in_every_item_of_a_list() {
        let text = r#"const el = <Show slides={["a", "b", ...more, "a"]}
  start={{ media: "a", bookmark: "a", from: at("a") }} name="a" />;
"#;
        let source = Source {
            file: "deck.tsx".into(),
            line: 1,
            column: 12,
            end_line: 1,
            end_column: 12,
        };
        let element = element_at("deck.tsx", text, &source).unwrap().unwrap();
        let found = |attribute: &str, entries: &[&str]| -> Vec<usize> {
            let value = element.attribute(attribute).unwrap().value.as_ref();
            let reads = |l: &Literal| *l == Literal::String("a".into());
            let found = value.unwrap().literals(entries, &reads);
            assert!(found.iter().all(|r| &text[r.clone()] == "\"a\""));
            found.into_iter().map(|r| r.start).collect()
        };
        let at = |before: &str| text.find(before).unwrap() + before.len();
        assert_eq!(found("slides", &[]), [at("slides={["), at("...more, ")]);
        assert_eq!(found("start", &["media"]), [at("media: ")]);
        assert_eq!(found("start", &["bookmark"]), [at("bookmark: ")]);
        // What a call makes of a literal is no text written there.
        assert_eq!(found("start", &["from"]), [0; 0]);
        assert_eq!(found("start", &[]), [0; 0]);
        assert_eq!(found("name", &[]), [at("name=")]);
    }
}
