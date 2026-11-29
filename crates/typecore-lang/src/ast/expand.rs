//! A call of a function component replaced with the JSX it evaluated to.

use std::collections::BTreeSet;

use typecore_author::edit::{self, Patch, import_name, relative_specifier};
use typecore_author::{element_at, index, resolve_import};
use typecore_doc::Files;
use typecore_registry::{Child, Node, Source};

use super::ops::{failed, node_named};
use super::{Target, text};
use crate::{ProductLang, QueryError};

/// Where a call is written, compared by its start.
fn same(a: &Source, b: &Source) -> bool {
    a.file == b.file && a.line == b.line && a.column == b.column
}

/// What tells one run of a call from another: the calls from it outward and the `map`
/// items around them.
type Instance = (Vec<(String, u32, u32)>, Vec<Vec<usize>>);

/// The run of `call` a node was built in, when it was built in one, and the call's site.
fn instance(node: &Node, call: &Source) -> Option<(usize, Instance)> {
    let site = node.call_stack.iter().position(|c| same(c, call))?;
    let calls = node.call_stack[site..]
        .iter()
        .map(|c| (c.file.clone(), c.line, c.column))
        .collect();
    let items = node.map_items.iter().skip(site + 1).cloned().collect();
    Some((site, (calls, items)))
}

/// The nodes each run of `call` evaluated to, in tree order: the topmost nodes of the run.
fn runs<'t>(
    node: &'t Node,
    call: &Source,
    parent: Option<&Instance>,
    out: &mut Vec<(Instance, Vec<&'t Node>)>,
) {
    let own = instance(node, call);
    if let Some((_, run)) = &own
        && parent != Some(run)
    {
        match out.iter_mut().find(|(r, _)| r == run) {
            Some((_, roots)) => roots.push(node),
            None => out.push((run.clone(), vec![node])),
        }
    }
    let inner = own.map(|(_, run)| run);
    for c in &node.children {
        if let Child::Node(n) = c {
            runs(n, call, inner.as_ref(), out);
        }
    }
}

/// The JSX one run of a call evaluated to, and the components it names. A node of the run
/// written outside the call's function (children the call passed in) is written as its
/// source says.
fn printed(
    product: &dyn ProductLang,
    files: &Files,
    roots: &[&Node],
    run: &Instance,
    call: &Source,
) -> (String, BTreeSet<String>) {
    let verbatim = |n: &Node| -> Option<String> {
        if instance(n, call).is_some_and(|(_, r)| r == *run) {
            return None;
        }
        let at = n.source.as_ref()?;
        let source = text(product, files, &at.file).ok()?;
        let ranges = element_at(&at.file, source, at).ok()??;
        Some(edit::lifted(source, &ranges.range))
    };
    let mut used = BTreeSet::new();
    let parts: Vec<String> = roots
        .iter()
        .map(|r| {
            let (jsx, names) = product.print_element(r, &verbatim);
            used.extend(names);
            jsx
        })
        .collect();
    let jsx = if parts.len() == 1 {
        parts.into_iter().next().unwrap_or_default()
    } else {
        let body: Vec<String> = parts
            .iter()
            .map(|p| format!("  {}", p.replace('\n', "\n  ")))
            .collect();
        format!("<>\n{}\n</>", body.join("\n"))
    };
    (jsx, used)
}

/// The patches that replace the call `call` names with the JSX it evaluated to: the
/// printed tree of the nodes it built, with the values they were given and children the call
/// passed in as they were written. A call whose runs (in a `map` callback, or inside a
/// component called more than once) built different trees has no one JSX to put in its place
/// and answers an error; runs that built the same tree take it, in the callback too. The call's
/// module imports each component the JSX names that it does not bind, from where the
/// component's module imports it.
pub(super) fn expand(
    product: &dyn ProductLang,
    files: &Files,
    tree: Option<&Node>,
    call: &Target,
) -> Result<Vec<Patch>, QueryError> {
    let call = match call {
        Target::Path { .. } => node_named(tree, call)?
            .call_stack
            .first()
            .cloned()
            .ok_or_else(|| {
                QueryError::edit("the element was built in no function component call".into())
            })?,
        Target::At { file, line, column } => Source {
            file: file.clone(),
            line: *line,
            column: *column,
            end_line: *line,
            end_column: *column,
        },
    };
    let Some(tree) = tree else {
        return Err(QueryError::edit(
            "the document did not evaluate, so the call's result is unknown".into(),
        ));
    };
    let mut found = Vec::new();
    runs(tree, &call, None, &mut found);
    let mut texts = found
        .iter()
        .map(|(run, roots)| printed(product, files, roots, run, &call));
    let Some((jsx, used)) = texts.next() else {
        return Err(QueryError::edit(format!("{call}: the call built nothing")));
    };
    if texts.any(|(other, _)| other != jsx) {
        return Err(QueryError::edit(format!(
            "{call}: the call runs more than once (in a `map` callback or a component called more than once) and builds different elements each time"
        )));
    }
    let source = text(product, files, &call.file)?;
    let ranges = element_at(&call.file, source, &call)
        .map_err(|ds| QueryError::edit(ds.first().map(ToString::to_string).unwrap_or_default()))?
        .ok_or_else(|| QueryError::edit(format!("no call element starts at {call}")))?;
    let indent = {
        let start = source[..ranges.range.start]
            .rfind('\n')
            .map_or(0, |i| i + 1);
        let line = &source[start..];
        line[..line.len() - line.trim_start_matches([' ', '\t']).len()].to_string()
    };
    let replaced = edit::reindent(&jsx, &indent);
    let mut patches = vec![Patch::new(&call.file, ranges.range.clone(), replaced)];
    patches.extend(imports(product, files, tree, &call, &used)?);
    Ok(patches)
}

/// The imports the call's module needs for the components `used` that it does not bind,
/// each taken from a module of the call's result that imports it.
fn imports(
    product: &dyn ProductLang,
    files: &Files,
    tree: &Node,
    call: &Source,
    used: &BTreeSet<String>,
) -> Result<Vec<Patch>, QueryError> {
    let source = text(product, files, &call.file)?;
    let own = index(&call.file, source, product.author())
        .map_err(|ds| QueryError::edit(ds.first().map(ToString::to_string).unwrap_or_default()))?;
    let bound = |name: &str| {
        own.imports.iter().any(|i| i.local == name)
            || own
                .components
                .iter()
                .any(|c| c.name.as_deref() == Some(name))
    };
    // The modules the call's result was written in.
    let mut written: BTreeSet<String> = BTreeSet::new();
    collect_files(tree, call, &mut written);
    let mut out = Vec::new();
    for name in used.iter().filter(|n| !bound(n)) {
        let from = written.iter().find_map(|file| {
            let source = text(product, files, file).ok()?;
            let index = index(file, source, product.author()).ok()?;
            index
                .imports
                .iter()
                .find(|i| i.local == *name && i.imported.as_deref() == Some(name.as_str()))
                .map(|i| (file.clone(), i.specifier.clone()))
        });
        let Some((file, specifier)) = from else {
            return Err(QueryError::edit(format!(
                "`{name}` is imported by no module of the call's result, so the call's module cannot import it"
            )));
        };
        let exists = |c: &str| files.contains_key(c);
        let specifier = match resolve_import(&file, &specifier, exists) {
            Some(target) => relative_specifier(&call.file, &target),
            None => specifier,
        };
        let target = resolve_import(&call.file, &specifier, exists);
        let names = |s: &str| {
            s == specifier || (target.is_some() && resolve_import(&call.file, s, exists) == target)
        };
        if let Some(p) =
            import_name(&call.file, source, name, &specifier, &names).map_err(failed)?
        {
            out.push(p);
        }
    }
    Ok(out)
}

fn collect_files(node: &Node, call: &Source, out: &mut BTreeSet<String>) {
    if node.call_stack.iter().any(|c| same(c, call))
        && let Some(at) = &node.source
    {
        out.insert(at.file.clone());
    }
    for c in &node.children {
        if let Child::Node(n) = c {
            collect_files(n, call, out);
        }
    }
}
