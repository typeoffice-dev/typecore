//! Literal values as the resolver compares them: a prop leaf, a literal expression, a
//! number as text, and the one branch of two that gives a value.

use super::*;

/// The leaf at `path` under a prop: object keys and list indexes.
pub(super) fn leaf_at<'p>(prop: &'p Prop, path: &[&str]) -> Option<&'p Prop> {
    let Some((first, rest)) = path.split_first() else {
        return match prop {
            Prop::Object(_) | Prop::List(_) | Prop::Null => None,
            leaf => Some(leaf),
        };
    };
    match prop {
        Prop::Object(m) => leaf_at(m.get(*first)?, rest),
        Prop::List(l) => leaf_at(l.get(first.parse::<usize>().ok()?)?, rest),
        _ => None,
    }
}

pub(super) fn number_text(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 9.0e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

pub(super) fn one(a: Option<LiteralSite>, b: Option<LiteralSite>) -> Option<LiteralSite> {
    match (a, b) {
        (Some(x), None) | (None, Some(x)) => Some(x),
        _ => None,
    }
}

/// A literal expression's value and form.
pub(super) fn literal(e: &Expression<'_>) -> Option<(Literal, Form)> {
    Some(match e.get_inner_expression() {
        Expression::StringLiteral(s) => (Literal::String(s.value.to_string()), Form::Quoted),
        Expression::NumericLiteral(n) => (Literal::Number(n.value), Form::Plain),
        Expression::BooleanLiteral(b) => (Literal::Bool(b.value), Form::Plain),
        Expression::NullLiteral(_) => (Literal::Null, Form::Plain),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => (
            Literal::String(t.quasis.first()?.value.cooked.as_ref()?.to_string()),
            Form::Template,
        ),
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::UnaryNegation => {
            match u.argument.get_inner_expression() {
                Expression::NumericLiteral(n) => (Literal::Number(-n.value), Form::Plain),
                _ => return None,
            }
        }
        _ => return None,
    })
}
