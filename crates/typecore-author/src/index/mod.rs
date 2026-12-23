//! The structure index of one module (`docs/design/agent-authoring.md`, language server,
//! document model): every JSX element of its source with its ranges, the element whose
//! children hold it, and what its tag names, read from one parse.
//!
//! A tag names a component of the product's components package by the name it was imported
//! as (`import { Card as C }` makes `<C>` a `Card`, and a namespace import makes `<K.Card>`
//! one), a function component of the document, an intrinsic element, or something the index
//! cannot follow. A function component whose body returns one JSX element is recorded with
//! that root, and with the element whose children hold its one `{children}` expression,
//! since what a call of it takes as children is what that element takes.

use std::ops::Range;

use oxc::allocator::Allocator;
use oxc::ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, Function,
    ImportDeclarationSpecifier, Statement, VariableDeclaration,
};
use oxc::ast_visit::Visit;
use oxc::parser::Parser;
use oxc::semantic::SemanticBuilder;
use oxc::span::{SourceType, Span};
use typecore_registry::{Code, Diagnostic, Source};

use crate::find::{ElementRanges, Value, value};
use crate::library::Product;
#[cfg(doc)]
use crate::library::ProductLibrary;
use crate::syntax;
use crate::work::parsing;

mod collect;
mod components;
mod marks;
mod module;
mod patched;
mod spliced;

use collect::Collect;
use components::{arrow, arrows, function};
pub use marks::{KeptMarks, Mark, MarkKind, SourceMarks};
pub use module::IndexedModule;

/// One module's JSX elements and function components.
#[derive(Debug, Clone, PartialEq)]
pub struct StructureIndex {
    /// Every JSX element, in source order: an element comes before those inside it.
    pub elements: Vec<IndexedElement>,
    /// The function components declared at the top level of the module.
    pub components: Vec<FunctionComponent>,
    /// The module's import bindings.
    pub imports: Vec<ImportBinding>,
    /// The module's top-level declarations, in source order.
    pub declarations: Vec<TopDeclaration>,
}

/// A top-level declaration: a function, a `const` binding or the default export, which a
/// provenance key's first step names.
#[derive(Debug, Clone, PartialEq)]
pub struct TopDeclaration {
    /// `default` for an `export default`, the declared name otherwise.
    pub name: String,
    /// The whole declaration.
    pub range: Range<usize>,
    /// The bound value as written, for a binding; none for a function.
    pub value: Option<Value>,
}

/// One JSX element of a module.
#[derive(Debug, Clone, PartialEq)]
pub struct IndexedElement {
    pub ranges: ElementRanges,
    /// The element whose children hold this one, through fragments and `{...}` expressions
    /// (`{items.map(i => <P/>)}`); none for an element no other holds and for one given as
    /// a prop value.
    pub parent: Option<usize>,
    /// Whether the element is given as a prop value of an element around it
    /// (`icon={<Shape/>}`).
    pub in_prop: bool,
    pub tag: Tag,
    /// Whether the tag is a component a paragraph takes as a child: a run
    /// ([`ProductLibrary::paragraph_runs`]).
    pub paragraph_run: bool,
    /// Whether the tag is a component that takes a run as a child
    /// ([`ProductLibrary::run_parents`]).
    pub takes_runs: bool,
}

/// What an element's tag names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tag {
    /// A component of the product's components package or one of its entries, by its exported
    /// name.
    Runtime(String),
    /// A function component declared in this module, by its local name.
    Local(String),
    /// A binding imported from another module: the specifier as written and the exported
    /// name (`None`: the default export).
    Imported {
        specifier: String,
        name: Option<String>,
    },
    /// An intrinsic element (`<div>`, `<p:sp>`).
    Intrinsic(String),
    /// A name the index does not follow: a parameter, a computed value, a global.
    Opaque,
}

/// A function component declared at the top level of a module.
#[derive(Debug, Clone, PartialEq)]
pub struct FunctionComponent {
    /// Its local name; none for an anonymous default export.
    pub name: Option<String>,
    /// The names it is exported as, `default` for the default export.
    pub exported: Vec<String>,
    /// The whole declaration.
    pub range: Range<usize>,
    /// The element its body returns, where it returns one JSX element.
    pub root: Option<usize>,
    /// The element whose children hold its `{children}` expression, where it has exactly
    /// one.
    pub children: Option<usize>,
}

/// One import binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportBinding {
    pub local: String,
    /// The exported name; `None` for a default import, `*` for a namespace import.
    pub imported: Option<String>,
    pub specifier: String,
    /// The whole import declaration.
    pub range: Range<usize>,
}

impl StructureIndex {
    /// The innermost element whose children range holds `offset`, the parent a child
    /// written there goes to. An offset inside the opening tag of an element held there
    /// (its prop values) has no such parent and answers none.
    pub fn parent_at(&self, offset: usize) -> Option<usize> {
        let mut best: Option<usize> = None;
        for (i, e) in self.elements.iter().enumerate() {
            if !e.ranges.range.contains(&offset) && e.ranges.range.end != offset {
                continue;
            }
            let in_children = e
                .ranges
                .children
                .as_ref()
                .is_some_and(|c| c.start <= offset && offset <= c.end);
            let inside = e.ranges.range.start < offset && offset < e.ranges.range.end;
            if !inside {
                continue;
            }
            if in_children {
                best = Some(i);
            } else {
                // Inside the tags of an element: what is written there is not a child of
                // the elements around it.
                best = None;
            }
        }
        best
    }

    /// The element whose tag name range holds `offset`.
    pub fn element_named_at(&self, offset: usize) -> Option<usize> {
        self.elements
            .iter()
            .position(|e| e.ranges.name_range.start <= offset && offset <= e.ranges.name_range.end)
    }

    /// The element starting at byte `start`.
    pub fn element_starting_at(&self, start: usize) -> Option<usize> {
        self.elements
            .iter()
            .position(|e| e.ranges.range.start == start)
    }

    /// The function component named `name` locally, or exported as `name` where
    /// `exported` is set.
    pub fn component(&self, name: &str, exported: bool) -> Option<&FunctionComponent> {
        self.components.iter().find(|c| {
            if exported {
                c.exported.iter().any(|e| e == name)
            } else {
                c.name.as_deref() == Some(name)
            }
        })
    }
}

/// The structure index of `source`, the module at document path `path`, whose extension gives
/// its source type. A source that does not parse answers its `syntax` diagnostics.
pub fn index(
    path: &str,
    source: &str,
    product: Product,
) -> Result<StructureIndex, Vec<Diagnostic>> {
    let source_type = SourceType::from_path(path).map_err(|e| {
        vec![
            Diagnostic::new(Code::Syntax, e.to_string()).at(Some(Source {
                file: path.to_string(),
                line: 1,
                column: 1,
                end_line: 1,
                end_column: 1,
            })),
        ]
    })?;
    parsing(source);
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();
    let errors = syntax(path, source, &parsed.diagnostics);
    if !errors.is_empty() {
        return Err(errors);
    }
    let program = &parsed.program;
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let mut collect = Collect {
        source,
        product,
        scoping: semantic.scoping(),
        semantic: &semantic,
        elements: Vec::new(),
        children_exprs: Vec::new(),
        stack: Vec::new(),
    };
    collect.visit_program(program);
    let Collect {
        elements,
        children_exprs,
        ..
    } = collect;

    let mut imports = Vec::new();
    let mut components = Vec::new();
    let mut exports: Vec<(String, String)> = Vec::new();
    let mut declarations = Vec::new();
    for statement in &program.body {
        declarations.extend(top_declarations(statement));
        match statement {
            Statement::ImportDeclaration(i) => {
                for s in i.specifiers.iter().flatten() {
                    let (local, imported) = match s {
                        ImportDeclarationSpecifier::ImportSpecifier(s) => (
                            s.local.name.to_string(),
                            Some(s.imported.name().to_string()),
                        ),
                        ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                            (s.local.name.to_string(), None)
                        }
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                            (s.local.name.to_string(), Some("*".to_string()))
                        }
                    };
                    imports.push(ImportBinding {
                        local,
                        imported,
                        specifier: i.source.value.to_string(),
                        range: i.span.start as usize..i.span.end as usize,
                    });
                }
            }
            Statement::FunctionDeclaration(f) => {
                components.extend(function(f, &elements, &children_exprs, Vec::new()));
            }
            Statement::VariableDeclaration(list) => {
                components.extend(arrows(list, &elements, &children_exprs, false));
            }
            Statement::ExportDeclaration(e) => match &e.declaration {
                Declaration::FunctionDeclaration(f) => {
                    let name = f.id.as_ref().map(|i| i.name.to_string());
                    components.extend(function(
                        f,
                        &elements,
                        &children_exprs,
                        name.into_iter().collect(),
                    ));
                }
                Declaration::VariableDeclaration(list) => {
                    components.extend(arrows(list, &elements, &children_exprs, true));
                }
                _ => {}
            },
            Statement::ExportNamedDeclaration(e) => {
                for s in &e.specifiers {
                    exports.push((s.local.name().to_string(), s.exported.name().to_string()));
                }
            }
            Statement::ExportDefaultDeclaration(e) => match &e.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                    components.extend(function(
                        f,
                        &elements,
                        &children_exprs,
                        vec!["default".to_string()],
                    ));
                }
                ExportDefaultDeclarationKind::ArrowFunctionExpression(a) => {
                    components.push(arrow(
                        a,
                        None,
                        vec!["default".to_string()],
                        &elements,
                        &children_exprs,
                    ));
                }
                ExportDefaultDeclarationKind::Identifier(id) => {
                    exports.push((id.name.to_string(), "default".to_string()));
                }
                _ => {}
            },
            _ => {}
        }
    }
    for (local, exported) in exports {
        if let Some(c) = components
            .iter_mut()
            .find(|c| c.name.as_deref() == Some(local.as_str()))
        {
            c.exported.push(exported);
        }
    }
    Ok(StructureIndex {
        elements,
        components,
        imports,
        declarations,
    })
}

/// The declarations a top-level statement makes.
fn top_declarations(statement: &Statement<'_>) -> Vec<TopDeclaration> {
    let span = |s: Span| s.start as usize..s.end as usize;
    let bindings = |list: &VariableDeclaration<'_>| -> Vec<TopDeclaration> {
        list.declarations
            .iter()
            .filter_map(|d| match &d.id {
                BindingPattern::BindingIdentifier(id) => Some(TopDeclaration {
                    name: id.name.to_string(),
                    range: span(d.span),
                    value: d.init.as_ref().map(value),
                }),
                _ => None,
            })
            .collect()
    };
    let function = |f: &Function<'_>, name: Option<String>| {
        name.or_else(|| f.id.as_ref().map(|i| i.name.to_string()))
            .map(|name| TopDeclaration {
                name,
                range: span(f.span),
                value: None,
            })
    };
    match statement {
        Statement::FunctionDeclaration(f) => function(f, None).into_iter().collect(),
        Statement::VariableDeclaration(list) => bindings(list),
        Statement::ExportDeclaration(e) => match &e.declaration {
            Declaration::FunctionDeclaration(f) => function(f, None).into_iter().collect(),
            Declaration::VariableDeclaration(list) => bindings(list),
            _ => Vec::new(),
        },
        Statement::ExportDefaultDeclaration(e) => {
            let name = Some("default".to_string());
            match &e.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                    function(f, name).into_iter().collect()
                }
                kind => match kind.as_expression() {
                    Some(expression) => vec![TopDeclaration {
                        name: "default".to_string(),
                        range: span(e.span),
                        value: Some(value(expression)),
                    }],
                    None => Vec::new(),
                },
            }
        }
        _ => Vec::new(),
    }
}

/// What an import path leaves out of the path of the module it resolves to, tried in this order
/// after the path as written: a module extension, or the name of an index module.
const LEFT_OUT: &[&str] = &[".tsx", ".ts", ".jsx", ".js", "/index.tsx", "/index.ts"];

/// The document path a relative import of the module at `from` names, as the script host
/// resolves it: the path itself, then with each module extension, then its index module,
/// the first that `exists`. A specifier that is not relative, or that leaves the document,
/// names none.
pub fn resolve_import(
    from: &str,
    specifier: &str,
    exists: impl Fn(&str) -> bool,
) -> Option<String> {
    resolve_import_path(&import_path(from, specifier)?, exists)
}

/// The path from the document folder that a relative import of the module at `from` writes, no
/// extension tried: which module it is depends on the modules the document holds
/// ([`resolve_import_path`]). A specifier that is not relative, or that leaves the document,
/// writes none.
pub fn import_path(from: &str, specifier: &str) -> Option<String> {
    if !specifier.starts_with("./") && !specifier.starts_with("../") {
        return None;
    }
    let dir = from.rsplit_once('/').map_or("", |(d, _)| d);
    let joined = format!("{dir}/{specifier}");
    let mut parts: Vec<&str> = Vec::new();
    for seg in joined.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    Some(parts.join("/"))
}

/// The module the import path `written` ([`import_path`]) resolves to among those that
/// `exists`.
pub fn resolve_import_path(written: &str, exists: impl Fn(&str) -> bool) -> Option<String> {
    std::iter::once("")
        .chain(LEFT_OUT.iter().copied())
        .map(|left_out| format!("{written}{left_out}"))
        .find(|path| exists(path))
}

/// The import paths that can resolve to the module at `path` ([`resolve_import_path`]): the
/// path itself, and the path without what an import may leave out of it.
pub fn import_paths_of(path: &str) -> impl Iterator<Item = &str> {
    std::iter::once(path).chain(
        LEFT_OUT
            .iter()
            .filter_map(move |left_out| path.strip_suffix(left_out)),
    )
}

#[cfg(test)]
mod tests;
