//! Where a value of an evaluated node was written as a literal, when it reached the node
//! through a function component's props, a `map` callback's item or a `const` binding.
//!
//! The evaluated tree carries a node's position, the calls of the function components it
//! was built in (`call_stack`) and the item index of each `map` callback around it and
//! around each call (`map_items`). [`literal_of`] reads the sources again and follows the
//! expression written for a value back through what it names: an object or array literal,
//! a `const` binding in the module or exported by another, a parameter of the function
//! component the node was built in (to the attribute of its call), or the item parameter
//! of a `map` callback (to the item of the array it ran over, at the recorded index).
//! Whatever the path, the literal it ends at answers only when it equals the evaluated
//! value; a computed value, or a value two candidates could have come from, answers none.

use std::cell::{Cell, RefCell};
use std::marker::PhantomData;
use std::ops::{Deref, Range};

use crate::library::ProductLibrary;
use oxc::allocator::Allocator;
use oxc::ast::AstKind;
use oxc::ast::ast::{
    ArrayExpressionElement, BindingPattern, CallExpression, Declaration,
    ExportDefaultDeclarationKind, Expression, IdentifierReference, JSXAttributeItem,
    JSXAttributeName, JSXAttributeValue, JSXChild, JSXElement, JSXElementName, JSXExpression,
    JSXOpeningElement, ObjectPropertyKind, Program, PropertyKey, Statement, UnaryOperator,
};
use oxc::parser::Parser;
use oxc::semantic::{NodeId, Semantic, SemanticBuilder};
use oxc::span::{GetSpan, SourceType, Span};
use typecore_registry::{Child, Diagnostic, Node, Prop, Source};

use crate::find::{Literal, offset};
use crate::syntax;

mod calls;
mod edits;
mod element;
mod extract;
mod modules;
mod values;

pub use calls::{CallFacts, CallResolution};
pub use edits::{
    ArraySite, array_in_prop, array_of, called_function, inline_reference, written_array_of,
};
pub(crate) use element::{clean_text, decoded};
pub use extract::{Extraction, extract_prop, extract_props};

use modules::{declaration_of, map_call, pattern_path};
use values::{leaf_at, literal, number_text, one};

/// The value of a literal expression: a string, a template with no substitutions, a number
/// (negated or not), a truth value or `null`.
pub(crate) fn literal_value(e: &Expression<'_>) -> Option<Literal> {
    literal(e).map(|(l, _)| l)
}

/// A document file's text for one read: the source's own, borrowed when the source holds it so,
/// never copied by the resolver.
pub(super) struct Text<'s>(Box<dyn AsRef<str> + 's>);

impl<'s> Text<'s> {
    pub(super) fn new(text: impl AsRef<str> + 's) -> Self {
        Text(Box::new(text))
    }
}

impl Deref for Text<'_> {
    type Target = str;

    fn deref(&self) -> &str {
        (*self.0).as_ref()
    }
}

/// What the resolver and the edits read document files through: the text of a document file by its
/// document path.
pub(super) trait Reader {
    fn read(&self, path: &str) -> Option<Text<'_>>;
    /// The product's component library the sources are written against.
    fn library(&self) -> &dyn ProductLibrary;
}

/// A source closure made a [`Reader`]: each answer is wrapped, its text stays where the
/// closure's source holds it.
pub(super) struct Reading<'l, F, S>(F, &'l dyn ProductLibrary, PhantomData<S>);

impl<'l, F, S> Reading<'l, F, S>
where
    F: Fn(&str) -> Option<S>,
    S: AsRef<str>,
{
    pub(super) fn new(source: F, library: &'l dyn ProductLibrary) -> Self {
        Reading(source, library, PhantomData)
    }
}

impl<F, S> Reader for Reading<'_, F, S>
where
    F: Fn(&str) -> Option<S>,
    S: AsRef<str>,
{
    fn read(&self, path: &str) -> Option<Text<'_>> {
        (self.0)(path).map(Text::new)
    }

    fn library(&self) -> &dyn ProductLibrary {
        self.1
    }
}

/// A literal in a source that a value of an evaluated node was written as.
#[derive(Debug, Clone, PartialEq)]
pub struct LiteralSite {
    /// The document path of the source.
    pub file: String,
    /// The literal as written: a string with its quotes, a template literal with its
    /// backticks, a JSX text as it stands between its tags.
    pub range: Range<usize>,
    /// Its value: a JSX text's value is the text the JSX runtime receives.
    pub value: Literal,
    pub form: Form,
    /// The call site the literal is written at: `i` below the length of the node's
    /// `call_stack` is inside the function component the call `call_stack[i]` calls, the
    /// length itself is outside every function component the node was built in.
    pub frame: usize,
    /// What the value went through from the node's element to the literal, in that order.
    pub hops: Vec<Hop>,
}

/// One step a value took on its way from a literal to a node.
#[derive(Debug, Clone, PartialEq)]
pub enum Hop {
    /// A `const` binding: the file it is declared in and the range of its name there.
    Binding { file: String, range: Range<usize> },
    /// A parameter of the function component the call `call_stack[site]` calls, given by
    /// that call's element.
    Prop { site: usize },
    /// A parameter the call `call_stack[site]` does not give, which takes its default.
    Default { site: usize },
    /// The item parameter of a `map` callback run in `site`, at `index` of its array.
    MapItem { site: usize, index: usize },
}

impl LiteralSite {
    fn via(mut self, hop: Hop) -> Self {
        self.hops.insert(0, hop);
        self
    }
}

/// How a literal is written, which says how a new value is written in its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// A string literal in quotes in code, with backslash escapes.
    Quoted,
    /// A JSX attribute value in quotes, which has no backslash escapes and writes a quote
    /// or `&` as a character reference.
    JsxAttribute,
    /// A template literal with no substitutions.
    Template,
    /// Text between JSX tags, which writes `{`, `}`, `<`, `>` and `&` as character
    /// references and has its line breaks and the spaces around them collapsed.
    JsxText,
    /// A number (negated when written with a leading `-`), a boolean or `null`.
    Plain,
}

/// The literal a value of `node` was written as. `path` names the value: a prop leaf as
/// the prop's name and then the keys of objects and indexes of lists joined by `.`
/// (`frame.x`, `items.1.text`), or `children.<i>` for the text child at index `i` of the
/// node's children. `source` answers a document file's text by its document path. A source on the
/// way that does not parse answers its `syntax` diagnostics.
pub fn literal_of<S: AsRef<str>>(
    node: &Node,
    path: &str,
    source: impl Fn(&str) -> Option<S>,
    library: &dyn ProductLibrary,
) -> Result<Option<LiteralSite>, Vec<Diagnostic>> {
    literal_in(node, path, &Reading::new(source, library))
}

/// [`literal_of`] over a source already made a [`Reader`].
pub(super) fn literal_in(
    node: &Node,
    path: &str,
    source: &dyn Reader,
) -> Result<Option<LiteralSite>, Vec<Diagnostic>> {
    let Some(at) = &node.source else {
        return Ok(None);
    };
    let parts: Vec<&str> = path.split('.').collect();
    let (expected, want) = match parts.as_slice() {
        ["children", i] => {
            let Ok(i) = i.parse::<usize>() else {
                return Ok(None);
            };
            match node.children.get(i) {
                Some(Child::Text(t)) => (Expected::Text(t), Want::Text(i)),
                _ => return Ok(None),
            }
        }
        [name, rest @ ..] => {
            let Some(leaf) = node.props.get(*name).and_then(|p| leaf_at(p, rest)) else {
                return Ok(None);
            };
            (
                Expected::Prop(leaf),
                Want::Prop(parts.iter().map(|p| p.to_string()).collect()),
            )
        }
        [] => return Ok(None),
    };
    let resolver = Resolver {
        node,
        source,
        expected,
        errors: RefCell::new(Vec::new()),
        steps: Cell::new(0),
    };
    let found = match resolver.element(at, &want, 0) {
        Lookup::Found(site) => Some(site),
        Lookup::Absent | Lookup::Unresolved => None,
    };
    let errors = resolver.errors.into_inner();
    match found {
        None if !errors.is_empty() => Err(errors),
        found => Ok(found),
    }
}

/// A data read a value of an evaluated node came from (`docs/design/deck-inputs.md`,
/// 「평가와 출처」): the call of a handle's `cell`, `table` or a row's `text` or `value`, in
/// the source it is written in. A row's read names the row by the `map` item it ran for.
#[derive(Debug, Clone, PartialEq)]
pub struct DataOrigin {
    /// The document path of the source the call is written in.
    pub file: String,
    /// The call.
    pub call: Range<usize>,
    /// For a row's read, the index of the row among the `rows()` the callback ran over.
    pub row: Option<usize>,
    /// What the value went through from the node's element to the call.
    pub hops: Vec<Hop>,
}

/// The data read the value at `path` of `node` (as [`literal_of`] names it) came from, when
/// it reached the node from one: through the same props, `map` items and `const` bindings a
/// literal does. `source` answers a document file's text by its document path.
pub fn data_of<S: AsRef<str>>(
    node: &Node,
    path: &str,
    source: impl Fn(&str) -> Option<S>,
    library: &dyn ProductLibrary,
) -> Result<Option<DataOrigin>, Vec<Diagnostic>> {
    let Some(at) = &node.source else {
        return Ok(None);
    };
    let parts: Vec<&str> = path.split('.').collect();
    let want = match parts.as_slice() {
        ["children", i] => match i.parse::<usize>() {
            Ok(i) if matches!(node.children.get(i), Some(Child::Text(_))) => Want::Text(i),
            _ => return Ok(None),
        },
        [_, ..] => Want::Prop(parts.iter().map(|p| p.to_string()).collect()),
        [] => return Ok(None),
    };
    let resolver = Resolver {
        node,
        source: &Reading::new(source, library),
        expected: Expected::Data,
        errors: RefCell::new(Vec::new()),
        steps: Cell::new(0),
    };
    let found = match resolver.element(at, &want, 0) {
        Lookup::Found(site) => Some(DataOrigin {
            row: site.hops.iter().rev().find_map(|h| match h {
                Hop::MapItem { index, .. } => Some(*index),
                _ => None,
            }),
            file: site.file,
            call: site.range,
            hops: site.hops,
        }),
        Lookup::Absent | Lookup::Unresolved => None,
    };
    let errors = resolver.errors.into_inner();
    match found {
        None if !errors.is_empty() => Err(errors),
        found => Ok(found),
    }
}

/// The evaluated value a literal must equal, an array literal looked for as it is, or a data
/// read the value came from.
enum Expected<'n> {
    Prop(&'n Prop),
    Text(&'n str),
    Array,
    Data,
}

impl Expected<'_> {
    fn matches(&self, literal: &Literal) -> bool {
        match (self, literal) {
            (Expected::Prop(Prop::String(a)), Literal::String(b)) => a == b,
            (Expected::Prop(Prop::Number(a)), Literal::Number(b)) => a == b,
            (Expected::Prop(Prop::Bool(a)), Literal::Bool(b)) => a == b,
            (Expected::Text(t), Literal::String(s)) => t == s,
            // A number child becomes text as the script host writes it.
            (Expected::Text(t), Literal::Number(n)) => *t == number_text(*n),
            _ => false,
        }
    }
}

/// What is looked up at an element.
enum Want {
    /// A prop of the element, by its path: what an attribute, a spread or (for
    /// `children`) the element's children give it.
    Prop(Vec<String>),
    /// The text child at an index of the evaluated node's children.
    Text(usize),
}

/// What looking a prop up at an element found.
enum Lookup {
    Found(LiteralSite),
    /// The element gives the prop nothing: no attribute, spread or child could.
    Absent,
    Unresolved,
}

/// The steps one query may take, so a cycle through bindings ends.
const STEPS: usize = 256;

struct Resolver<'n, 's> {
    node: &'n Node,
    source: &'s dyn Reader,
    expected: Expected<'n>,
    errors: RefCell<Vec<Diagnostic>>,
    steps: Cell<usize>,
}

/// One parsed source.
struct Module<'a, 'r, 'n, 's> {
    r: &'r Resolver<'n, 's>,
    path: &'r str,
    text: &'r str,
    program: &'a Program<'a>,
    semantic: &'r Semantic<'a>,
}

impl<'n, 's> Resolver<'n, 's> {
    fn step(&self) -> bool {
        let n = self.steps.get() + 1;
        self.steps.set(n);
        n <= STEPS
    }

    /// Runs `f` over `path` parsed, or answers none when it is missing or does not parse.
    fn module<R>(&self, path: &str, f: impl FnOnce(&Module<'_, '_, 'n, 's>) -> R) -> Option<R> {
        if !self.step() {
            return None;
        }
        // A library tree design's module is no document file: the registry holds its source.
        let text = self
            .source
            .read(path)
            .or_else(|| self.source.library().design_module(path).map(Text::new))?;
        let source_type = SourceType::from_path(path).ok()?;
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, &text, source_type).parse();
        let errors = syntax(path, &text, &parsed.diagnostics);
        if !errors.is_empty() {
            self.errors.borrow_mut().extend(errors);
            return None;
        }
        let program = allocator.alloc(parsed.program);
        let semantic = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
            .semantic;
        Some(f(&Module {
            r: self,
            path,
            text: &text,
            program,
            semantic: &semantic,
        }))
    }

    /// Looks `want` up at the element starting at `at`, in site `site`.
    fn element(&self, at: &Source, want: &Want, site: usize) -> Lookup {
        self.module(&at.file, |m| {
            let Some(start) = offset(m.text, at.line, at.column) else {
                return Lookup::Unresolved;
            };
            match m.element_at(start) {
                Some(element) => m.lookup(element, want, site),
                None => Lookup::Unresolved,
            }
        })
        .unwrap_or(Lookup::Unresolved)
    }
}

impl<'a> Module<'a, '_, '_, '_> {
    fn element_at(&self, start: usize) -> Option<&'a JSXElement<'a>> {
        self.semantic.nodes().iter().find_map(|n| match n.kind() {
            AstKind::JSXElement(e) if e.span.start as usize == start => Some(e),
            _ => None,
        })
    }

    fn found(&self, span: Span, value: Literal, form: Form, site: usize) -> Option<LiteralSite> {
        self.r.expected.matches(&value).then(|| LiteralSite {
            file: self.path.to_string(),
            range: span.start as usize..span.end as usize,
            value,
            form,
            frame: site,
            hops: Vec::new(),
        })
    }

    /// The value at `path` under expression `e`, in site `site`.
    fn expr(&self, e: &'a Expression<'a>, path: &[String], site: usize) -> Option<LiteralSite> {
        if !self.r.step() {
            return None;
        }
        let e = e.get_inner_expression();
        if let (Expected::Data, Expression::CallExpression(call)) = (&self.r.expected, e) {
            return self.data_call(call, path, site);
        }
        if let (Expected::Array, true, Expression::ArrayExpression(a)) =
            (&self.r.expected, path.is_empty(), e)
        {
            return Some(LiteralSite {
                file: self.path.to_string(),
                range: a.span.start as usize..a.span.end as usize,
                value: Literal::Null,
                form: Form::Plain,
                frame: site,
                hops: Vec::new(),
            });
        }
        if let Some((value, form)) = literal(e) {
            return if path.is_empty() {
                self.found(e.span(), value, form, site)
            } else {
                None
            };
        }
        match e {
            Expression::ObjectExpression(o) => {
                let (key, rest) = path.split_first()?;
                for p in o.properties.iter().rev() {
                    match p {
                        ObjectPropertyKind::ObjectProperty(p)
                            if !p.computed
                                && p.key.static_name().is_some_and(|k| k == key.as_str()) =>
                        {
                            return self.expr(&p.value, rest, site);
                        }
                        ObjectPropertyKind::SpreadProperty(s) => {
                            if let Some(found) = self.expr(&s.argument, path, site) {
                                return Some(found);
                            }
                        }
                        ObjectPropertyKind::ObjectProperty(_) => {}
                    }
                }
                None
            }
            Expression::ArrayExpression(a) => {
                let (index, rest) = path.split_first()?;
                let index = index.parse::<usize>().ok()?;
                for (i, item) in a.elements.iter().enumerate() {
                    match item {
                        ArrayExpressionElement::SpreadElement(_) => return None,
                        _ if i == index => {
                            return match item {
                                ArrayExpressionElement::Elision(_) => None,
                                x => self.expr(x.to_expression(), rest, site),
                            };
                        }
                        _ => {}
                    }
                }
                None
            }
            Expression::Identifier(id) => self.binding(id, path, site),
            Expression::StaticMemberExpression(m) => {
                let mut longer = vec![m.property.name.to_string()];
                longer.extend_from_slice(path);
                self.expr(&m.object, &longer, site)
            }
            Expression::ComputedMemberExpression(m) => {
                let key = match literal(m.expression.get_inner_expression())? {
                    (Literal::String(s), _) => s,
                    (Literal::Number(n), _) if n >= 0.0 && n.fract() == 0.0 => number_text(n),
                    _ => return None,
                };
                let mut longer = vec![key];
                longer.extend_from_slice(path);
                self.expr(&m.object, &longer, site)
            }
            // A value from one of two branches is found only when one branch alone gives it.
            Expression::ConditionalExpression(c) => one(
                self.expr(&c.consequent, path, site),
                self.expr(&c.alternate, path, site),
            ),
            Expression::LogicalExpression(l) => one(
                self.expr(&l.left, path, site),
                self.expr(&l.right, path, site),
            ),
            _ => None,
        }
    }

    /// A data read written as `call`: a handle's `cell` (`path` empty) or `table` (any
    /// path into its categories and series), or a row's `text` or `value`, whose row is the
    /// item the `map` callback binding its receiver ran for.
    fn data_call(
        &self,
        call: &'a CallExpression<'a>,
        path: &[String],
        site: usize,
    ) -> Option<LiteralSite> {
        let Expression::StaticMemberExpression(callee) = call.callee.get_inner_expression() else {
            return None;
        };
        let method = callee.property.name.as_str();
        match method {
            "table" => {}
            "cell" | "text" | "value" if path.is_empty() => {}
            _ => return None,
        }
        let found = LiteralSite {
            file: self.path.to_string(),
            range: call.span.start as usize..call.span.end as usize,
            value: Literal::Null,
            form: Form::Plain,
            frame: site,
            hops: Vec::new(),
        };
        if method == "text" || method == "value" {
            let Expression::Identifier(id) = callee.object.get_inner_expression() else {
                return None;
            };
            let index = self.map_index(id, site)?;
            return Some(found.via(Hop::MapItem { site, index }));
        }
        Some(found)
    }

    /// The item index recorded for the `map` callback whose first parameter `id` names.
    fn map_index(&self, id: &'a IdentifierReference<'a>, site: usize) -> Option<usize> {
        let scoping = self.semantic.scoping();
        let reference = scoping.get_reference(id.reference_id());
        let symbol = reference.symbol_id()?;
        let nodes = self.semantic.nodes();
        let declaration = declaration_of(self.semantic, scoping.symbol_declaration(symbol))?;
        let AstKind::FormalParameter(_) = nodes.kind(declaration) else {
            return None;
        };
        let function = nodes.parent_id(nodes.parent_id(declaration));
        map_call(self.semantic, function)?;
        let between = nodes
            .ancestor_ids(reference.node_id())
            .take_while(|a| *a != function)
            .filter(|a| map_call(self.semantic, *a).is_some())
            .count();
        self.r.node.map_items.get(site)?.get(between).copied()
    }

    /// The value at `path` under what identifier `id` is bound to.
    fn binding(
        &self,
        id: &'a IdentifierReference<'a>,
        path: &[String],
        site: usize,
    ) -> Option<LiteralSite> {
        let scoping = self.semantic.scoping();
        let reference = scoping.get_reference(id.reference_id());
        let symbol = reference.symbol_id()?;
        let nodes = self.semantic.nodes();
        let declaration = declaration_of(self.semantic, scoping.symbol_declaration(symbol))?;
        let name_span = scoping.symbol_span(symbol);
        match nodes.kind(declaration) {
            AstKind::VariableDeclarator(d) => {
                let AstKind::VariableDeclaration(list) = nodes.parent_kind(declaration) else {
                    return None;
                };
                if !list.kind.is_const() {
                    return None;
                }
                let (inner, _) = pattern_path(&d.id, name_span)?;
                let mut longer = inner;
                longer.extend_from_slice(path);
                let hop = Hop::Binding {
                    file: self.path.to_string(),
                    range: name_span.start as usize..name_span.end as usize,
                };
                self.expr(d.init.as_ref()?, &longer, site)
                    .map(|s| s.via(hop))
            }
            AstKind::FormalParameter(p) => {
                let params = nodes.parent_id(declaration);
                let AstKind::FormalParameters(list) = nodes.kind(params) else {
                    return None;
                };
                let first = list.items.first().is_some_and(|f| f.span == p.span);
                let function = nodes.parent_id(params);
                let (inner, default) = pattern_path(&p.pattern, name_span)?;
                let default = default.or(p.initializer.as_deref());
                let mut longer = inner;
                longer.extend_from_slice(path);
                if !first {
                    return None;
                }
                if let Some(call) = map_call(self.semantic, function) {
                    // The item parameter of a `map` callback: the item at the index recorded
                    // for this callback among those around the reference.
                    let between = nodes
                        .ancestor_ids(reference.node_id())
                        .take_while(|a| *a != function)
                        .filter(|a| map_call(self.semantic, *a).is_some())
                        .count();
                    let index = *self.r.node.map_items.get(site)?.get(between)?;
                    let object = match &call.callee {
                        Expression::StaticMemberExpression(m) => &m.object,
                        _ => return None,
                    };
                    let mut item = vec![index.to_string()];
                    item.extend(longer);
                    return self
                        .expr(object, &item, site)
                        .map(|s| s.via(Hop::MapItem { site, index }));
                }
                // A parameter of the function component the call `call_stack[site]` calls:
                // the prop that call's element gives.
                let start = nodes.kind(function).span().start;
                if self.r.component_of(site)? != (self.path.to_string(), start) {
                    return None;
                }
                let call = self.r.node.call_stack.get(site)?;
                match self.r.element(call, &Want::Prop(longer), site + 1) {
                    Lookup::Found(found) => Some(found.via(Hop::Prop { site })),
                    // A prop the call does not give takes the parameter's default.
                    Lookup::Absent => self
                        .expr(default?, path, site)
                        .map(|s| s.via(Hop::Default { site })),
                    Lookup::Unresolved => None,
                }
            }
            AstKind::ImportSpecifier(s) => {
                let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
                    return None;
                };
                let file = self.import(&import.source.value)?;
                self.r
                    .export(&file, Some(s.imported.name().as_str()), path, site)
            }
            AstKind::ImportDefaultSpecifier(_) => {
                let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
                    return None;
                };
                let file = self.import(&import.source.value)?;
                self.r.export(&file, None, path, site)
            }
            // `import * as styles`: the first step of the path names the export.
            AstKind::ImportNamespaceSpecifier(_) => {
                let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
                    return None;
                };
                let (name, rest) = path.split_first()?;
                let file = self.import(&import.source.value)?;
                self.r.export(&file, Some(name.as_str()), rest, site)
            }
            _ => None,
        }
    }
}
