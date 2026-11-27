//! A literal inside a function component made a new prop of it: the parameter takes the
//! literal as its default, the literal reads the parameter, and the call gives the prop.

use oxc::ast::ast::{
    ArrowFunctionExpression, BindingPattern, FormalParameters, Function, TSSignature, TSType,
    TSTypeName,
};

use super::edits::{as_code, replaced, resolver, site_of};
use super::*;
use crate::edit::{EditError, Patch, fail, indentation, is_identifier, jsx_attribute, parsed};
use crate::find::element_at;

/// The TypeScript type of a literal.
fn ts_type(value: &Literal) -> &'static str {
    match value {
        Literal::String(_) => "string",
        Literal::Number(_) => "number",
        Literal::Bool(_) => "boolean",
        Literal::Null => "null",
    }
}

/// The parameters of the function or arrow starting at `start`.
fn params_at<'a>(semantic: &Semantic<'a>, start: u32) -> Option<&'a FormalParameters<'a>> {
    semantic.nodes().iter().find_map(|n| match n.kind() {
        AstKind::Function(Function { span, params, .. }) if span.start == start => Some(&**params),
        AstKind::ArrowFunctionExpression(ArrowFunctionExpression { span, params, .. })
            if span.start == start =>
        {
            Some(&**params)
        }
        _ => None,
    })
}

/// The patch that adds `members` to a type literal or an interface body (`body`, braces
/// included), after its last member (`last`) in the separator and line style it is written in.
fn add_members(
    file: &str,
    text: &str,
    last: Option<Span>,
    body: Range<usize>,
    members: &[String],
) -> Patch {
    let Some(last) = last else {
        return Patch::new(file, body, format!("{{ {} }}", members.join("; ")));
    };
    let end = last.end as usize;
    let after = &text[end..body.end];
    let sep = match after.trim_start().chars().next() {
        Some(',') => ",",
        _ => ";",
    };
    let added: String = if after.contains('\n') {
        let indent = indentation(text, last.start as usize);
        members
            .iter()
            .map(|m| format!("{sep}\n{indent}{m}"))
            .collect()
    } else {
        members.iter().map(|m| format!("{sep} {m}")).collect()
    };
    Patch::insert(file, end, added)
}

/// The members a parameter annotation lists, by the last one's span and the body's range:
/// a type literal, a type alias of the module naming one, or an interface of the module.
fn members_of<'a>(
    program: &'a Program<'a>,
    ty: &'a TSType<'a>,
) -> Option<(Option<Span>, Range<usize>)> {
    let last = |members: &[TSSignature<'_>]| members.last().map(GetSpan::span);
    match ty {
        TSType::TSTypeLiteral(l) => {
            Some((last(&l.members), l.span.start as usize..l.span.end as usize))
        }
        TSType::TSTypeReference(r) => {
            let TSTypeName::IdentifierReference(id) = &r.type_name else {
                return None;
            };
            program.body.iter().find_map(|s| {
                let d = match s {
                    Statement::ExportDeclaration(e) => Some(&e.declaration),
                    s => s.as_declaration(),
                };
                match d {
                    Some(Declaration::TSTypeAliasDeclaration(t)) if t.id.name == id.name => {
                        members_of(program, &t.type_annotation)
                    }
                    Some(Declaration::TSInterfaceDeclaration(i)) if i.id.name == id.name => Some((
                        last(&i.body.body),
                        i.body.span.start as usize..i.body.span.end as usize,
                    )),
                    _ => None,
                }
            })
        }
        _ => None,
    }
}

/// One literal [`extract_props`] makes a new prop: the value at `path` of `node` (a prop
/// path), the new prop's `name`, and the TSX expression `value` the call gives it (the
/// literal when none).
#[derive(Debug, Clone, Copy)]
pub struct Extraction<'a> {
    pub node: &'a Node,
    pub path: &'a str,
    pub name: &'a str,
    pub value: Option<&'a str>,
}

/// A literal an extraction found: where it is written, the function component it is written
/// in (by its module and its start), the prop it becomes and the call that gives it.
struct Found {
    file: String,
    start: u32,
    site: LiteralSite,
    name: String,
    /// The literal as an expression: the parameter's default.
    default: String,
    call: Source,
    /// What the call gives the prop.
    given: String,
}

/// Makes the literal `node`'s value at `path` was written as, inside a function component
/// the node was built in, a new prop `name` of that component: [`extract_props`] with one
/// extraction.
pub fn extract_prop<S: AsRef<str>>(
    node: &Node,
    path: &str,
    name: &str,
    value: Option<&str>,
    source: impl Fn(&str) -> Option<S>,
    library: &dyn ProductLibrary,
) -> Result<Vec<Patch>, EditError> {
    extract_props(
        &[Extraction {
            node,
            path,
            name,
            value,
        }],
        source,
        library,
    )
}

/// Makes each literal a value of `wanted` was written as, inside a function component its
/// node was built in, a new prop of that component, all as one change: the parameter pattern
/// takes each prop with its literal as its default (its type annotation, a type literal or an
/// interface or alias of the module, takes `name?: type`), each literal reads its prop, and
/// each call a node was built through gives its props as attributes, so the document builds the
/// same until a value changes. The props of one function component are added to its pattern
/// in one place and those of one call in one place, so values that could each be extracted
/// alone are extracted together. Two values written as one literal (the same literal read
/// through two calls of its component) make one prop, named by the first of them, that each
/// call gives.
pub fn extract_props<S: AsRef<str>>(
    wanted: &[Extraction<'_>],
    source: impl Fn(&str) -> Option<S>,
    library: &dyn ProductLibrary,
) -> Result<Vec<Patch>, EditError> {
    let read = Reading::new(source, library);
    let mut found: Vec<Found> = Vec::with_capacity(wanted.len());
    for w in wanted {
        let mut f = find(w, &read)?;
        let earlier = found
            .iter()
            .find(|e| e.file == f.file && e.site.range == f.site.range);
        if let Some(earlier) = earlier {
            f.name.clone_from(&earlier.name);
        } else if found
            .iter()
            .any(|e| e.file == f.file && e.start == f.start && e.name == f.name)
        {
            return fail(format!(
                "`{}` is asked for twice in one function component",
                f.name
            ));
        }
        found.push(f);
    }
    let mut patches = Vec::new();
    // Per function component: the literals, the parameter pattern and its type.
    let mut components: Vec<(&str, u32)> = Vec::new();
    for f in &found {
        if !components.contains(&(f.file.as_str(), f.start)) {
            components.push((f.file.as_str(), f.start));
        }
    }
    for (file, start) in components {
        let mut sites: Vec<&Found> = Vec::new();
        for f in found.iter().filter(|f| f.file == file && f.start == start) {
            if !sites.iter().any(|s| s.site.range == f.site.range) {
                sites.push(f);
            }
        }
        patches.extend(component_patches(file, start, &sites, &read)?);
    }
    // Per call: the attributes it gives.
    let mut calls: Vec<&Source> = Vec::new();
    for f in &found {
        if !calls.contains(&&f.call) {
            calls.push(&f.call);
        }
    }
    for call in calls {
        let mut given: Vec<(&str, &str)> = Vec::new();
        for f in found.iter().filter(|f| &f.call == call) {
            match given.iter().find(|(name, _)| *name == f.name) {
                Some((_, value)) if *value == f.given => {}
                Some(_) => {
                    return fail(format!(
                        "the call at {call} is asked to give `{}` two values",
                        f.name
                    ));
                }
                None => given.push((&f.name, &f.given)),
            }
        }
        patches.push(call_patch(call, &given, &read)?);
    }
    apart(&patches)?;
    Ok(patches)
}

/// The literal one extraction makes a prop of, and where its prop goes.
fn find(w: &Extraction<'_>, read: &dyn Reader) -> Result<Found, EditError> {
    let (node, path, name) = (w.node, w.path, w.name);
    if !is_identifier(name) {
        return fail(format!("`{name}` is not an identifier"));
    }
    let site = site_of(node, path, read)?;
    if site.frame >= node.call_stack.len() {
        return fail(format!(
            "{path} is written outside every function component the node was built in"
        ));
    }
    if let Some(Hop::Default { .. }) = site.hops.last() {
        return fail(format!(
            "{path} is a parameter's default already: give the call an attribute instead"
        ));
    }
    let r = resolver(node, read, Expected::Array);
    let Some((file, start)) = r.component_of(site.frame) else {
        return fail("the function component the literal is written in cannot be found");
    };
    if file != site.file {
        return fail("the literal is written outside the function component's module");
    }
    let text = read
        .read(&file)
        .map_or_else(|| fail(format!("{file}: no such file in the document")), Ok)?;
    let default = as_code(&text, &site);
    let given = w.value.map_or(default.clone(), |v| v.trim().to_string());
    Ok(Found {
        call: node.call_stack[site.frame].clone(),
        file,
        start,
        site,
        name: name.to_string(),
        default,
        given,
    })
}

/// The patches of the function component starting at `start` of `file` that make `sites`,
/// literals written inside it, new props of it: each literal reads its prop, and the
/// parameter pattern and its type take every prop in one place.
fn component_patches(
    file: &str,
    start: u32,
    sites: &[&Found],
    read: &dyn Reader,
) -> Result<Vec<Patch>, EditError> {
    let text = read
        .read(file)
        .map_or_else(|| fail(format!("{file}: no such file in the document")), Ok)?;
    let text: &str = &text;
    let entries = sites
        .iter()
        .map(|f| format!("{} = {}", f.name, f.default))
        .collect::<Vec<_>>()
        .join(", ");
    let members: Vec<String> = sites
        .iter()
        .map(|f| format!("{}?: {}", f.name, ts_type(&f.site.value)))
        .collect();
    let outcome = parsed(file, text, |program, semantic| {
        let params = params_at(semantic, start)?;
        let span = params.span;
        let function_end = semantic.nodes().iter().find_map(|n| match n.kind() {
            AstKind::Function(f) if f.span.start == start => Some(f.span.end),
            AstKind::ArrowFunctionExpression(f) if f.span.start == start => Some(f.span.end),
            _ => None,
        })?;
        let within = sites.iter().all(|f| {
            span.start as usize <= f.site.range.start && f.site.range.end <= function_end as usize
        });
        if !within {
            return None;
        }
        // Any use or binding of a new name inside the function would be captured.
        let mut taken = semantic.nodes().iter().find_map(|n| {
            let (s, written) = match n.kind() {
                AstKind::IdentifierReference(r) => (r.span, r.name.as_str()),
                AstKind::BindingIdentifier(b) => (b.span, b.name.as_str()),
                _ => return None,
            };
            (start <= s.start && s.end <= function_end && sites.iter().any(|f| f.name == written))
                .then(|| written.to_string())
        });
        let mut out: Vec<Patch> = sites
            .iter()
            .map(|f| {
                let reference = match f.site.form {
                    Form::JsxAttribute | Form::JsxText => format!("{{{}}}", f.name),
                    _ => f.name.clone(),
                };
                Patch::new(file, replaced(text, &f.site), reference)
            })
            .collect();
        let Some(first) = params.items.first() else {
            let open = text[span.start as usize..].find('(')? + span.start as usize;
            out.push(Patch::insert(file, open + 1, format!("{{ {entries} }}")));
            return Some((out, taken, None));
        };
        let pattern = match &first.pattern {
            BindingPattern::AssignmentPattern(a) => &a.left,
            p => p,
        };
        match pattern {
            BindingPattern::ObjectPattern(o) => {
                let keyed = o.properties.iter().find_map(|p| {
                    let k = p.key.static_name().filter(|_| !p.computed)?;
                    sites.iter().find(|f| f.name == k).map(|f| f.name.clone())
                });
                if keyed.is_some() {
                    taken = keyed;
                }
                if let Some(rest) = &o.rest {
                    out.push(Patch::insert(
                        file,
                        rest.span.start as usize,
                        format!("{entries}, "),
                    ));
                } else if let Some(last) = o.properties.last() {
                    out.push(Patch::insert(
                        file,
                        last.span.end as usize,
                        format!(", {entries}"),
                    ));
                } else {
                    let range = o.span.start as usize..o.span.end as usize;
                    out.push(Patch::new(file, range, format!("{{ {entries} }}")));
                }
            }
            BindingPattern::BindingIdentifier(id) => {
                // `props` keeps every other prop: `{ name = …, ...props }`.
                let range = id.span.start as usize..id.span.end as usize;
                out.push(Patch::new(
                    file,
                    range,
                    format!("{{ {entries}, ...{} }}", id.name),
                ));
            }
            BindingPattern::ArrayPattern(_) | BindingPattern::AssignmentPattern(_) => return None,
        }
        let typed = first.type_annotation.as_ref().and_then(|t| {
            let (last, body) = members_of(program, &t.type_annotation)?;
            Some(add_members(file, text, last, body, &members))
        });
        Some((out, taken, typed))
    })?;
    let Some((mut patches, taken, typed)) = outcome else {
        return fail(
            "the literal's function component takes its props in a form that cannot take a new one",
        );
    };
    if let Some(name) = taken {
        return fail(format!(
            "`{name}` is already used or bound in the function component"
        ));
    }
    patches.extend(typed);
    Ok(patches)
}

/// The patch that has the call element at `call` give the props `given` (name, value).
fn call_patch(
    call: &Source,
    given: &[(&str, &str)],
    read: &dyn Reader,
) -> Result<Patch, EditError> {
    let text = read.read(&call.file).map_or_else(
        || fail(format!("{}: no such file in the document", call.file)),
        Ok,
    )?;
    let ranges = element_at(&call.file, &text, call)
        .map_err(|ds| EditError(ds.first().map(|d| d.to_string()).unwrap_or_default()))?
        .map_or_else(|| fail(format!("no call element starts at {call}")), Ok)?;
    if let Some((name, _)) = given
        .iter()
        .find(|(name, _)| ranges.attribute(name).is_some())
    {
        return fail(format!("the call already gives an attribute `{name}`"));
    }
    let attributes: String = given
        .iter()
        .map(|(name, value)| format!(" {}", jsx_attribute(name, value)))
        .collect();
    Ok(Patch::insert(&call.file, ranges.name_range.end, attributes))
}

/// Fails when two patches of one file meet: each range must stand apart from the others, so
/// the change applies in any order.
fn apart(patches: &[Patch]) -> Result<(), EditError> {
    let mut sorted: Vec<&Patch> = patches.iter().collect();
    sorted.sort_by(|a, b| a.file.cmp(&b.file).then(a.range.start.cmp(&b.range.start)));
    for pair in sorted.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a.file == b.file && (a.range.end > b.range.start || a.range.start == b.range.start) {
            return fail(format!(
                "{}: two of the props are written at one place of the source",
                a.file
            ));
        }
    }
    Ok(())
}
