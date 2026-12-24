//! Edits that follow a value of an evaluated node to where it was written: the array a
//! `map` ran over and a reference written at an element turned into the literal it reads.

use super::*;
use crate::edit::{EditError, Patch, array_items, code_of, fail, jsx_attribute, parsed};
use crate::find::{Value, element_at};

/// An array literal a value came from.
#[derive(Debug, Clone, PartialEq)]
pub struct ArraySite {
    pub file: String,
    /// The array from `[` to `]`.
    pub range: Range<usize>,
    /// Its elements' ranges.
    pub items: Vec<Range<usize>>,
    /// For the array a `map` ran over, the index of the item the node was built from.
    pub index: Option<usize>,
    /// The call site the array is written at, as [`LiteralSite::frame`] counts them.
    pub frame: usize,
    /// What the array went through on its way to where it is read, in that order.
    pub hops: Vec<Hop>,
}

pub(super) fn resolver<'n, 's>(
    node: &'n Node,
    source: &'s dyn Reader,
    expected: Expected<'n>,
) -> Resolver<'n, 's> {
    Resolver {
        node,
        source,
        expected,
        errors: RefCell::new(Vec::new()),
        steps: Cell::new(0),
    }
}

fn errors_or<T>(r: &Resolver<'_, '_>, what: &str) -> Result<T, EditError> {
    match r.errors.borrow().first() {
        Some(d) => fail(d.to_string()),
        None => fail(what.to_string()),
    }
}

/// The items of the array found at `site`.
fn with_items(
    site: LiteralSite,
    index: Option<usize>,
    source: &dyn Reader,
) -> Result<ArraySite, EditError> {
    let text = source.read(&site.file).map_or_else(
        || fail(format!("{}: no such file in the document", site.file)),
        Ok,
    )?;
    let items = array_items(&site.file, &text, site.range.start)?;
    Ok(ArraySite {
        file: site.file,
        range: site.range,
        items,
        index,
        frame: site.frame,
        hops: site.hops,
    })
}

/// The array literal the `map` callback around `node` ran over: the innermost callback at
/// site `site` (0: around the node's element, `n`: around the call `call_stack[n - 1]`), or
/// with none the innermost at the first site that has one. The array is followed through
/// `const` bindings, imports and function component props as [`literal_of`] follows a value.
pub fn array_of<S: AsRef<str>>(
    node: &Node,
    site: Option<usize>,
    source: impl Fn(&str) -> Option<S>,
    library: &dyn ProductLibrary,
) -> Result<ArraySite, EditError> {
    written_array_of(node, site, source, library)?.map_or_else(
        || fail("the array the `map` ran over is no array literal"),
        Ok,
    )
}

/// [`array_of`], with none for an array no literal of the document writes: one an expression
/// computes or a data file gives.
pub fn written_array_of<S: AsRef<str>>(
    node: &Node,
    site: Option<usize>,
    source: impl Fn(&str) -> Option<S>,
    library: &dyn ProductLibrary,
) -> Result<Option<ArraySite>, EditError> {
    let site = match site {
        Some(s) => s,
        None => match node.map_items.iter().position(|m| !m.is_empty()) {
            Some(s) => s,
            None => return fail("the node was built in no `map` callback"),
        },
    };
    let Some(&index) = node.map_items.get(site).and_then(|m| m.first()) else {
        return fail(format!("no `map` callback runs around site {site}"));
    };
    let at = if site == 0 {
        node.source.as_ref()
    } else {
        node.call_stack.get(site - 1)
    };
    let Some(at) = at else {
        return fail(format!("site {site} has no source"));
    };
    let read = Reading::new(source, library);
    let r = resolver(node, &read, Expected::Array);
    let found = r
        .module(&at.file, |m| {
            let start = offset(m.text, at.line, at.column)?;
            let nodes = m.semantic.nodes();
            let element = nodes.iter().find_map(|n| match n.kind() {
                AstKind::JSXElement(e) if e.span.start as usize == start => Some(n.id()),
                _ => None,
            })?;
            let call = nodes
                .ancestor_ids(element)
                .find_map(|a| map_call(m.semantic, a))?;
            let Expression::StaticMemberExpression(callee) = &call.callee else {
                return None;
            };
            m.expr(&callee.object, &[], site)
        })
        .flatten();
    match (found, r.errors.borrow().first()) {
        (Some(found), _) => with_items(found, Some(index), &read).map(Some),
        (None, Some(error)) => fail(error.to_string()),
        (None, None) => Ok(None),
    }
}

/// The array literal the prop at `path` (the prop's name, then object keys and indexes) of
/// `node` was written as, followed through bindings and props as [`literal_of`] does.
pub fn array_in_prop<S: AsRef<str>>(
    node: &Node,
    path: &[String],
    source: impl Fn(&str) -> Option<S>,
    library: &dyn ProductLibrary,
) -> Result<ArraySite, EditError> {
    let Some(at) = &node.source else {
        return fail("the node was written in no source");
    };
    let read = Reading::new(source, library);
    let r = resolver(node, &read, Expected::Array);
    match r.element(at, &Want::Prop(path.to_vec()), 0) {
        Lookup::Found(found) => with_items(found, None, &read),
        _ => errors_or(
            &r,
            &format!("{} is written as no array literal", path.join(".")),
        ),
    }
}

/// The file and start of the function component the call element starting at `call` calls,
/// through the module's bindings and imports.
pub fn called_function<S: AsRef<str>>(
    call: &Source,
    source: impl Fn(&str) -> Option<S>,
    library: &dyn ProductLibrary,
) -> Option<(String, u32)> {
    let mut node = Node::new("");
    node.call_stack.push(call.clone());
    let read = Reading::new(source, library);
    resolver(&node, &read, Expected::Array).component_of(0)
}

/// The literal of `node`'s value at `path`, with an error when there is none.
pub(super) fn site_of(
    node: &Node,
    path: &str,
    read: &dyn Reader,
) -> Result<LiteralSite, EditError> {
    match literal_in(node, path, read) {
        // A library design module is no document source: its literals are no value to edit.
        Ok(Some(site)) if read.library().design_module(&site.file).is_some() => fail(format!(
            "{path} is written in the library design {}, which is no document source",
            site.file
        )),
        Ok(Some(site)) => Ok(site),
        Ok(None) => fail(format!("{path} was written as no literal")),
        Err(ds) => fail(ds.first().map(|d| d.to_string()).unwrap_or_default()),
    }
}

/// The literal as an expression: as written in code, and in a JSX form as a string literal.
pub(super) fn as_code(text: &str, site: &LiteralSite) -> String {
    match site.form {
        Form::Quoted | Form::Template | Form::Plain => text[site.range.clone()].to_string(),
        Form::JsxAttribute | Form::JsxText => code_of(&site.value),
    }
}

/// The range a literal's replacement takes: JSX text keeps the whitespace around it.
pub(super) fn replaced(text: &str, site: &LiteralSite) -> Range<usize> {
    match site.form {
        Form::JsxText => {
            let raw = &text[site.range.clone()];
            let lead = raw.len() - raw.trim_start().len();
            let trail = raw.len() - raw.trim_end().len();
            site.range.start + lead..site.range.end - trail
        }
        _ => site.range.clone(),
    }
}

/// Replaces the reference written at `node`'s element for the value at `path` (a prop path,
/// or `children.<i>` for an expression child) with the literal it reads, or with `value` (a
/// TSX expression) when given. The reference must be a name or a member of one
/// (`brand`, `theme.fill`) whose value [`literal_of`] finds.
pub fn inline_reference<S: AsRef<str>>(
    node: &Node,
    path: &str,
    value: Option<&str>,
    source: impl Fn(&str) -> Option<S>,
    library: &dyn ProductLibrary,
) -> Result<Vec<Patch>, EditError> {
    let read = Reading::new(source, library);
    let Some(at) = &node.source else {
        return fail("the node was written in no source");
    };
    let text = read.read(&at.file).map_or_else(
        || fail(format!("{}: no such file in the document", at.file)),
        Ok,
    )?;
    let ranges = element_at(&at.file, &text, at)
        .map_err(|ds| EditError(ds.first().map(|d| d.to_string()).unwrap_or_default()))?
        .map_or_else(|| fail(format!("no element starts at {at}")), Ok)?;
    let parts: Vec<&str> = path.split('.').collect();
    let written = match parts.as_slice() {
        ["children", i] => {
            let i: usize = i
                .parse()
                .map_err(|_| EditError(format!("{path} names no child")))?;
            crate::edit::written_children(&at.file, &text, ranges.range.start)?
                .get(i)
                .filter(|r| text[(*r).clone()].starts_with('{'))
                .map(|r| r.start + 1..r.end - 1)
        }
        _ => match ranges.value_at(&parts) {
            Some(Value::Computed(r)) => Some(r.clone()),
            _ => None,
        },
    };
    let Some(written) = written else {
        return fail(format!(
            "{path} is not written as a reference at the element"
        ));
    };
    let raw = &text[written.clone()];
    let trimmed = written.start + (raw.len() - raw.trim_start().len())
        ..written.end - (raw.len() - raw.trim_end().len());
    let is_reference = parsed(&at.file, &text, |_, semantic| {
        semantic.nodes().iter().any(|n| {
            let span = n.kind().span();
            span.start as usize == trimmed.start
                && span.end as usize == trimmed.end
                && matches!(
                    n.kind(),
                    AstKind::IdentifierReference(_)
                        | AstKind::StaticMemberExpression(_)
                        | AstKind::ComputedMemberExpression(_)
                )
        })
    })?;
    if !is_reference {
        return fail(format!("{path} is computed, not a reference to a literal"));
    }
    let site = site_of(node, path, &read)?;
    let site_text = read.read(&site.file);
    let site_text = site_text.as_deref().unwrap_or_default();
    let literal = value.map_or_else(|| as_code(site_text, &site), |v| v.trim().to_string());
    // A whole attribute value goes back to the attribute's own form.
    if parts.len() == 1
        && parts[0] != "children"
        && let Some(a) = ranges.attribute(parts[0])
    {
        let value_range = a.range.start + parts[0].len() + 1..a.range.end;
        return Ok(vec![Patch::new(
            &at.file,
            value_range,
            jsx_attribute("", &literal)[1..].to_string(),
        )]);
    }
    Ok(vec![Patch::new(&at.file, trimmed, literal)])
}
