//! What a name refers to across modules: imports, exports, the function a component tag
//! names, and the declaration and pattern a binding comes from.

use super::*;

/// What the tag of a call names: a function component, or a component tag the document may draw
/// through a design of its own, with the design the call names as a literal.
enum Called {
    Function((String, u32)),
    Tag(String, Option<String>),
}

/// The `design` a JSX element names as a string literal, `prop` the prop a product names it by.
pub(super) fn design_literal(element: &JSXOpeningElement<'_>, prop: &str) -> Option<String> {
    element.attributes.iter().find_map(|a| match a {
        JSXAttributeItem::Attribute(attr) => match (&attr.name, &attr.value) {
            (JSXAttributeName::Identifier(name), Some(JSXAttributeValue::StringLiteral(value)))
                if name.name == prop =>
            {
                Some(value.value.to_string())
            }
            _ => None,
        },
        JSXAttributeItem::SpreadAttribute(_) => None,
    })
}

impl<'n, 's> Resolver<'n, 's> {
    /// The value at `path` under what `file` exports as `name` (none: its default export).
    pub(super) fn export(
        &self,
        file: &str,
        name: Option<&str>,
        path: &[String],
        site: usize,
    ) -> Option<LiteralSite> {
        self.module(file, |m| {
            let (e, binding) = m.exported(name)?;
            let found = m.expr(e, path, site)?;
            Some(match binding {
                Some(span) => found.via(Hop::Binding {
                    file: m.path.to_string(),
                    range: span.start as usize..span.end as usize,
                }),
                None => found,
            })
        })
        .flatten()
    }

    /// The file and start of the function the element of call `call_stack[site]` calls: a
    /// function component, or the tree design a call of a document component, or of a library
    /// component naming a document design or a library tree design, draws through
    /// (`docs/design/component-model.md`, expansion and evaluation).
    pub(super) fn component_of(&self, site: usize) -> Option<(String, u32)> {
        let call = self.node.call_stack.get(site)?;
        let called = self
            .module(&call.file, |m| {
                let start = offset(m.text, call.line, call.column)?;
                let element = m.element_at(start)?;
                let JSXElementName::IdentifierReference(id) = &element.opening_element.name else {
                    return None;
                };
                Some(match m.function_named(id) {
                    Some(found) => Called::Function(found),
                    None => Called::Tag(
                        m.imported_name(id),
                        design_literal(
                            &element.opening_element,
                            self.source.library().design_prop(),
                        ),
                    ),
                })
            })
            .flatten()?;
        match called {
            Called::Function(found) => Some(found),
            Called::Tag(tag, design) => match self.deck_design_module(&tag, design.as_deref()) {
                Some(module) => self.function_exported(&module, None),
                None => {
                    let module = self
                        .source
                        .library()
                        .library_design_module(&tag, design.as_deref())?;
                    self.function_exported(module, None)
                }
            },
        }
    }

    /// The module of the tree design a call of `tag` naming `design` (none: the default)
    /// draws through, from the document's own component records
    /// ([`ProductLibrary::document_design_module`]).
    pub(super) fn deck_design_module(&self, tag: &str, design: Option<&str>) -> Option<String> {
        let read = |path: &str| self.source.read(path).map(|text| text.to_string());
        self.source
            .library()
            .document_design_module(&read, tag, design)
    }

    /// The file and start of the function `file` exports as `name` (none: its default
    /// export).
    pub(super) fn function_exported(
        &self,
        file: &str,
        name: Option<&str>,
    ) -> Option<(String, u32)> {
        self.module(file, |m| {
            for statement in &m.program.body {
                match statement {
                    Statement::ExportDeclaration(e) => {
                        if let Declaration::FunctionDeclaration(f) = &e.declaration
                            && name.is_some()
                            && f.id.as_ref().map(|i| i.name.as_str()) == name
                        {
                            return Some((m.path.to_string(), f.span.start));
                        }
                    }
                    Statement::ExportDefaultDeclaration(e) if name.is_none() => {
                        if let ExportDefaultDeclarationKind::FunctionDeclaration(f) = &e.declaration
                        {
                            return Some((m.path.to_string(), f.span.start));
                        }
                    }
                    _ => {}
                }
            }
            let (e, _) = m.exported(name)?;
            m.function_of(e)
        })
        .flatten()
    }
}

impl<'a> Module<'a, '_, '_, '_> {
    /// The document path a relative import names, as the script host resolves it.
    pub(super) fn import(&self, specifier: &str) -> Option<String> {
        crate::index::resolve_import(self.path, specifier, |c| self.r.source.read(c).is_some())
    }

    /// The expression a module exports as `name` (none: its default export), and the name
    /// of the `const` binding it initialises, if it does.
    pub(super) fn exported(
        &self,
        name: Option<&str>,
    ) -> Option<(&'a Expression<'a>, Option<Span>)> {
        let mut local = None;
        for statement in &self.program.body {
            match statement {
                Statement::ExportDeclaration(e) => {
                    if let Declaration::VariableDeclaration(list) = &e.declaration
                        && list.kind.is_const()
                        && let Some(name) = name
                    {
                        for d in &list.declarations {
                            if let BindingPattern::BindingIdentifier(id) = &d.id
                                && id.name == name
                            {
                                return d.init.as_ref().map(|e| (e, Some(id.span)));
                            }
                        }
                    }
                }
                Statement::ExportNamedDeclaration(e) => {
                    for s in &e.specifiers {
                        if Some(s.exported.name().as_str()) == name {
                            local = Some(s.local.name().to_string());
                        }
                    }
                }
                Statement::ExportDefaultDeclaration(e) if name.is_none() => {
                    return e.declaration.as_expression().map(|e| (e, None));
                }
                _ => {}
            }
        }
        let local = local?;
        self.program
            .body
            .iter()
            .find_map(|statement| match statement {
                Statement::VariableDeclaration(list) if list.kind.is_const() => {
                    list.declarations.iter().find_map(|d| match &d.id {
                        BindingPattern::BindingIdentifier(id) if id.name == local.as_str() => {
                            d.init.as_ref().map(|e| (e, Some(id.span)))
                        }
                        _ => None,
                    })
                }
                _ => None,
            })
    }

    /// The file and start of the function a component tag names.
    pub(super) fn function_named(&self, id: &'a IdentifierReference<'a>) -> Option<(String, u32)> {
        let scoping = self.semantic.scoping();
        let symbol = scoping.get_reference(id.reference_id()).symbol_id()?;
        let nodes = self.semantic.nodes();
        let declaration = declaration_of(self.semantic, scoping.symbol_declaration(symbol))?;
        match nodes.kind(declaration) {
            AstKind::Function(f) => Some((self.path.to_string(), f.span.start)),
            AstKind::VariableDeclarator(d) => self.function_of(d.init.as_ref()?),
            AstKind::ImportSpecifier(s) => {
                let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
                    return None;
                };
                let file = self.import(&import.source.value)?;
                self.r
                    .function_exported(&file, Some(s.imported.name().as_str()))
            }
            AstKind::ImportDefaultSpecifier(_) => {
                let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
                    return None;
                };
                let file = self.import(&import.source.value)?;
                self.r.function_exported(&file, None)
            }
            _ => None,
        }
    }

    /// The name `id` is imported as, or its own name where it is no import.
    pub(super) fn imported_name(&self, id: &'a IdentifierReference<'a>) -> String {
        let scoping = self.semantic.scoping();
        let nodes = self.semantic.nodes();
        scoping
            .get_reference(id.reference_id())
            .symbol_id()
            .and_then(|symbol| declaration_of(self.semantic, scoping.symbol_declaration(symbol)))
            .and_then(|declaration| match nodes.kind(declaration) {
                AstKind::ImportSpecifier(s) => Some(s.imported.name().to_string()),
                _ => None,
            })
            .unwrap_or_else(|| id.name.to_string())
    }

    pub(super) fn function_of(&self, e: &'a Expression<'a>) -> Option<(String, u32)> {
        match e.get_inner_expression() {
            Expression::ArrowFunctionExpression(f) => Some((self.path.to_string(), f.span.start)),
            Expression::FunctionExpression(f) => Some((self.path.to_string(), f.span.start)),
            Expression::Identifier(id) => self.function_named(id),
            _ => None,
        }
    }
}

/// The declaration a binding belongs to: the node the binder recorded or the nearest of
/// its ancestors that declares (a variable, a parameter, an import or a function).
pub(super) fn declaration_of(semantic: &Semantic<'_>, recorded: NodeId) -> Option<NodeId> {
    let nodes = semantic.nodes();
    std::iter::once(recorded)
        .chain(nodes.ancestor_ids(recorded))
        .find(|id| {
            matches!(
                nodes.kind(*id),
                AstKind::VariableDeclarator(_)
                    | AstKind::FormalParameter(_)
                    | AstKind::ImportSpecifier(_)
                    | AstKind::ImportDefaultSpecifier(_)
                    | AstKind::ImportNamespaceSpecifier(_)
                    | AstKind::Function(_)
                    | AstKind::ArrowFunctionExpression(_)
                    | AstKind::Class(_)
            )
        })
}

/// The `.map(callback)` call whose callback is the function node `function`.
pub(super) fn map_call<'a>(
    semantic: &Semantic<'a>,
    function: NodeId,
) -> Option<&'a CallExpression<'a>> {
    let nodes = semantic.nodes();
    let span = match nodes.kind(function) {
        AstKind::ArrowFunctionExpression(f) => f.span,
        AstKind::Function(f) => f.span,
        _ => return None,
    };
    let AstKind::CallExpression(call) = nodes.parent_kind(function) else {
        return None;
    };
    let Expression::StaticMemberExpression(callee) = &call.callee else {
        return None;
    };
    (callee.property.name == "map" && call.arguments.first().is_some_and(|a| a.span() == span))
        .then_some(call)
}

/// The path of object keys to the binding at `span` inside a pattern, and the default it
/// is given there. Array patterns and rest elements other than an object's are not
/// followed.
pub(super) fn pattern_path<'a>(
    pattern: &'a BindingPattern<'a>,
    span: Span,
) -> Option<(Vec<String>, Option<&'a Expression<'a>>)> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => (id.span == span).then(|| (Vec::new(), None)),
        BindingPattern::AssignmentPattern(a) => {
            let (path, default) = pattern_path(&a.left, span)?;
            Some((path, default.or(Some(&a.right))))
        }
        BindingPattern::ObjectPattern(o) => {
            for p in &o.properties {
                if p.computed {
                    continue;
                }
                let key = match &p.key {
                    PropertyKey::StaticIdentifier(k) => k.name.to_string(),
                    k => k.static_name()?.to_string(),
                };
                if let Some((mut path, default)) = pattern_path(&p.value, span) {
                    path.insert(0, key);
                    return Some((path, default));
                }
            }
            // The rest of an object holds the props not named before it, at their own keys.
            let rest = o.rest.as_ref()?;
            pattern_path(&rest.argument, span)
        }
        BindingPattern::ArrayPattern(_) => None,
    }
}
