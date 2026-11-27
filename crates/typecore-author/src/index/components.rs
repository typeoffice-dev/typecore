//! The function components of a module: the element each returns, and the element whose
//! children hold its `{children}`.

use std::ops::Range;

use oxc::ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, Expression, Function, FunctionBody,
    Statement, VariableDeclaration,
};

use super::{FunctionComponent, IndexedElement};

/// The function component a function declaration is, exported under `exported`.
pub(super) fn function(
    f: &Function<'_>,
    elements: &[IndexedElement],
    children_exprs: &[usize],
    exported: Vec<String>,
) -> Option<FunctionComponent> {
    let body = f.body.as_ref()?;
    let range = f.span.start as usize..f.span.end as usize;
    Some(FunctionComponent {
        name: f.id.as_ref().map(|i| i.name.to_string()),
        exported,
        root: returned(body).and_then(|start| element_at(elements, start)),
        children: children_of(&range, elements, children_exprs),
        range,
    })
}

/// The function components a `const` list binds to arrow functions.
pub(super) fn arrows(
    list: &VariableDeclaration<'_>,
    elements: &[IndexedElement],
    children_exprs: &[usize],
    exported: bool,
) -> Vec<FunctionComponent> {
    list.declarations
        .iter()
        .filter_map(|d| {
            let BindingPattern::BindingIdentifier(id) = &d.id else {
                return None;
            };
            let Expression::ArrowFunctionExpression(a) = d.init.as_ref()?.get_inner_expression()
            else {
                return None;
            };
            let name = id.name.to_string();
            let exports = if exported {
                vec![name.clone()]
            } else {
                Vec::new()
            };
            Some(arrow(a, Some(name), exports, elements, children_exprs))
        })
        .collect()
}

pub(super) fn arrow(
    a: &ArrowFunctionExpression<'_>,
    name: Option<String>,
    exported: Vec<String>,
    elements: &[IndexedElement],
    children_exprs: &[usize],
) -> FunctionComponent {
    let range = a.span.start as usize..a.span.end as usize;
    let root = match &a.body {
        ArrowFunctionBody::FunctionBody(body) => returned(body),
        other => other.as_expression().and_then(jsx_start),
    };
    FunctionComponent {
        name,
        exported,
        root: root.and_then(|start| element_at(elements, start)),
        children: children_of(&range, elements, children_exprs),
        range,
    }
}

/// The start of the JSX element a body returns, where its one top-level `return` returns one.
fn returned(body: &FunctionBody<'_>) -> Option<usize> {
    let mut returns = body.statements.iter().filter_map(|s| match s {
        Statement::ReturnStatement(r) => Some(r),
        _ => None,
    });
    let first = returns.next()?;
    if returns.next().is_some() {
        return None;
    }
    jsx_start(first.argument.as_ref()?)
}

fn jsx_start(e: &Expression<'_>) -> Option<usize> {
    match e.get_inner_expression() {
        Expression::JSXElement(el) => Some(el.span.start as usize),
        _ => None,
    }
}

fn element_at(elements: &[IndexedElement], start: usize) -> Option<usize> {
    elements.iter().position(|e| e.ranges.range.start == start)
}

/// The element whose children hold the one `{children}` expression inside `range`.
fn children_of(
    range: &Range<usize>,
    elements: &[IndexedElement],
    children_exprs: &[usize],
) -> Option<usize> {
    let mut inside = children_exprs.iter().filter(|s| range.contains(*s));
    let at = *inside.next()?;
    if inside.next().is_some() {
        return None;
    }
    elements
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            e.ranges
                .children
                .as_ref()
                .is_some_and(|c| c.start <= at && at < c.end)
        })
        .max_by_key(|(_, e)| e.ranges.range.start)
        .map(|(i, _)| i)
}
