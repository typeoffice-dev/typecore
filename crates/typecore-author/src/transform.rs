//! The source transform: one TSX or TS source as the ES module the script host runs.

use std::collections::HashSet;
use std::path::Path;

use oxc::allocator::{Allocator, Vec as ArenaVec};
use oxc::ast::ast::{
    Argument, ArrayExpressionElement, BindingIdentifier, BindingPattern, CallExpression,
    Expression, ImportDeclarationSpecifier, ImportOrExportKind, JSXAttributeItem, JSXAttributeName,
    JSXElement, JSXElementName, JSXOpeningElement, ModuleExportName, NumberBase, Program,
    Statement, StringLiteral, VariableDeclarationKind, VariableDeclarator,
};
use oxc::ast::builder::AstBuilder;
use oxc::ast_visit::{VisitMut, walk_mut};
use oxc::codegen::Codegen;
use oxc::parser::Parser;
use oxc::semantic::{Scoping, SemanticBuilder};
use oxc::span::{GetSpan, SPAN, SourceType, Span};
use oxc::transformer::{JsxOptions, JsxRuntime, TransformOptions, Transformer};
use typecore_registry::{Code, Diagnostic, ProductComponents, Source};

use crate::lines::Lines;
use crate::syntax;

/// The JSX runtime's module, in the product's components package.
const RUNTIME: &str = "/jsx-dev-runtime";
/// What the runtime makes an element by, given its type, its props, its key, whether its
/// children are written as several, and where it is written.
const MAKES: &str = "jsxDEV";
/// The arguments of [`MAKES`] before the position.
const BEFORE_POSITION: usize = 4;
/// The type of the element that stands for its children alone, which has no position.
const FRAGMENT: &str = "Fragment";
/// What a module states the positions of its elements by: given the module's path and the
/// positions, it answers the list the elements name theirs from.
const STATES: &str = "positionsOf";
/// The names a module calls [`STATES`] and its answer by, where nothing else in it has them.
const STATES_LOCAL: &str = "_positionsOf";
const LIST_LOCAL: &str = "_at";

/// Turns every JSX element whose capitalised name is bound nowhere (`<Bogus />` with no
/// import) into an element of that name as a string, the form `<div />` takes: the JSX
/// runtime then reports it as `component-unknown` where it was written, as it does any
/// name that is no component, where the bare name would throw a `ReferenceError` with no
/// code and stop the evaluation.
///
/// Puts a `key` written after spread props before them, too: the runtime is given the key apart
/// from the props, so where it stands among them says nothing.
struct Written<'a, 's> {
    builder: AstBuilder<'a>,
    scoping: &'s Scoping,
    renamed: bool,
}

impl<'a> Written<'a, '_> {
    /// The name of an element name that refers to no binding.
    fn unbound(&self, name: &JSXElementName<'a>) -> Option<(Span, &'a str)> {
        let JSXElementName::IdentifierReference(ident) = name else {
            return None;
        };
        let id = ident.reference_id.get()?;
        self.scoping
            .get_reference(id)
            .symbol_id()
            .is_none()
            .then(|| (ident.span, ident.name.as_str()))
    }
}

impl<'a> VisitMut<'a> for Written<'a, '_> {
    fn visit_jsx_element(&mut self, element: &mut JSXElement<'a>) {
        if let Some((span, name)) = self.unbound(&element.opening_element.name) {
            element.opening_element.name =
                JSXElementName::new_identifier(span, name, &self.builder);
            if let Some(closing) = &mut element.closing_element {
                let at = closing.name.span();
                closing.name = JSXElementName::new_identifier(at, name, &self.builder);
            }
            self.renamed = true;
        }
        key_first(&mut element.opening_element);
        walk_mut::walk_jsx_element(self, element);
    }
}

/// Puts the `key` of an element written after spread props before every other prop.
fn key_first(element: &mut JSXOpeningElement<'_>) {
    let is_key = |item: &JSXAttributeItem<'_>| {
        matches!(item, JSXAttributeItem::Attribute(attribute)
            if matches!(&attribute.name, JSXAttributeName::Identifier(name) if name.name == "key"))
    };
    let mut spread = false;
    let late = element.attributes.iter().position(|item| {
        spread |= matches!(item, JSXAttributeItem::SpreadAttribute(_));
        spread && is_key(item)
    });
    if let Some(at) = late {
        let key = element.attributes.remove(at);
        element.attributes.insert(0, key);
    }
}

/// Has every element of a module name where it is written by its place in the list the module
/// states its positions in: a number a position, so a module of many elements makes no object for
/// each, and an element that stays where it is keeps its number between evaluations.
struct Positions<'a, 's> {
    builder: AstBuilder<'a>,
    lines: Lines<'s>,
    /// What the module calls [`MAKES`] and [`FRAGMENT`] by.
    runtime: Runtime<'a>,
    /// What it calls the list by.
    list: &'a str,
    /// The start and the end of each element, a line and a column each.
    numbers: ArenaVec<'a, ArrayExpressionElement<'a>>,
    count: u32,
}

/// The names a module binds what it imports from the runtime by, empty for what it does not.
#[derive(Clone, Copy, Default)]
struct Runtime<'a> {
    makes: &'a str,
    fragment: &'a str,
}

impl<'a> Positions<'a, '_> {
    fn number(&self, n: u32) -> Expression<'a> {
        let value = f64::from(n);
        Expression::new_numeric_literal(SPAN, value, None, NumberBase::Decimal, &self.builder)
    }

    /// The position of the element written at `span`, as the call making it names it.
    fn position(&mut self, span: Span) -> Expression<'a> {
        for offset in [span.start, span.end] {
            let (line, column) = self.lines.position(offset as usize);
            for n in [line, column] {
                let n = self.number(n);
                self.numbers.push(n.into());
            }
        }
        let place = self.number(self.count);
        self.count += 1;
        let list = Expression::new_identifier(SPAN, self.list, &self.builder);
        Expression::new_computed_member_expression(SPAN, list, place, false, &self.builder)
    }
}

impl<'a> VisitMut<'a> for Positions<'a, '_> {
    fn visit_call_expression(&mut self, call: &mut CallExpression<'a>) {
        let Runtime { makes, fragment } = self.runtime;
        if matches!(&call.callee, Expression::Identifier(callee) if callee.name == makes) {
            // The transformer writes a position of its own form, and `this`, after these.
            call.arguments.truncate(BEFORE_POSITION);
            let stands_alone = matches!(call.arguments.first(),
                Some(Argument::Identifier(type_)) if type_.name != fragment)
                || !matches!(call.arguments.first(), Some(Argument::Identifier(_)));
            if stands_alone {
                let position = self.position(call.span);
                call.arguments.push(Argument::from(position));
            }
        }
        walk_mut::walk_call_expression(self, call);
    }
}

/// Has the module at `path`, `program` as the transformer left it, state where its elements are
/// written first of all, and each element name its position. A module that makes no element itself
/// but may call a function that does states none, so the runtime knows whose they are.
fn state_positions<'a>(
    program: &mut Program<'a>,
    allocator: &'a Allocator,
    scoping: &Scoping,
    components: &ProductComponents,
    (path, source): (&str, &str),
) {
    let builder = AstBuilder::new(allocator);
    let runtime = format!("{}{RUNTIME}", components.package);
    let taken: HashSet<&str> = scoping
        .symbol_names()
        .chain(
            scoping
                .root_unresolved_references()
                .keys()
                .map(|name| name.as_str()),
        )
        .collect();
    let free = |name: &str| -> &'a str {
        let mut free = name.to_string();
        let mut n = 1;
        while taken.contains(free.as_str()) {
            n += 1;
            free = format!("{name}{n}");
        }
        allocator.alloc_str(&free)
    };
    let (states, list) = (free(STATES_LOCAL), free(LIST_LOCAL));
    // The import the transformer added stands nowhere in the source.
    let mut names = Runtime::default();
    let mut added = None;
    let mut calls = false;
    for (at, statement) in program.body.iter().enumerate() {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        let specifiers = import.specifiers.iter().flatten();
        if import.span == SPAN && import.source.value == runtime {
            added = Some(at);
            for specifier in specifiers {
                if let ImportDeclarationSpecifier::ImportSpecifier(s) = specifier {
                    let local = allocator.alloc_str(s.local.name.as_str());
                    match s.imported.name().as_str() {
                        MAKES => names.makes = local,
                        FRAGMENT => names.fragment = local,
                        _ => {}
                    }
                }
            }
        } else {
            calls |= specifiers.count() > 0;
        }
    }
    if added.is_none() && !calls {
        return;
    }
    let mut positions = Positions {
        builder,
        lines: Lines::new(source),
        runtime: names,
        list,
        numbers: ArenaVec::new_in(&allocator),
        count: 0,
    };
    if added.is_some() {
        positions.visit_program(program);
    }
    let Positions {
        builder, numbers, ..
    } = positions;
    let imported = ModuleExportName::new_identifier_name(SPAN, STATES, &builder);
    let local = BindingIdentifier::new(SPAN, states, &builder);
    let value = ImportOrExportKind::Value;
    let specifier =
        ImportDeclarationSpecifier::new_import_specifier(SPAN, imported, local, value, &builder);
    let at = match added {
        Some(at) => {
            if let Statement::ImportDeclaration(import) = &mut program.body[at]
                && let Some(specifiers) = &mut import.specifiers
            {
                specifiers.push(specifier);
            }
            at + 1
        }
        None => {
            let name = allocator.alloc_str(&runtime) as &str;
            let from = StringLiteral::new(SPAN, name, None, &builder);
            let specifiers = ArenaVec::from_iter_in([specifier], &allocator);
            let import = Statement::new_import_declaration(
                SPAN,
                Some(specifiers),
                from,
                None,
                None,
                value,
                &builder,
            );
            program.body.insert(0, import);
            1
        }
    };
    let name =
        Expression::new_string_literal(SPAN, allocator.alloc_str(path) as &str, None, &builder);
    let numbers = Expression::new_array_expression(SPAN, numbers, &builder);
    let answer = Expression::new_call_expression(
        SPAN,
        Expression::new_identifier(SPAN, states, &builder),
        None,
        ArenaVec::from_iter_in([Argument::from(name), Argument::from(numbers)], &allocator),
        false,
        &builder,
    );
    let declared = VariableDeclarator::new(
        SPAN,
        BindingPattern::new_binding_identifier(SPAN, list, &builder),
        None,
        Some(answer),
        false,
        &builder,
    );
    let stated = Statement::new_variable_declaration(
        SPAN,
        VariableDeclarationKind::Var,
        ArenaVec::from_iter_in([declared], &allocator),
        false,
        &builder,
    );
    program.body.insert(at, stated);
    forget_file_name(program);
}

/// Takes out the variable the transformer keeps the file's name in for the positions it writes.
fn forget_file_name(program: &mut Program<'_>) {
    program.body.retain(|statement| {
        !matches!(statement, Statement::VariableDeclaration(declaration)
            if declaration.span == SPAN
                && matches!(&declaration.declarations[..], [only]
                    if only.id.get_binding_identifier()
                        .is_some_and(|name| name.name.starts_with("_jsxFileName"))))
    });
}

/// Transforms one source into an ES module. `path` names the file in diagnostics and in
/// the source positions the JSX runtime receives, and its extension says whether the
/// source is TSX, TS, JSX or JS. A source that cannot be transformed answers its
/// `syntax` diagnostics. JSX compiles against the development runtime of `components`'
/// package: `<package>/jsx-dev-runtime` provides `jsxDEV`, `Fragment` and `positionsOf`, by which
/// the module states where its elements are written before it makes one.
pub fn transform(
    path: &str,
    source: &str,
    components: &ProductComponents,
) -> Result<String, Vec<Diagnostic>> {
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
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();
    let errors = syntax(path, source, &parsed.diagnostics);
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut program = parsed.program;
    let semantic = SemanticBuilder::new().build(&program);
    let errors = syntax(path, source, &semantic.diagnostics);
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut scoping = semantic.semantic.into_scoping();
    let mut written = Written {
        builder: AstBuilder::new(&allocator),
        scoping: &scoping,
        renamed: false,
    };
    written.visit_program(&mut program);
    if written.renamed {
        // The renamed elements no longer refer to anything.
        scoping = SemanticBuilder::new()
            .build(&program)
            .semantic
            .into_scoping();
    }
    let options = TransformOptions {
        jsx: JsxOptions {
            runtime: JsxRuntime::Automatic,
            development: true,
            import_source: Some(components.package.to_string()),
            ..JsxOptions::default()
        },
        ..TransformOptions::default()
    };
    let transformed = Transformer::new(&allocator, Path::new(path), &options)
        .build_with_scoping(scoping, &mut program);
    let errors = syntax(path, source, &transformed.diagnostics);
    if !errors.is_empty() {
        return Err(errors);
    }
    state_positions(
        &mut program,
        &allocator,
        &transformed.scoping,
        components,
        (path, source),
    );
    Ok(Codegen::new().build(&program).code)
}
