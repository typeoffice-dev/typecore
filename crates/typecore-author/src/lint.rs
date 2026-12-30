//! The lint rules of the authored profile that read a module's syntax tree
//! (`docs/design/agent-authoring.md`, lint profiles): `import-scope`, `statement-subset`,
//! `expression-subset` and `map-key`.
//!
//! The statements and expressions a module may hold are the ones an editor can trace back to
//! a literal: imports, literal `const` bindings, top-level `const`s initialised by `data(…)`
//! with literal arguments, function components that return JSX, exports, and inside them
//! literals, names bound to literals or to parameters, template literals of those, a data
//! handle's reads with literal arguments and a row's reads inside a `.map` over `rows()`,
//! `.map` over them returning JSX, spreads and conditionals. A computed value has no source an
//! edit can change, so the editor locks it.

use std::collections::BTreeSet;

use oxc::allocator::Allocator;
use oxc::ast::ast::{
    Argument, ArrayExpressionElement, ArrowFunctionBody, ArrowFunctionExpression, BindingPattern,
    CallExpression, Declaration, ExportDefaultDeclarationKind, Expression, FormalParameters,
    Function, FunctionBody, ImportDeclarationSpecifier, JSXAttributeItem, JSXAttributeName,
    JSXAttributeValue, JSXChild, JSXElement, JSXExpression, JSXFragment, ModuleDeclaration,
    ObjectPropertyKind, PropertyKind, Statement, UnaryOperator, VariableDeclaration,
    VariableDeclarationKind,
};
use oxc::diagnostics::Severity;
use oxc::parser::Parser;
use oxc::span::{GetSpan, SourceType, Span};
use typecore_registry::{
    Applicability, Code, Diagnostic, Fix, FixKind, ProductComponents, Source, SourceEdit,
};

use crate::position;
use crate::provenance::literal_value;

/// The lint diagnostics of one module, `path` (deck-relative) holding `source`. A source
/// that does not parse answers none: the transform reports its `syntax` diagnostics.
pub fn lint(path: &str, source: &str, components: &ProductComponents) -> Vec<Diagnostic> {
    let Ok(source_type) = SourceType::from_path(path) else {
        return Vec::new();
    };
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if parsed.fatal_error
        || parsed
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    {
        return Vec::new();
    }
    let mut lint = Lint {
        path,
        source,
        components,
        bound: BTreeSet::new(),
        data: Data::default(),
        found: Vec::new(),
    };
    for statement in &parsed.program.body {
        lint.bind_statement(statement);
    }
    for statement in &parsed.program.body {
        lint.bind_handles(statement);
    }
    for statement in &parsed.program.body {
        lint.top_level(statement);
    }
    lint.found
}

/// The `import-renamed` warnings of a document's modules as the one warning the document has:
/// the first module's place, every module's edits in its fix. Every other diagnostic stays.
pub fn one_import_renamed(found: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let mut out = Vec::with_capacity(found.len());
    let mut renamed: Option<(usize, usize)> = None;
    for diagnostic in found {
        if diagnostic.code != Code::ImportRenamed {
            out.push(diagnostic);
            continue;
        }
        match renamed {
            None => {
                renamed = Some((out.len(), 1));
                out.push(diagnostic);
            }
            Some((at, count)) => {
                renamed = Some((at, count + 1));
                if let (Some(fix), Some(more)) = (
                    out[at].fixes.first_mut(),
                    diagnostic.fixes.into_iter().next(),
                ) {
                    fix.edits.extend(more.edits);
                }
            }
        }
    }
    if let Some((at, count)) = renamed.filter(|(_, count)| *count > 1) {
        let first = &mut out[at];
        first.message = format!(
            "{} ({count} imports of earlier package names)",
            first.message
        );
    }
    out
}

/// Whether `specifier`, imported by the module at `path`, is an entry an authored module may
/// import: the product's components or library package itself, or a module of the
/// document by a relative path that stays inside the document folder.
pub fn import_in_scope(path: &str, specifier: &str, components: &ProductComponents) -> bool {
    let resolved = components.resolve_specifier(specifier);
    if resolved == components.package || Some(resolved.as_ref()) == components.library {
        return true;
    }
    if !(specifier.starts_with("./") || specifier.starts_with("../")) {
        return false;
    }
    let mut depth: Vec<&str> = path.split('/').collect();
    depth.pop();
    for segment in specifier.split('/') {
        match segment {
            "." | "" => {}
            ".." => {
                if depth.pop().is_none() {
                    return false;
                }
            }
            other => depth.push(other),
        }
    }
    true
}

struct Lint<'s> {
    path: &'s str,
    source: &'s str,
    /// The product's registration, whose packages the module imports components from.
    components: &'s ProductComponents,
    /// The names the module binds by an import, a declaration or a parameter: a reference
    /// to one of them can be traced to its binding.
    bound: BTreeSet<String>,
    data: Data,
    found: Vec<Diagnostic>,
}

/// The names data reads go through (`docs/design/deck-inputs.md`, 「평가와 출처」).
#[derive(Default)]
struct Data {
    /// What `data` from the components package is imported as.
    functions: BTreeSet<String>,
    /// The top-level `const`s initialised by `data(…)`.
    handles: BTreeSet<String>,
    /// The names imported from the document's own modules, which may be handles another module
    /// declares.
    imported: BTreeSet<String>,
    /// The item parameters of `.map` callbacks over a `rows()` read.
    rows: BTreeSet<String>,
}

/// The methods of a handle and of a row.
const HANDLE_METHODS: &[&str] = &["cell", "table", "rows"];
const ROW_METHODS: &[&str] = &["text", "value"];

impl Lint<'_> {
    fn at(&self, span: Span) -> Source {
        let (line, column) = position(self.source, span.start as usize);
        let (end_line, end_column) = position(self.source, span.end as usize);
        Source {
            file: self.path.to_string(),
            line,
            column,
            end_line,
            end_column,
        }
    }

    fn report(&mut self, code: Code, span: Span, message: impl Into<String>) {
        let d = Diagnostic::new(code, message).at(Some(self.at(span)));
        self.found.push(d);
    }

    fn text(&self, span: Span) -> String {
        let s = &self.source[span.start as usize..span.end as usize];
        let first = s.lines().next().unwrap_or_default();
        if first.chars().count() > 60 || first.len() < s.len() {
            format!("{}...", first.chars().take(60).collect::<String>())
        } else {
            first.to_string()
        }
    }

    // Bindings.

    fn bind_pattern(&mut self, pattern: &BindingPattern<'_>) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                self.bound.insert(id.name.to_string());
            }
            BindingPattern::ObjectPattern(o) => {
                for p in &o.properties {
                    self.bind_pattern(&p.value);
                }
                if let Some(rest) = &o.rest {
                    self.bind_pattern(&rest.argument);
                }
            }
            BindingPattern::ArrayPattern(a) => {
                for p in a.elements.iter().flatten() {
                    self.bind_pattern(p);
                }
                if let Some(rest) = &a.rest {
                    self.bind_pattern(&rest.argument);
                }
            }
            BindingPattern::AssignmentPattern(a) => self.bind_pattern(&a.left),
        }
    }

    fn bind_params(&mut self, params: &FormalParameters<'_>) {
        for p in &params.items {
            self.bind_pattern(&p.pattern);
        }
        if let Some(rest) = &params.rest {
            self.bind_pattern(&rest.rest.argument);
        }
    }

    fn bind_declaration(&mut self, declaration: &Declaration<'_>) {
        match declaration {
            Declaration::VariableDeclaration(v) => {
                for d in &v.declarations {
                    self.bind_pattern(&d.id);
                }
            }
            Declaration::FunctionDeclaration(f) => {
                if let Some(id) = &f.id {
                    self.bound.insert(id.name.to_string());
                }
            }
            Declaration::ClassDeclaration(c) => {
                if let Some(id) = &c.id {
                    self.bound.insert(id.name.to_string());
                }
            }
            _ => {}
        }
    }

    fn bind_statement(&mut self, statement: &Statement<'_>) {
        if let Some(m) = statement.as_module_declaration() {
            match m {
                ModuleDeclaration::ImportDeclaration(i) => {
                    let deck =
                        i.source.value.starts_with("./") || i.source.value.starts_with("../");
                    for s in i.specifiers.iter().flatten() {
                        let local = s.local().name.to_string();
                        if let ImportDeclarationSpecifier::ImportSpecifier(spec) = s
                            && self.components.resolve_specifier(&i.source.value)
                                == self.components.package
                            && spec.imported.name() == "data"
                        {
                            self.data.functions.insert(local.clone());
                        }
                        if deck {
                            self.data.imported.insert(local.clone());
                        }
                        self.bound.insert(local);
                    }
                }
                ModuleDeclaration::ExportDeclaration(e) => self.bind_declaration(&e.declaration),
                ModuleDeclaration::ExportDefaultDeclaration(e) => {
                    if let ExportDefaultDeclarationKind::FunctionDeclaration(f) = &e.declaration
                        && let Some(id) = &f.id
                    {
                        self.bound.insert(id.name.to_string());
                    }
                }
                _ => {}
            }
        } else if let Some(d) = statement.as_declaration() {
            self.bind_declaration(d);
        }
    }

    /// Records the handles a top-level statement declares.
    fn bind_handles(&mut self, statement: &Statement<'_>) {
        let declaration = match statement {
            Statement::ExportDeclaration(e) => Some(&e.declaration),
            other => other.as_declaration(),
        };
        let Some(Declaration::VariableDeclaration(v)) = declaration else {
            return;
        };
        if v.kind != VariableDeclarationKind::Const {
            return;
        }
        for d in &v.declarations {
            if let (BindingPattern::BindingIdentifier(id), Some(Expression::CallExpression(call))) =
                (&d.id, d.init.as_ref().map(Expression::get_inner_expression))
                && self.is_data_call(call)
            {
                self.data.handles.insert(id.name.to_string());
            }
        }
    }

    fn is_data_call(&self, call: &CallExpression<'_>) -> bool {
        matches!(call.callee.get_inner_expression(), Expression::Identifier(id) if self.data.functions.contains(id.name.as_str()))
    }

    /// The method a data read calls on a handle or a row, when `call` is one.
    fn data_read<'c>(&self, call: &'c CallExpression<'_>) -> Option<&'c str> {
        let Expression::StaticMemberExpression(callee) = call.callee.get_inner_expression() else {
            return None;
        };
        let Expression::Identifier(object) = callee.object.get_inner_expression() else {
            return None;
        };
        let name = object.name.as_str();
        let method = callee.property.name.as_str();
        let handle = self.data.handles.contains(name) || self.data.imported.contains(name);
        ((handle && HANDLE_METHODS.contains(&method))
            || (self.data.rows.contains(name) && ROW_METHODS.contains(&method)))
        .then_some(method)
    }

    /// A data call's arguments: a literal string, then an object of literals.
    fn data_arguments(&mut self, call: &CallExpression<'_>) {
        for (i, a) in call.arguments.iter().enumerate() {
            let Some(e) = a.as_expression().map(Expression::get_inner_expression) else {
                self.expression_outside(a.span());
                continue;
            };
            let literal = match (i, e) {
                (0, Expression::StringLiteral(_)) => true,
                (0, Expression::TemplateLiteral(t)) => t.expressions.is_empty(),
                (1, Expression::ObjectExpression(o)) => o.properties.iter().all(|p| {
                    matches!(p, ObjectPropertyKind::ObjectProperty(p)
                        if !p.computed && p.kind == PropertyKind::Init && !p.method
                            && literal_value(&p.value).is_some())
                }),
                _ => false,
            };
            if !literal {
                self.expression_outside(e.span());
            }
        }
    }

    // Statements.

    fn top_level(&mut self, statement: &Statement<'_>) {
        if let Some(m) = statement.as_module_declaration() {
            match m {
                ModuleDeclaration::ImportDeclaration(i) => {
                    self.import_scope(&i.source.value, i.source.span);
                }
                ModuleDeclaration::ExportAllDeclaration(e) => {
                    self.import_scope(&e.source.value, e.source.span);
                }
                ModuleDeclaration::ExportFromDeclaration(e) => {
                    self.import_scope(&e.source.value, e.source.span);
                }
                ModuleDeclaration::ExportNamedDeclaration(_) => {}
                ModuleDeclaration::ExportDeclaration(e) => self.declaration(&e.declaration, true),
                ModuleDeclaration::ExportDefaultDeclaration(e) => match &e.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(f) => self.component(f),
                    ExportDefaultDeclarationKind::ClassDeclaration(c) => {
                        self.statement_outside(c.span)
                    }
                    ExportDefaultDeclarationKind::TSInterfaceDeclaration(_) => {}
                    other => {
                        if let Some(expr) = other.as_expression() {
                            self.value(expr);
                        }
                    }
                },
                _ => {}
            }
            return;
        }
        if let Some(d) = statement.as_declaration() {
            self.declaration(d, true);
            return;
        }
        match statement {
            Statement::EmptyStatement(_) => {}
            other => self.statement_outside(span_of_statement(other)),
        }
    }

    fn statement_outside(&mut self, span: Span) {
        let text = self.text(span);
        self.report(
            Code::LintStatementSubset,
            span,
            format!(
                "{text}: a document module holds imports, literal constants, function components \
                 that return JSX and exports; a statement beyond them has no source an edit can \
                 change"
            ),
        );
    }

    fn declaration(&mut self, declaration: &Declaration<'_>, top: bool) {
        match declaration {
            Declaration::VariableDeclaration(v) => self.variables(v, top),
            Declaration::FunctionDeclaration(f) => self.component(f),
            Declaration::ClassDeclaration(c) => self.statement_outside(c.span),
            // Types are taken out before the module runs.
            _ => {}
        }
    }

    fn variables(&mut self, v: &VariableDeclaration<'_>, top: bool) {
        if v.kind != VariableDeclarationKind::Const {
            self.statement_outside(v.span);
        }
        for d in &v.declarations {
            let Some(init) = &d.init else { continue };
            match init.get_inner_expression() {
                Expression::CallExpression(call) if top && self.is_data_call(call) => {
                    self.data_arguments(call);
                }
                Expression::ArrowFunctionExpression(arrow) if top || is_jsx_arrow(arrow) => {
                    self.bind_params(&arrow.params);
                    self.arrow_component(arrow);
                }
                Expression::FunctionExpression(f) => self.component(f),
                other => self.value(other),
            }
        }
    }

    /// A function component: its body binds constants and returns JSX.
    fn component(&mut self, f: &Function<'_>) {
        self.bind_params(&f.params);
        match &f.body {
            Some(body) => {
                if !self.body(body) {
                    self.function_without_jsx(f.span);
                }
            }
            None => self.function_without_jsx(f.span),
        }
    }

    fn arrow_component(&mut self, arrow: &ArrowFunctionExpression<'_>) {
        let returns_jsx = match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => self.body(body),
            other => match other.as_expression() {
                Some(e) => {
                    let jsx = returns_jsx(e);
                    self.value(e);
                    jsx
                }
                None => false,
            },
        };
        if !returns_jsx {
            self.function_without_jsx(arrow.span);
        }
    }

    fn function_without_jsx(&mut self, span: Span) {
        let text = self.text(span);
        self.report(
            Code::LintStatementSubset,
            span,
            format!("{text}: a function in a document module is a component that returns JSX"),
        );
    }

    /// Checks a function body's statements; answers whether it returns JSX.
    fn body(&mut self, body: &FunctionBody<'_>) -> bool {
        for s in &body.statements {
            if let Some(d) = s.as_declaration() {
                self.bind_declaration(d);
            }
        }
        let mut returns = false;
        for s in &body.statements {
            match s {
                Statement::ReturnStatement(r) => {
                    if let Some(e) = &r.argument {
                        returns |= returns_jsx(e);
                        self.value(e);
                    }
                }
                Statement::EmptyStatement(_) => {}
                other => match other.as_declaration() {
                    Some(d) => self.declaration(d, false),
                    None => self.statement_outside(span_of_statement(other)),
                },
            }
        }
        returns
    }

    fn import_scope(&mut self, specifier: &str, span: Span) {
        let resolved = self.components.resolve_specifier(specifier);
        if resolved != specifier {
            let inner = Span::new(span.start + 1, span.end - 1);
            let at = self.at(inner);
            let edit = SourceEdit {
                file: at.file.clone(),
                line: at.line,
                column: at.column,
                end_line: at.end_line,
                end_column: at.end_column,
                text: resolved.to_string(),
                create: false,
                delete: false,
            };
            self.found.push(
                Diagnostic::new(
                    Code::ImportRenamed,
                    format!("{specifier:?} is an earlier name of {resolved:?}, which it builds as"),
                )
                .actual(specifier)
                .expected([resolved.to_string()])
                .at(Some(self.at(span)))
                .fix(Fix::new(
                    FixKind::IMPORT_BY_NAME,
                    &[],
                    vec![edit],
                    Applicability::MachineApplicable,
                )),
            );
        }
        if import_in_scope(self.path, specifier, self.components) {
            return;
        }
        let runtime = self.components.package;
        let library = self.components.library.unwrap_or_default();
        self.found.push(
            Diagnostic::new(
                Code::LintImportScope,
                format!(
                    "{specifier:?}: an authored module imports `{runtime}`, \
                     `{library}` and the document's own modules only"
                ),
            )
            .actual(specifier)
            .expected([runtime, library, "./<module>"])
            .at(Some(self.at(span))),
        );
    }

    // Expressions.

    fn expression_outside(&mut self, span: Span) {
        let text = self.text(span);
        self.report(
            Code::LintExpressionSubset,
            span,
            format!(
                "{text}: a value in a document module is a literal, a name bound to one, a template \
                 of them, a `.map` returning JSX, a data read with literal arguments, a spread or a \
                 conditional; a computed value has no source an edit can change"
            ),
        );
    }

    /// Whether `expr` is a number as a module writes one: a literal, or the name of a number
    /// JavaScript has no literal for.
    fn is_number(&self, expr: &Expression<'_>) -> bool {
        matches!(expr, Expression::NumericLiteral(_)) || self.is_number_name(expr)
    }

    /// Whether `expr` is `NaN` or `Infinity`, not a binding of the module by that name. A number
    /// without a literal is written so (`typecore_units::js::number`): an imported SmartArt layout
    /// states `NaN` as the factor of a rule, as ECMA-376 Part 1, 21.4 has it.
    fn is_number_name(&self, expr: &Expression<'_>) -> bool {
        matches!(expr, Expression::Identifier(id)
            if matches!(id.name.as_str(), "NaN" | "Infinity") && !self.bound.contains(id.name.as_str()))
    }

    /// Checks a value: reports the outermost part outside the subset, and walks into the
    /// parts the subset allows.
    fn value(&mut self, expr: &Expression<'_>) {
        let expr = expr.get_inner_expression();
        match expr {
            Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::StringLiteral(_) => {}
            Expression::Identifier(id) => {
                if !self.bound.contains(id.name.as_str())
                    && id.name != "undefined"
                    && !self.is_number_name(expr)
                {
                    self.expression_outside(id.span);
                }
            }
            Expression::TemplateLiteral(t) => {
                for e in &t.expressions {
                    self.value(e);
                }
            }
            Expression::UnaryExpression(u)
                if matches!(
                    u.operator,
                    UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus
                ) && self.is_number(u.argument.get_inner_expression()) => {}
            Expression::ArrayExpression(a) => {
                for el in &a.elements {
                    match el {
                        ArrayExpressionElement::SpreadElement(s) => self.value(&s.argument),
                        ArrayExpressionElement::Elision(_) => {}
                        other => {
                            if let Some(e) = other.as_expression() {
                                self.value(e);
                            }
                        }
                    }
                }
            }
            Expression::ObjectExpression(o) => {
                for p in &o.properties {
                    match p {
                        ObjectPropertyKind::ObjectProperty(p) => {
                            if p.method || p.kind != PropertyKind::Init {
                                self.expression_outside(p.span);
                                continue;
                            }
                            if p.computed
                                && let Some(k) = p.key.as_expression()
                            {
                                self.value(k);
                            }
                            self.value(&p.value);
                        }
                        ObjectPropertyKind::SpreadProperty(s) => self.value(&s.argument),
                    }
                }
            }
            Expression::ConditionalExpression(c) => {
                self.condition(&c.test);
                self.value(&c.consequent);
                self.value(&c.alternate);
            }
            Expression::StaticMemberExpression(m) => self.value(&m.object),
            Expression::ComputedMemberExpression(m) => {
                self.value(&m.object);
                self.value(&m.expression);
            }
            Expression::CallExpression(call) if self.data_read(call).is_some() => {
                self.data_arguments(call);
            }
            Expression::CallExpression(call) => self.map_call(call),
            Expression::JSXElement(e) => self.element(e),
            Expression::JSXFragment(f) => self.fragment(f),
            other => self.expression_outside(span_of_expression(other)),
        }
    }

    /// A conditional's test: a literal or a name bound to one.
    fn condition(&mut self, test: &Expression<'_>) {
        match test.get_inner_expression() {
            Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::NumericLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::Identifier(_)
            | Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_) => self.value(test),
            other => self.expression_outside(span_of_expression(other)),
        }
    }

    /// `<list>.map(item => <JSX key=…/>)`: the one call the subset allows.
    fn map_call(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(callee) = call.callee.get_inner_expression() else {
            self.expression_outside(call.span);
            return;
        };
        let callback = match call.arguments.as_slice() {
            [Argument::SpreadElement(_)] | [] => None,
            [only] => only.as_expression().map(Expression::get_inner_expression),
            _ => None,
        };
        let Some(Expression::ArrowFunctionExpression(arrow)) = callback else {
            self.expression_outside(call.span);
            return;
        };
        if callee.property.name != "map" || !is_jsx_arrow(arrow) {
            self.expression_outside(call.span);
            return;
        }
        self.value(&callee.object);
        if let Expression::CallExpression(rows) = callee.object.get_inner_expression()
            && self.data_read(rows) == Some("rows")
            && let Some(BindingPattern::BindingIdentifier(item)) =
                arrow.params.items.first().map(|p| &p.pattern)
        {
            self.data.rows.insert(item.name.to_string());
        }
        self.bind_params(&arrow.params);
        for returned in arrow_returns(arrow) {
            self.map_key(returned);
        }
        self.arrow_component(arrow);
    }

    /// `map-key`: an element a `.map` makes names itself with `key`.
    fn map_key(&mut self, returned: &Expression<'_>) {
        match returned.get_inner_expression() {
            Expression::JSXElement(e) => {
                let keyed = e.opening_element.attributes.iter().any(|a| {
                    matches!(a, JSXAttributeItem::Attribute(a)
                        if matches!(&a.name, JSXAttributeName::Identifier(n) if n.name == "key"))
                });
                if !keyed {
                    let text = self.text(e.opening_element.span);
                    self.report(
                        Code::LintMapKey,
                        e.opening_element.span,
                        format!("{text}: an element a `.map` makes takes a `key`"),
                    );
                }
            }
            Expression::JSXFragment(f) => {
                self.report(
                    Code::LintMapKey,
                    f.span,
                    "a fragment a `.map` makes takes no `key`: return an element with a `key`",
                );
            }
            Expression::ConditionalExpression(c) => {
                self.map_key(&c.consequent);
                self.map_key(&c.alternate);
            }
            _ => {}
        }
    }

    fn element(&mut self, e: &JSXElement<'_>) {
        for a in &e.opening_element.attributes {
            match a {
                JSXAttributeItem::Attribute(a) => match &a.value {
                    Some(JSXAttributeValue::ExpressionContainer(c)) => {
                        self.jsx_expression(&c.expression)
                    }
                    Some(JSXAttributeValue::Element(e)) => self.element(e),
                    Some(JSXAttributeValue::Fragment(f)) => self.fragment(f),
                    Some(JSXAttributeValue::StringLiteral(_)) | None => {}
                },
                JSXAttributeItem::SpreadAttribute(s) => self.value(&s.argument),
            }
        }
        self.children(&e.children);
    }

    fn fragment(&mut self, f: &JSXFragment<'_>) {
        self.children(&f.children);
    }

    fn children(&mut self, children: &[JSXChild<'_>]) {
        for c in children {
            match c {
                JSXChild::Text(_) => {}
                JSXChild::Element(e) => self.element(e),
                JSXChild::Fragment(f) => self.fragment(f),
                JSXChild::ExpressionContainer(c) => self.jsx_expression(&c.expression),
                JSXChild::Spread(s) => self.value(&s.expression),
            }
        }
    }

    fn jsx_expression(&mut self, e: &JSXExpression<'_>) {
        if let Some(expr) = e.as_expression() {
            self.value(expr);
        }
    }
}

/// Whether an expression a function returns is JSX: an element, a fragment, `null`, or a
/// conditional of them.
fn returns_jsx(e: &Expression<'_>) -> bool {
    match e.get_inner_expression() {
        Expression::JSXElement(_) | Expression::JSXFragment(_) | Expression::NullLiteral(_) => true,
        Expression::ConditionalExpression(c) => {
            returns_jsx(&c.consequent) && returns_jsx(&c.alternate)
        }
        _ => false,
    }
}

/// What an arrow function returns: its expression body, or the arguments of its body's
/// return statements.
fn arrow_returns<'e, 'a>(arrow: &'e ArrowFunctionExpression<'a>) -> Vec<&'e Expression<'a>> {
    match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => body
            .statements
            .iter()
            .filter_map(|s| match s {
                Statement::ReturnStatement(r) => r.argument.as_ref(),
                _ => None,
            })
            .collect(),
        other => other.as_expression().into_iter().collect(),
    }
}

fn is_jsx_arrow(arrow: &ArrowFunctionExpression<'_>) -> bool {
    let returned = arrow_returns(arrow);
    !returned.is_empty() && returned.iter().all(|e| returns_jsx(e))
}

fn span_of_statement(s: &Statement<'_>) -> Span {
    GetSpan::span(s)
}

fn span_of_expression(e: &Expression<'_>) -> Span {
    GetSpan::span(e)
}
