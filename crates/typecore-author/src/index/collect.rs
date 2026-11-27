//! The visitor that collects a module's JSX elements, each with the element whose children
//! hold it and what its tag names.

use oxc::ast::AstKind;
use oxc::ast::ast::{
    BindingPattern, JSXElement, JSXElementName, JSXExpression, JSXExpressionContainer,
    JSXMemberExpressionObject,
};
use oxc::ast_visit::{Visit, walk};
use oxc::semantic::{ReferenceId, Scoping, Semantic};

use super::{IndexedElement, Tag};
use crate::find::ranges;
use crate::library::Product;
use crate::sources::is_component_source;

pub(super) struct Collect<'s, 'a, 'm> {
    pub(super) source: &'s str,
    /// The product whose packages a component tag is imported from and whose runtime
    /// registers the names an element may give as a string.
    pub(super) product: Product,
    pub(super) scoping: &'m Scoping,
    pub(super) semantic: &'m Semantic<'a>,
    pub(super) elements: Vec<IndexedElement>,
    /// The starts of the `{children}` and `{props.children}` expressions.
    pub(super) children_exprs: Vec<usize>,
    /// The elements around the one being visited, innermost last.
    pub(super) stack: Vec<usize>,
}

impl<'a> Collect<'_, 'a, '_> {
    fn tag(&self, name: &JSXElementName<'a>) -> Tag {
        match name {
            JSXElementName::Identifier(id) => Tag::Intrinsic(id.name.to_string()),
            JSXElementName::NamespacedName(n) => {
                Tag::Intrinsic(format!("{}:{}", n.namespace.name, n.name.name))
            }
            JSXElementName::IdentifierReference(id) => {
                let bound = self
                    .scoping
                    .get_reference(id.reference_id())
                    .symbol_id()
                    .is_some();
                match bound {
                    true => self.binding(id.reference_id(), None),
                    // A capitalised name bound nowhere is passed to the JSX runtime as a
                    // string, which it takes as the component of that name when one is
                    // registered (the transform's `Unbound`).
                    false
                        if self
                            .product
                            .library
                            .registered_names()
                            .contains(id.name.as_str()) =>
                    {
                        Tag::Runtime(id.name.to_string())
                    }
                    false => Tag::Opaque,
                }
            }
            JSXElementName::MemberExpression(m) => match &m.object {
                JSXMemberExpressionObject::IdentifierReference(id) => {
                    self.binding(id.reference_id(), Some(m.property.name.as_str()))
                }
                _ => Tag::Opaque,
            },
            JSXElementName::ThisExpression(_) => Tag::Opaque,
        }
    }

    /// What the binding a reference names is, and for a member tag (`C.Shape`) its member.
    fn binding(&self, reference: ReferenceId, member: Option<&str>) -> Tag {
        let Some(symbol) = self.scoping.get_reference(reference).symbol_id() else {
            return Tag::Opaque;
        };
        let nodes = self.semantic.nodes();
        let declaration = self.scoping.symbol_declaration(symbol);
        let import = |declaration| match nodes.parent_kind(declaration) {
            AstKind::ImportDeclaration(i) => Some(i.source.value.to_string()),
            _ => None,
        };
        let runtime = |specifier: &str| is_component_source(self.product.components, specifier);
        match (nodes.kind(declaration), member) {
            (AstKind::ImportSpecifier(s), None) => {
                let Some(specifier) = import(declaration) else {
                    return Tag::Opaque;
                };
                let name = s.imported.name().to_string();
                if runtime(&specifier) {
                    Tag::Runtime(name)
                } else {
                    Tag::Imported {
                        specifier,
                        name: Some(name),
                    }
                }
            }
            (AstKind::ImportDefaultSpecifier(_), None) => match import(declaration) {
                Some(specifier) if !runtime(&specifier) => Tag::Imported {
                    specifier,
                    name: None,
                },
                _ => Tag::Opaque,
            },
            (AstKind::ImportNamespaceSpecifier(_), Some(member)) => match import(declaration) {
                Some(specifier) if runtime(&specifier) => Tag::Runtime(member.to_string()),
                Some(specifier) => Tag::Imported {
                    specifier,
                    name: Some(member.to_string()),
                },
                None => Tag::Opaque,
            },
            (AstKind::Function(f), None) => match &f.id {
                Some(id) => Tag::Local(id.name.to_string()),
                None => Tag::Opaque,
            },
            (AstKind::BindingIdentifier(id), None) => {
                // A `const` bound at the top level to a function.
                if self.scoping.symbol_scope_id(symbol) == self.scoping.root_scope_id() {
                    Tag::Local(id.name.to_string())
                } else {
                    Tag::Opaque
                }
            }
            (AstKind::VariableDeclarator(d), None) => match &d.id {
                BindingPattern::BindingIdentifier(id)
                    if self.scoping.symbol_scope_id(symbol) == self.scoping.root_scope_id() =>
                {
                    Tag::Local(id.name.to_string())
                }
                _ => Tag::Opaque,
            },
            _ => Tag::Opaque,
        }
    }
}

impl<'a> Visit<'a> for Collect<'_, 'a, '_> {
    fn visit_jsx_element(&mut self, element: &JSXElement<'a>) {
        let start = element.span.start as usize;
        let (parent, in_prop) = match self.stack.last() {
            Some(&around) => {
                let held = self.elements[around]
                    .ranges
                    .children
                    .as_ref()
                    .is_some_and(|c| c.start <= start && start < c.end);
                if held {
                    (Some(around), false)
                } else {
                    (None, true)
                }
            }
            None => (None, false),
        };
        let tag = self.tag(&element.opening_element.name);
        let (paragraph_run, takes_runs) = match &tag {
            Tag::Runtime(name) => (
                self.product.library.paragraph_runs().contains(name),
                self.product.library.run_parents().contains(name),
            ),
            _ => (false, false),
        };
        let i = self.elements.len();
        self.elements.push(IndexedElement {
            ranges: ranges(self.source, element),
            parent,
            in_prop,
            tag,
            paragraph_run,
            takes_runs,
        });
        self.stack.push(i);
        walk::walk_jsx_element(self, element);
        self.stack.pop();
    }

    fn visit_jsx_expression_container(&mut self, c: &JSXExpressionContainer<'a>) {
        let names_children = match &c.expression {
            JSXExpression::Identifier(id) => id.name == "children",
            JSXExpression::StaticMemberExpression(m) => m.property.name == "children",
            _ => false,
        };
        if names_children {
            self.children_exprs.push(c.span.start as usize);
        }
        walk::walk_jsx_expression_container(self, c);
    }
}
