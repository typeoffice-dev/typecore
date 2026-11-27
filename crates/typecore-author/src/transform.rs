//! The source transform: one TSX or TS source as the ES module the script host runs.

use std::path::Path;

use oxc::allocator::{Allocator, Vec as ArenaVec};
use oxc::ast::ast::{
    ArrayExpressionElement, Expression, JSXAttributeItem, JSXAttributeName, JSXAttributeValue,
    JSXElement, JSXElementName, JSXExpression, NumberBase,
};
use oxc::ast::builder::AstBuilder;
use oxc::ast_visit::{VisitMut, walk_mut};
use oxc::codegen::Codegen;
use oxc::parser::Parser;
use oxc::semantic::{Scoping, SemanticBuilder};
use oxc::span::{GetSpan, SPAN, SourceType, Span};
use oxc::transformer::{JsxOptions, JsxRuntime, TransformOptions, Transformer};
use typecore_registry::{Code, Diagnostic, ProductComponents, Source};

use crate::{END_PROP, position, syntax};

/// Gives every JSX element the end of its range as the [`END_PROP`] prop.
struct Ends<'a, 's> {
    builder: AstBuilder<'a>,
    source: &'s str,
}

impl<'a> VisitMut<'a> for Ends<'a, '_> {
    fn visit_jsx_element(&mut self, element: &mut JSXElement<'a>) {
        let (line, column) = position(self.source, element.span.end as usize);
        let number = |n: u32| -> ArrayExpressionElement<'a> {
            Expression::new_numeric_literal(
                SPAN,
                f64::from(n),
                None,
                NumberBase::Decimal,
                &self.builder,
            )
            .into()
        };
        let list = ArenaVec::from_iter_in([number(line), number(column)], &self.builder);
        let value = JSXAttributeValue::new_expression_container(
            SPAN,
            JSXExpression::from(Expression::new_array_expression(SPAN, list, &self.builder)),
            &self.builder,
        );
        let name = JSXAttributeName::new_identifier(SPAN, END_PROP, &self.builder);
        element
            .opening_element
            .attributes
            .push(JSXAttributeItem::new_attribute(
                SPAN,
                name,
                Some(value),
                &self.builder,
            ));
        walk_mut::walk_jsx_element(self, element);
    }
}

/// Turns every JSX element whose capitalised name is bound nowhere (`<Bogus />` with no
/// import) into an element of that name as a string, the form `<div />` takes: the JSX
/// runtime then reports it as `component-unknown` where it was written, as it does any
/// name that is no component, where the bare name would throw a `ReferenceError` with no
/// code and stop the evaluation.
struct Unbound<'a, 's> {
    builder: AstBuilder<'a>,
    scoping: &'s Scoping,
    renamed: bool,
}

impl<'a> Unbound<'a, '_> {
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

impl<'a> VisitMut<'a> for Unbound<'a, '_> {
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
        walk_mut::walk_jsx_element(self, element);
    }
}

/// Transforms one source into an ES module. `path` names the file in diagnostics and in
/// the source positions the JSX runtime receives, and its extension says whether the
/// source is TSX, TS, JSX or JS. A source that cannot be transformed answers its
/// `syntax` diagnostics. JSX compiles against the development runtime of `components`'
/// package: `<package>/jsx-dev-runtime` provides `jsxDEV` and `Fragment`.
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
    Ends {
        builder: AstBuilder::new(&allocator),
        source,
    }
    .visit_program(&mut program);
    let semantic = SemanticBuilder::new().build(&program);
    let errors = syntax(path, source, &semantic.diagnostics);
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut scoping = semantic.semantic.into_scoping();
    let mut unbound = Unbound {
        builder: AstBuilder::new(&allocator),
        scoping: &scoping,
        renamed: false,
    };
    unbound.visit_program(&mut program);
    if unbound.renamed {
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
    Ok(Codegen::new().build(&program).code)
}
