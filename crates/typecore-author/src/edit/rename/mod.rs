//! A binding renamed with its uses: in its module, and where it is exported under its own
//! name, in the document modules that import it.

use std::ops::Range;

use oxc::ast::AstKind;
use oxc::ast::ast::{
    BindingPattern, Declaration, ImportDeclarationSpecifier, JSXElementName, ModuleExportName,
    Statement,
};
use oxc::semantic::{Semantic, SymbolId};
use oxc::span::{GetSpan, Span};

use super::{EditError, Patch, fail, is_identifier, parsed};
use crate::index::resolve_import;
use crate::strings::module_strings;

/// One place a binding's name is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    /// The document path of the module.
    pub file: String,
    /// The name as written.
    pub range: Range<usize>,
    /// Whether the name also stands for a key or an exported name there (`{ fill }`,
    /// `export { fill }`), which keeps its old spelling when the binding is renamed.
    pub keyed: bool,
    pub kind: OccurrenceKind,
}

/// What an occurrence of a binding's name is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OccurrenceKind {
    /// Where it is bound.
    Declaration,
    /// An import or re-export of it.
    Import,
    /// A use of its value.
    Reference,
    /// The closing tag of an element whose opening tag uses it.
    ClosingTag,
}

fn range(span: Span) -> Range<usize> {
    span.start as usize..span.end as usize
}

/// What a module says about the symbol named at an offset.
struct Found {
    occurrences: Vec<Occurrence>,
    /// The name the module exports the symbol under its own name, if it does.
    exported: Option<String>,
    /// A named import of a document module the symbol is bound by, not aliased: the specifier
    /// and the imported name, so the rename belongs to the exporting module.
    imported_from: Option<String>,
    /// An import of a package, which a document cannot rename.
    package: bool,
    /// Bindings of the new name the rename would collide with.
    collides: bool,
}

/// The symbol whose binding or reference is written at `offset`.
fn symbol_at(semantic: &Semantic<'_>, offset: usize) -> Option<SymbolId> {
    let scoping = semantic.scoping();
    let inside = |s: Span| s.start as usize <= offset && offset <= s.end as usize;
    semantic.nodes().iter().find_map(|n| match n.kind() {
        AstKind::BindingIdentifier(b) if inside(b.span) => b.symbol_id.get(),
        AstKind::IdentifierReference(r) if inside(r.span) => r
            .reference_id
            .get()
            .and_then(|id| scoping.get_reference(id).symbol_id()),
        _ => None,
    })
}

/// The occurrences of `symbol` in one module, and what the module says of it.
fn occurrences_of(
    path: &str,
    semantic: &Semantic<'_>,
    symbol: SymbolId,
    new_name: Option<&str>,
) -> Found {
    let scoping = semantic.scoping();
    let nodes = semantic.nodes();
    let name = scoping.symbol_name(symbol).to_string();
    let mut out = Vec::new();
    let declaration = scoping.symbol_declaration(symbol);
    let decl_span = scoping.symbol_span(symbol);
    // A shorthand binding property (`{ fill }` or `{ fill = 1 }` in a pattern) keeps its key.
    let keyed_binding = nodes.iter().any(|n| match n.kind() {
        AstKind::BindingIdentifier(b) if b.span == decl_span => {
            let mut up = nodes.ancestors(n.id());
            match up.next().map(|a| a.kind()) {
                Some(AstKind::BindingProperty(p)) => p.shorthand,
                Some(AstKind::AssignmentPattern(_)) => {
                    matches!(up.next().map(|a| a.kind()), Some(AstKind::BindingProperty(p)) if p.shorthand)
                }
                _ => false,
            }
        }
        _ => false,
    });
    let mut imported_from = None;
    let mut package = false;
    let parent = nodes.parent_kind(declaration);
    match (nodes.kind(declaration), parent) {
        (AstKind::ImportSpecifier(s), AstKind::ImportDeclaration(i)) => {
            let specifier = i.source.value.to_string();
            let aliased = s.local.name != s.imported.name();
            if !specifier.starts_with('.') {
                package = !aliased;
            } else if !aliased {
                imported_from = Some(specifier);
            }
        }
        (AstKind::ImportDefaultSpecifier(_) | AstKind::ImportNamespaceSpecifier(_), _) => {}
        _ => {}
    }
    let kind = match nodes.kind(declaration) {
        AstKind::ImportSpecifier(_)
        | AstKind::ImportDefaultSpecifier(_)
        | AstKind::ImportNamespaceSpecifier(_) => OccurrenceKind::Import,
        _ => OccurrenceKind::Declaration,
    };
    out.push(Occurrence {
        file: path.to_string(),
        range: range(decl_span),
        keyed: keyed_binding,
        kind,
    });
    let exported_declaration = |id| matches!(nodes.kind(id), AstKind::ExportDeclaration(_));
    let mut exported = match nodes.kind(declaration) {
        AstKind::VariableDeclarator(_) => {
            exported_declaration(nodes.parent_id(nodes.parent_id(declaration)))
        }
        AstKind::Function(_) | AstKind::Class(_) => {
            exported_declaration(nodes.parent_id(declaration))
        }
        _ => false,
    }
    .then(|| name.clone());
    let mut reference_spans: Vec<Span> = Vec::new();
    for reference in scoping.get_resolved_references(symbol) {
        let node = reference.node_id();
        let span = nodes.kind(node).span();
        reference_spans.push(span);
        let keyed = match nodes.parent_kind(node) {
            AstKind::ObjectProperty(p) => p.shorthand,
            AstKind::ExportSpecifier(s) => {
                let same = s.local.name() == s.exported.name();
                if same {
                    exported = Some(name.clone());
                }
                // `export { fill }` exports the new name; importers follow it.
                false
            }
            _ => false,
        };
        out.push(Occurrence {
            file: path.to_string(),
            range: range(span),
            keyed,
            kind: OccurrenceKind::Reference,
        });
    }
    // A closing tag names the component again.
    for n in nodes.iter() {
        if let AstKind::JSXElement(e) = n.kind()
            && let JSXElementName::IdentifierReference(open) = &e.opening_element.name
            && reference_spans.contains(&open.span)
            && let Some(closing) = &e.closing_element
            && !reference_spans.contains(&closing.name.span())
        {
            out.push(Occurrence {
                file: path.to_string(),
                range: range(closing.name.span()),
                keyed: false,
                kind: OccurrenceKind::ClosingTag,
            });
        }
    }
    let collides = new_name.is_some_and(|new| collides(semantic, symbol, new));
    Found {
        occurrences: out,
        exported,
        imported_from,
        package,
        collides,
    }
}

/// Whether naming `symbol` `new` would bind a name its scope or the scopes its references
/// stand in already see as something else, or capture a use of that name inside its scope.
fn collides(semantic: &Semantic<'_>, symbol: SymbolId, new: &str) -> bool {
    let scoping = semantic.scoping();
    let nodes = semantic.nodes();
    let home = scoping.symbol_scope_id(symbol);
    if scoping.get_binding(home, new.into()).is_some() {
        return true;
    }
    for reference in scoping.get_resolved_references(symbol) {
        let at = nodes.get_node(reference.node_id()).scope_id();
        for scope in scoping.scope_ancestors(at) {
            if scope == home {
                break;
            }
            if scoping.get_binding(scope, new.into()).is_some() {
                return true;
            }
        }
    }
    // A use of the new name inside the symbol's scope would turn into a use of the symbol.
    let inside = |node| {
        let scope = nodes.get_node(node).scope_id();
        scoping.scope_is_descendant_of(scope, home) || scope == home
    };
    for other in scoping.symbol_ids() {
        if scoping.symbol_name(other) == new
            && scoping
                .get_resolved_references(other)
                .any(|r| inside(r.node_id()))
        {
            return true;
        }
    }
    scoping
        .root_unresolved_references()
        .get(new)
        .is_some_and(|ids| {
            ids.iter()
                .any(|id| inside(scoping.get_reference(*id).node_id()))
        })
}

/// The document module an import of `specifier` in `from` names, among the modules `exists`
/// answers for.
fn target(exists: &dyn Fn(&str) -> bool, from: &str, specifier: &str) -> Option<String> {
    resolve_import(from, specifier, exists)
}

/// Every place the binding named at `offset` of `file` is written: its declaration, its
/// references, closing tags of a component, and when it is exported under its own name, the
/// imports of it in the other `modules` (document path and text) and their uses. A binding an
/// unaliased import of a document module brings in answers the exported binding's occurrences.
pub fn references(
    modules: &[(&str, &str)],
    file: &str,
    offset: usize,
) -> Result<Vec<Occurrence>, EditError> {
    let exists = |c: &str| modules.iter().any(|(p, _)| *p == c);
    Ok(gather(modules, &exists, file, offset, None)?.0)
}

/// [`references`] read in `modules` alone, a part of the document, with `exists` answering
/// whether the document holds a module at a path: imports resolve as they do over the whole
/// document. The answer is the whole document's when `modules` holds `file`, the module it imports
/// the binding from, and every module that imports from or re-exports either of them
/// ([`imported_specifiers`]).
pub fn references_among(
    modules: &[(&str, &str)],
    exists: &dyn Fn(&str) -> bool,
    file: &str,
    offset: usize,
) -> Result<Vec<Occurrence>, EditError> {
    Ok(gather(modules, exists, file, offset, None)?.0)
}

/// The specifiers the module at `path` names other modules by, as written, in no set order: its
/// imports (type imports among them), its re-exports (`export * from` among them), and its
/// `import()` expressions and types of a string. The statements [`references`] reads in the
/// other modules for the imports of a binding are among them.
pub fn imported_specifiers(path: &str, text: &str) -> Result<Vec<String>, EditError> {
    let strings = module_strings(path, text)?;
    Ok(strings.specifiers.into_iter().map(|s| s.value).collect())
}

fn source_of<'m>(modules: &[(&'m str, &'m str)], file: &str) -> Result<&'m str, EditError> {
    modules
        .iter()
        .find(|(p, _)| *p == file)
        .map(|(_, s)| *s)
        .map_or_else(
            || fail(format!("{file}: no such module in the document")),
            Ok,
        )
}

/// The occurrences and whether a new name collides anywhere on the way.
fn gather(
    modules: &[(&str, &str)],
    exists: &dyn Fn(&str) -> bool,
    file: &str,
    offset: usize,
    new_name: Option<&str>,
) -> Result<(Vec<Occurrence>, bool), EditError> {
    let source = source_of(modules, file)?;
    let found = parsed(file, source, |_, semantic| {
        symbol_at(semantic, offset).map(|s| occurrences_of(file, semantic, s, new_name))
    })?;
    let Some(found) = found else {
        return fail(format!("{file}: no binding is named at byte {offset}"));
    };
    if found.package {
        return fail(format!(
            "{file}: the name at byte {offset} is imported from a package, which the document cannot rename"
        ));
    }
    if let Some(specifier) = &found.imported_from {
        let Some(home) = target(exists, file, specifier) else {
            return fail(format!(
                "{file}: `{specifier}` names no module of the document"
            ));
        };
        let name = &source[found.occurrences[0].range.clone()];
        let home_source = source_of(modules, &home)?;
        let at = exported_at(&home, home_source, name)?;
        return gather(modules, exists, &home, at, new_name);
    }
    let mut occurrences = found.occurrences;
    let mut collision = found.collides;
    if let Some(name) = &found.exported {
        for (path, text) in modules.iter().filter(|(p, _)| *p != file) {
            let (more, clash) = importers(exists, path, text, file, name, new_name)?;
            occurrences.extend(more);
            collision |= clash;
        }
    }
    Ok((occurrences, collision))
}

/// Where `home` binds what it exports as `name`: the byte its binding's name starts at.
pub fn exported_at(home: &str, source: &str, name: &str) -> Result<usize, EditError> {
    let at = parsed(home, source, |program, _| {
        for statement in &program.body {
            match statement {
                Statement::ExportDeclaration(e) => {
                    let found = match &e.declaration {
                        Declaration::VariableDeclaration(list) => {
                            list.declarations.iter().find_map(|d| match &d.id {
                                BindingPattern::BindingIdentifier(id) if id.name == name => {
                                    Some(id.span.start as usize)
                                }
                                _ => None,
                            })
                        }
                        Declaration::FunctionDeclaration(f) => {
                            f.id.as_ref()
                                .filter(|id| id.name == name)
                                .map(|id| id.span.start as usize)
                        }
                        Declaration::ClassDeclaration(c) => {
                            c.id.as_ref()
                                .filter(|id| id.name == name)
                                .map(|id| id.span.start as usize)
                        }
                        _ => None,
                    };
                    if found.is_some() {
                        return found;
                    }
                }
                Statement::ExportNamedDeclaration(e) => {
                    for s in &e.specifiers {
                        if s.exported.name() == name
                            && let ModuleExportName::IdentifierReference(r) = &s.local
                        {
                            return Some(r.span.start as usize);
                        }
                    }
                }
                _ => {}
            }
        }
        None
    })?;
    at.map_or_else(
        || {
            fail(format!(
                "{home}: exports nothing named `{name}` from a binding of its own"
            ))
        },
        Ok,
    )
}

/// Whether `home` exports `name`: a binding of its own, or one it exports again by its name from
/// another module (`export { Card } from "./Card"`). What `export *` gives is not read.
///
/// # Errors
///
/// A module that does not parse.
pub fn exports(home: &str, source: &str, name: &str) -> Result<bool, EditError> {
    let again = parsed(home, source, |program, _| {
        program.body.iter().any(|statement| {
            let specifiers = match statement {
                Statement::ExportNamedDeclaration(e) => &e.specifiers,
                Statement::ExportFromDeclaration(e) => &e.specifiers,
                _ => return false,
            };
            specifiers.iter().any(|s| s.exported.name() == name)
        })
    })?;
    Ok(again || exported_at(home, source, name).is_ok())
}

/// The occurrences of `name` exported by `home` in the module at `path`: the imported name of
/// each import of it, and for an unaliased import its local uses too; a re-export keeps the
/// name it re-exports under.
fn importers(
    exists: &dyn Fn(&str) -> bool,
    path: &str,
    text: &str,
    home: &str,
    name: &str,
    new_name: Option<&str>,
) -> Result<(Vec<Occurrence>, bool), EditError> {
    parsed(path, text, |program, semantic| {
        let mut out = Vec::new();
        let mut clash = false;
        for statement in &program.body {
            match statement {
                Statement::ImportDeclaration(i) => {
                    if target(exists, path, &i.source.value).as_deref() != Some(home) {
                        continue;
                    }
                    for s in i.specifiers.iter().flatten() {
                        let ImportDeclarationSpecifier::ImportSpecifier(s) = s else {
                            continue;
                        };
                        if s.imported.name() != name {
                            continue;
                        }
                        if s.local.name == name && s.local.span == s.imported.span() {
                            // `{ name }`: the local binding is renamed with its uses.
                            if let Some(symbol) = s.local.symbol_id.get() {
                                let found = occurrences_of(path, semantic, symbol, new_name);
                                clash |= found.collides;
                                out.extend(found.occurrences);
                            }
                        } else {
                            out.push(Occurrence {
                                file: path.to_string(),
                                range: range(s.imported.span()),
                                keyed: false,
                                kind: OccurrenceKind::Import,
                            });
                        }
                    }
                }
                Statement::ExportFromDeclaration(e) => {
                    if target(exists, path, &e.source.value).as_deref() != Some(home) {
                        continue;
                    }
                    for s in &e.specifiers {
                        if s.local.name() == name {
                            out.push(Occurrence {
                                file: path.to_string(),
                                range: range(s.local.span()),
                                keyed: s.local.span() == s.exported.span(),
                                kind: OccurrenceKind::Import,
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        (out, clash)
    })
}

/// Renames the binding named at `offset` of `file` to `new_name` with every occurrence
/// [`references`] finds. A name that also stands for a key or an exported name keeps its old
/// spelling there (`{ fill }` becomes `{ fill: tone }`). A new name that is no identifier,
/// or that another binding already takes where the binding is seen, answers an error.
pub fn rename(
    modules: &[(&str, &str)],
    file: &str,
    offset: usize,
    new_name: &str,
) -> Result<Vec<Patch>, EditError> {
    if !is_identifier(new_name) {
        return fail(format!("`{new_name}` is not an identifier"));
    }
    let exists = |c: &str| modules.iter().any(|(p, _)| *p == c);
    let (occurrences, collision) = gather(modules, &exists, file, offset, Some(new_name))?;
    if collision {
        return fail(format!(
            "`{new_name}` already names something the renamed binding would hide or be hidden by"
        ));
    }
    let mut patches: Vec<Patch> = Vec::new();
    for o in occurrences {
        let source = source_of(modules, &o.file)?;
        let old = &source[o.range.clone()];
        let text = if o.keyed {
            format!("{old}: {new_name}")
        } else {
            new_name.to_string()
        };
        // A re-export keeps the name it re-exports under.
        let text = if o.keyed && is_reexport(source, &o.range) {
            format!("{new_name} as {old}")
        } else {
            text
        };
        let patch = Patch::new(&o.file, o.range, text);
        if !patches.contains(&patch) {
            patches.push(patch);
        }
    }
    Ok(patches)
}

/// Whether the name at `range` stands in an `export { } from` list.
fn is_reexport(source: &str, range: &Range<usize>) -> bool {
    let line_end = source[range.end..]
        .find(';')
        .map_or(source.len(), |i| range.end + i);
    let before = source[..range.start].rfind("export").unwrap_or(0);
    let statement = &source[before..line_end];
    statement.contains('}') && statement.contains(" from ") && !statement.contains('=')
}

#[cfg(test)]
mod tests;
