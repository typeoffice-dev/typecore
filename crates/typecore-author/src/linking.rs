//! What a transformed module imports, and which of its imports it uses only in elements: as the
//! type a JSX runtime call is made with (`jsxDEV(Card, …)`) or as a child written directly in
//! one. Such a module evaluates to the same tree whatever its import is bound to, apart from the
//! calls made with that function and the places that element stands at, so the evaluator can
//! bring those to what a module run again exports in place of running the importer again
//! (`docs/design/architecture.md`, 「빠른 경로」).

use std::collections::{BTreeMap, BTreeSet};

use oxc::allocator::Allocator;
use oxc::ast::AstKind;
use oxc::ast::ast::{
    CallExpression, Expression, ImportDeclarationSpecifier, ModuleDeclaration, Statement,
};
use oxc::parser::Parser;
use oxc::semantic::{AstNodes, NodeId, SemanticBuilder, SymbolId};
use oxc::span::SourceType;

/// The JSX runtime modules whose calls take an element type first.
const RUNTIMES: &[&str] = &["/jsx-dev-runtime", "/jsx-runtime"];

/// The specifiers of the import declarations of `js`, a transformed module at `path`, whose
/// every binding is used only as the element type of a JSX runtime call. A specifier also
/// named by a re-export, or imported as a namespace, is left out; so is every specifier of a
/// module that does not parse.
pub fn element_type_imports(path: &str, js: &str) -> BTreeSet<String> {
    imports_used_only(path, js, Use::ElementType)
}

/// The specifiers of the import declarations of `js`, a transformed module at `path`, whose
/// every binding is used only as the element type of a JSX runtime call or as a child written
/// directly in a JSX element (`{slide}` among the children of a tag): the `children` of the props
/// a JSX runtime call is made with is the binding or an array holding it. Such a module evaluates
/// to the same tree whatever element its import is bound to, apart from the places the binding
/// stands at, so the evaluator can put the new element of a module run again in those places in
/// place of running the importer again. A specifier also named by a re-export, or imported as a
/// namespace, is left out; so is every specifier of a module that does not parse.
pub fn child_value_imports(path: &str, js: &str) -> BTreeSet<String> {
    imports_used_only(path, js, Use::ChildValue)
}

/// How an import's binding is used.
#[derive(Clone, Copy)]
enum Use {
    ElementType,
    ChildValue,
}

/// The specifiers `js`, a transformed module at `path`, imports or exports again from, each once
/// and in the order they are written, which is the order an engine evaluates the modules they
/// name in. None for a module that does not parse.
pub fn module_imports(path: &str, js: &str) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, js, module_type(path)).parse();
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        return Vec::new();
    }
    let mut seen = BTreeSet::new();
    parsed
        .program
        .body
        .iter()
        .filter_map(|statement| statement.as_module_declaration()?.source())
        .map(|source| source.value.as_str())
        .filter(|specifier| seen.insert(*specifier))
        .map(str::to_string)
        .collect()
}

/// How a transformed module at `path` is parsed.
fn module_type(path: &str) -> SourceType {
    SourceType::from_path(path)
        .unwrap_or_default()
        .with_module(true)
}

fn imports_used_only(path: &str, js: &str, only: Use) -> BTreeSet<String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, js, module_type(path)).parse();
    if parsed.fatal_error || !parsed.diagnostics.is_empty() {
        return BTreeSet::new();
    }
    let program = allocator.alloc(parsed.program);
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let scoping = semantic.scoping();
    // The bindings each specifier gives, and the specifiers that cannot be taken.
    let mut bindings: BTreeMap<String, Vec<SymbolId>> = BTreeMap::new();
    let mut refused: BTreeSet<String> = BTreeSet::new();
    let mut runtime_calls: Vec<SymbolId> = Vec::new();
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(i) => {
                let specifier = i.source.value.to_string();
                let runtime = RUNTIMES.iter().any(|r| specifier.ends_with(r));
                for s in i.specifiers.iter().flatten() {
                    let local = match s {
                        ImportDeclarationSpecifier::ImportSpecifier(s) => &s.local,
                        ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => &s.local,
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => {
                            refused.insert(specifier.clone());
                            continue;
                        }
                    };
                    let symbol = local.symbol_id();
                    if runtime {
                        runtime_calls.push(symbol);
                    }
                    bindings.entry(specifier.clone()).or_default().push(symbol);
                }
            }
            _ => {
                if let Some(ModuleDeclaration::ExportAllDeclaration(e)) =
                    statement.as_module_declaration()
                {
                    refused.insert(e.source.value.to_string());
                }
                if let Some(ModuleDeclaration::ExportFromDeclaration(e)) =
                    statement.as_module_declaration()
                {
                    refused.insert(e.source.value.to_string());
                }
            }
        }
    }
    let is_runtime_call = |call: &CallExpression| -> bool {
        let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
            return false;
        };
        scoping
            .get_reference(callee.reference_id())
            .symbol_id()
            .is_some_and(|s| runtime_calls.contains(&s))
    };
    // How many times each binding is used in the way `only` names.
    let mut used: BTreeMap<SymbolId, usize> = BTreeMap::new();
    let nodes = semantic.nodes();
    for node in nodes.iter() {
        let AstKind::CallExpression(call) = node.kind() else {
            continue;
        };
        if !is_runtime_call(call) {
            continue;
        }
        let Some(Expression::Identifier(first)) =
            call.arguments.first().and_then(|a| a.as_expression())
        else {
            continue;
        };
        if let Some(symbol) = scoping.get_reference(first.reference_id()).symbol_id() {
            *used.entry(symbol).or_default() += 1;
        }
    }
    if matches!(only, Use::ChildValue) {
        for symbol in bindings.values().flatten() {
            let placed = scoping
                .get_resolved_reference_ids(*symbol)
                .iter()
                .filter(|reference| {
                    let at = scoping.get_reference(**reference).node_id();
                    is_direct_child(nodes, at, &is_runtime_call)
                })
                .count();
            *used.entry(*symbol).or_default() += placed;
        }
    }
    bindings
        .into_iter()
        .filter(|(specifier, symbols)| {
            !refused.contains(specifier)
                && !RUNTIMES.iter().any(|r| specifier.ends_with(r))
                && symbols.iter().all(|symbol| {
                    scoping.get_resolved_reference_ids(*symbol).len()
                        == used.get(symbol).copied().unwrap_or(0)
                })
        })
        .map(|(specifier, _)| specifier)
        .collect()
}

/// Whether the identifier reference at `at` is the `children` of the props a JSX runtime call
/// is made with, or an element of the array that is.
fn is_direct_child(
    nodes: &AstNodes<'_>,
    at: NodeId,
    is_runtime_call: &dyn Fn(&CallExpression) -> bool,
) -> bool {
    let mut property = nodes.parent_id(at);
    if matches!(nodes.kind(property), AstKind::ArrayExpression(_)) {
        property = nodes.parent_id(property);
    }
    let AstKind::ObjectProperty(prop) = nodes.kind(property) else {
        return false;
    };
    if prop.computed || prop.key.static_name().as_deref() != Some("children") {
        return false;
    }
    let object = nodes.parent_id(property);
    let AstKind::ObjectExpression(props) = nodes.kind(object) else {
        return false;
    };
    let AstKind::CallExpression(call) = nodes.parent_kind(object) else {
        return false;
    };
    is_runtime_call(call)
        && call
            .arguments
            .get(1)
            .and_then(|a| a.as_expression())
            .is_some_and(
                |a| matches!(a, Expression::ObjectExpression(o) if std::ptr::eq(&**o, props)),
            )
}
