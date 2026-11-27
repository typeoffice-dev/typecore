//! Whether a module can write state another module's evaluation reads, read from its source
//! before it is evaluated (`docs/design/architecture.md`, 「빠른 경로」).
//!
//! A module's instance depends only on its source and on the instances of the modules it
//! imports when no evaluation writes anything that outlives it outside what it created itself.
//! The writes that could are found by where they land, not by what they do:
//!
//! - a binding written from inside a function other than the one declaring it (a module's
//!   `let` changed by a function another module calls, a counter a returned closure keeps),
//!   or a name no declaration binds;
//! - an object changed (a property assigned, updated or deleted, an array or collection
//!   method that changes its receiver, `Object.assign` and its kin) unless it is held by a
//!   `const` or never-reassigned `let` of the same function initialised to a literal object,
//!   array, function or builtin collection, or is such a literal itself, or is `this` in a
//!   class constructor;
//! - `import.meta`, `eval` and the `Function` constructor, whose effect the source does not show.
//!
//! The rules answer for every module of a document, not only the authored ones: a write they do
//! not clear makes the module stateful even where it is harmless (a callback adding to its
//! caller's local array), and a stateful module makes the document evaluate every module anew.

use oxc::allocator::Allocator;
use oxc::ast::AstKind;
use oxc::ast::ast::{
    Argument, CallExpression, Expression, Function, IdentifierReference, ImportMeta,
    MemberExpression, NewExpression, SimpleAssignmentTarget, UnaryExpression, UnaryOperator,
    VariableDeclarationKind,
};
use oxc::ast_visit::{Visit, walk};
use oxc::diagnostics::Severity;
use oxc::parser::Parser;
use oxc::semantic::{ScopeFlags, ScopeId, Semantic, SemanticBuilder, SymbolId};
use oxc::span::{GetSpan, SourceType, Span};

use crate::position;

/// A write in a module that can change what another module's evaluation reads: where it is
/// written (one-based) and what it writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateWrite {
    pub line: u32,
    pub column: u32,
    pub what: &'static str,
}

/// Methods of the builtin arrays, typed arrays, maps and sets that change their receiver.
const CHANGING_METHODS: &[&str] = &[
    "push",
    "pop",
    "shift",
    "unshift",
    "splice",
    "sort",
    "reverse",
    "fill",
    "copyWithin",
    "set",
    "add",
    "delete",
    "clear",
];

/// Functions of `Object` and `Reflect` that change their first argument.
const CHANGING_FUNCTIONS: &[(&str, &str)] = &[
    ("Object", "assign"),
    ("Object", "defineProperty"),
    ("Object", "defineProperties"),
    ("Object", "setPrototypeOf"),
    ("Object", "freeze"),
    ("Object", "seal"),
    ("Object", "preventExtensions"),
    ("Reflect", "set"),
    ("Reflect", "defineProperty"),
    ("Reflect", "deleteProperty"),
    ("Reflect", "setPrototypeOf"),
    ("Reflect", "preventExtensions"),
];

/// Builtin constructors whose `new` gives an object nothing else holds.
const FRESH_CONSTRUCTORS: &[&str] = &["Object", "Array", "Map", "Set", "WeakMap", "WeakSet"];

/// The first write in the module at `path` holding `source` that can change what another
/// module's evaluation reads, or `None` when it has none. A source that does not parse
/// answers none: it is never evaluated. A path of no module type is answered as stateful.
pub fn module_state(path: &str, source: &str) -> Option<StateWrite> {
    let at = |span: Span, what| {
        let (line, column) = position(source, span.start as usize);
        StateWrite { line, column, what }
    };
    let Ok(source_type) = SourceType::from_path(path) else {
        return Some(at(Span::default(), "a module of no known type"));
    };
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if parsed.fatal_error
        || parsed
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    {
        return None;
    }
    let program = allocator.alloc(parsed.program);
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let mut found = Writes {
        semantic: &semantic,
        functions: Vec::new(),
        first: None,
    };
    found.bindings();
    found.visit_program(program);
    found.first.map(|(span, what)| at(span, what))
}

struct Writes<'s, 'a> {
    semantic: &'s Semantic<'a>,
    /// The scope flags of the non-arrow functions around the node visited, innermost last.
    functions: Vec<ScopeFlags>,
    /// The earliest write found.
    first: Option<(Span, &'static str)>,
}

impl<'a> Writes<'_, 'a> {
    fn found(&mut self, span: Span, what: &'static str) {
        if self.first.is_none_or(|(at, _)| span.start < at.start) {
            self.first = Some((span, what));
        }
    }

    /// The function (or the module) whose calls a binding of `scope` lives in.
    fn function_of(&self, scope: ScopeId) -> ScopeId {
        let scoping = self.semantic.scoping();
        scoping
            .scope_ancestors(scope)
            .find(|s| {
                let flags = scoping.scope_flags(*s);
                flags.is_function() || flags.is_class_static_block()
            })
            .unwrap_or_else(|| scoping.root_scope_id())
    }

    /// The function the reference `id` is written in.
    fn function_at(&self, id: &IdentifierReference<'a>) -> ScopeId {
        let reference = self.semantic.scoping().get_reference(id.reference_id());
        let node = self.semantic.nodes().get_node(reference.node_id());
        self.function_of(node.scope_id())
    }

    /// Bindings written from a function other than the one declaring them, and names no
    /// declaration binds written anywhere.
    fn bindings(&mut self) {
        let scoping = self.semantic.scoping();
        let nodes = self.semantic.nodes();
        for symbol in scoping.symbol_ids() {
            let declared = self.function_of(scoping.symbol_scope_id(symbol));
            for reference in scoping.get_resolved_references(symbol) {
                if !reference.is_write() {
                    continue;
                }
                let node = nodes.get_node(reference.node_id());
                if self.function_of(node.scope_id()) != declared {
                    self.found(
                        node.kind().span(),
                        "a binding written from a function it is not declared in",
                    );
                }
            }
        }
        for ids in scoping.root_unresolved_references().values() {
            for id in ids {
                let reference = scoping.get_reference(*id);
                if reference.is_write() {
                    let span = nodes.get_node(reference.node_id()).kind().span();
                    self.found(span, "a name no declaration binds, written");
                }
            }
        }
    }

    /// Whether changing the object `e` evaluates to, at the reference's function, changes an
    /// object nothing outside that function's call holds.
    fn own(&self, e: &Expression<'a>) -> bool {
        match e.get_inner_expression() {
            Expression::ThisExpression(_) => self
                .functions
                .last()
                .is_some_and(|flags| flags.contains(ScopeFlags::Constructor)),
            Expression::Identifier(id) => self.own_binding(id),
            other => fresh(other),
        }
    }

    /// Whether the binding `id` names holds, in the function writing through it, an object
    /// that function created: a variable of that function, never reassigned, initialised to a
    /// fresh object.
    fn own_binding(&self, id: &IdentifierReference<'a>) -> bool {
        let scoping = self.semantic.scoping();
        let Some(symbol) = scoping.get_reference(id.reference_id()).symbol_id() else {
            return false;
        };
        if self.function_of(scoping.symbol_scope_id(symbol)) != self.function_at(id)
            || scoping.symbol_is_mutated(symbol)
        {
            return false;
        }
        self.fresh_declaration(symbol)
    }

    fn fresh_declaration(&self, symbol: SymbolId) -> bool {
        let nodes = self.semantic.nodes();
        let recorded = self.semantic.scoping().symbol_declaration(symbol);
        let Some(declarator) = std::iter::once(recorded)
            .chain(nodes.ancestor_ids(recorded))
            .find(|id| matches!(nodes.kind(*id), AstKind::VariableDeclarator(_)))
        else {
            return false;
        };
        let (AstKind::VariableDeclarator(d), AstKind::VariableDeclaration(declaration)) =
            (nodes.kind(declarator), nodes.parent_kind(declarator))
        else {
            return false;
        };
        declaration.kind != VariableDeclarationKind::Var
            && d.id.get_binding_identifier().is_some()
            && d.init.as_ref().is_some_and(fresh)
    }

    /// A change to the object `object` evaluates to, at `span`.
    fn changes(&mut self, object: &Expression<'a>, span: Span, what: &'static str) {
        if !self.own(object) {
            self.found(span, what);
        }
    }

    fn member_target(&mut self, member: &MemberExpression<'a>) {
        self.changes(
            member.object(),
            member.span(),
            "a property written on an object the function did not create",
        );
    }
}

/// Whether `e` evaluates to an object nothing else holds: a literal object, array, function
/// or class, or a builtin collection made with `new`.
fn fresh(e: &Expression<'_>) -> bool {
    match e.get_inner_expression() {
        Expression::ObjectExpression(_)
        | Expression::ArrayExpression(_)
        | Expression::ArrowFunctionExpression(_)
        | Expression::FunctionExpression(_)
        | Expression::ClassExpression(_) => true,
        Expression::NewExpression(new) => fresh_constructor(new),
        _ => false,
    }
}

fn fresh_constructor(new: &NewExpression<'_>) -> bool {
    matches!(&new.callee, Expression::Identifier(id) if FRESH_CONSTRUCTORS.contains(&id.name.as_str()))
}

impl<'a> Visit<'a> for Writes<'_, 'a> {
    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        self.functions.push(flags);
        walk::walk_function(self, it, flags);
        self.functions.pop();
    }

    fn visit_simple_assignment_target(&mut self, it: &SimpleAssignmentTarget<'a>) {
        if let Some(member) = it.as_member_expression() {
            self.member_target(member);
        }
        walk::walk_simple_assignment_target(self, it);
    }

    fn visit_unary_expression(&mut self, it: &UnaryExpression<'a>) {
        if it.operator == UnaryOperator::Delete
            && let Some(member) = it.argument.get_inner_expression().as_member_expression()
        {
            self.member_target(member);
        }
        walk::walk_unary_expression(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if let Some(callee) = it.callee.get_inner_expression().as_member_expression() {
            match callee.static_property_name() {
                Some(name) if CHANGING_METHODS.contains(&name) => self.changes(
                    callee.object(),
                    it.span,
                    "a method changing an object the function did not create",
                ),
                Some("call" | "apply")
                    if callee
                        .object()
                        .get_inner_expression()
                        .as_member_expression()
                        .and_then(MemberExpression::static_property_name)
                        .is_some_and(|name| CHANGING_METHODS.contains(&name)) =>
                {
                    self.found(it.span, "a changing method called on another object")
                }
                Some(name) => {
                    let owner = match callee.object().get_inner_expression() {
                        Expression::Identifier(id) => Some(id.name.as_str()),
                        _ => None,
                    };
                    if let Some(owner) = owner
                        && CHANGING_FUNCTIONS.contains(&(owner, name))
                    {
                        match it.arguments.first().and_then(Argument::as_expression) {
                            Some(target) => self.changes(
                                target,
                                it.span,
                                "an object the function did not create, changed by Object or Reflect",
                            ),
                            None => self.found(it.span, "Object or Reflect changing an object"),
                        }
                    }
                }
                // A method named by a computed key may be any of them.
                None => self.found(it.span, "a method called by a computed name"),
            }
        }
        if let Expression::Identifier(id) = it.callee.get_inner_expression()
            && matches!(id.name.as_str(), "eval" | "Function")
            && self
                .semantic
                .scoping()
                .get_reference(id.reference_id())
                .symbol_id()
                .is_none()
        {
            self.found(it.span, "code evaluated from a string");
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_new_expression(&mut self, it: &NewExpression<'a>) {
        if let Expression::Identifier(id) = &it.callee
            && id.name == "Function"
        {
            self.found(it.span, "code evaluated from a string");
        }
        walk::walk_new_expression(self, it);
    }

    fn visit_import_meta(&mut self, it: &ImportMeta) {
        self.found(
            it.span,
            "import.meta, which names the module as it is loaded",
        );
    }
}
