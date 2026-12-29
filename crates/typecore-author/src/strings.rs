//! The strings a module writes: the specifiers it names other modules by, and the strings it
//! writes as values, each with the range of its literal. A caller that moves a module, or a file
//! the module names, reads here what to write anew.

use std::ops::Range;

use oxc::ast::AstKind;
use oxc::ast::ast::Expression;
use oxc::semantic::{AstNodes, NodeId};
use oxc::span::{GetSpan, Span};

use crate::edit::{EditError, parsed};
use crate::provenance::decoded;

/// A string a module writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StringAt {
    /// What it holds, unescaped (an attribute's with its character references decoded).
    pub value: String,
    /// Its literal, quotes included.
    pub range: Range<usize>,
    /// Whether it stands bare as an attribute's value (`src="a.png"`), where only a string with
    /// no escape can be written and any other expression goes in braces.
    pub attribute: bool,
}

/// The strings of one module, each list in the order written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModuleStrings {
    /// What it names other modules by: the source of an import (a type import among them), of a
    /// re-export (`export * from` among them), of an `import()` and of an import type.
    pub specifiers: Vec<StringAt>,
    /// The `import()`s that name their module by no string, each by the range of the expression
    /// that names it: which module it is shows only as this one runs.
    pub computed: Vec<Range<usize>>,
    /// The strings it writes as values, in a declaration, an argument, an attribute, an object or
    /// an array: string literals, and template literals with no substitutions. Left out are the
    /// strings that are no value (an object's key and a lookup by one, a type, a directive, a
    /// tagged template) and the text an element draws, a string written as its child.
    pub values: Vec<StringAt>,
}

/// What a string literal is where it stands.
enum Role {
    Specifier,
    Value,
    Attribute,
    Neither,
}

/// What the string literal `node` written at `span` is.
fn role(nodes: &AstNodes<'_>, node: NodeId, span: Span) -> Role {
    let when = |named: bool| match named {
        true => Role::Specifier,
        false => Role::Neither,
    };
    let unless = |key: bool| match key {
        true => Role::Neither,
        false => Role::Value,
    };
    let parent = nodes.parent_id(node);
    match nodes.kind(parent) {
        AstKind::ImportDeclaration(i) => when(i.source.span == span),
        AstKind::ExportFromDeclaration(e) => when(e.source.span == span),
        AstKind::ExportAllDeclaration(e) => when(e.source.span == span),
        AstKind::ImportExpression(e) => when(e.source.span() == span),
        AstKind::TSImportType(t) => when(t.source.span == span),
        AstKind::JSXAttribute(_) => Role::Attribute,
        AstKind::JSXExpressionContainer(_) => unless(!matches!(
            nodes.parent_kind(parent),
            AstKind::JSXAttribute(_)
        )),
        AstKind::ObjectProperty(p) => unless(p.key.span() == span),
        AstKind::BindingProperty(p) => unless(p.key.span() == span),
        AstKind::PropertyDefinition(p) => unless(p.key.span() == span),
        AstKind::AccessorProperty(p) => unless(p.key.span() == span),
        AstKind::AssignmentTargetPropertyProperty(p) => unless(p.name.span() == span),
        AstKind::ComputedMemberExpression(m) => unless(m.expression.span() == span),
        AstKind::TSEnumMember(m) => unless(m.id.span() == span),
        AstKind::MethodDefinition(_)
        | AstKind::Directive(_)
        | AstKind::TaggedTemplateExpression(_)
        | AstKind::ImportSpecifier(_)
        | AstKind::ExportSpecifier(_)
        | AstKind::ImportAttribute(_)
        | AstKind::TSLiteralType(_)
        | AstKind::TSPropertySignature(_)
        | AstKind::TSMethodSignature(_)
        | AstKind::TSExternalModuleReference(_)
        | AstKind::TSExternalModuleDeclaration(_) => Role::Neither,
        _ => Role::Value,
    }
}

/// Whether `expression` is a string as written: a string literal, or a template literal with no
/// substitutions.
fn is_string(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::StringLiteral(_) => true,
        Expression::TemplateLiteral(t) => t.expressions.is_empty(),
        _ => false,
    }
}

/// The strings the module `text` at `path` writes.
///
/// # Errors
///
/// [`EditError`] for a text that does not parse.
pub fn module_strings(path: &str, text: &str) -> Result<ModuleStrings, EditError> {
    parsed(path, text, |_, semantic| {
        let nodes = semantic.nodes();
        let mut out = ModuleStrings::default();
        for node in nodes.iter() {
            let (span, value) = match node.kind() {
                AstKind::StringLiteral(s) => (s.span, s.value.as_str()),
                AstKind::TemplateLiteral(t) if t.expressions.is_empty() => {
                    match t.quasis.first().and_then(|q| q.value.cooked.as_ref()) {
                        Some(cooked) => (t.span, cooked.as_str()),
                        None => continue,
                    }
                }
                AstKind::ImportExpression(e) if !is_string(&e.source) => {
                    let named = e.source.span();
                    out.computed.push(named.start as usize..named.end as usize);
                    continue;
                }
                _ => continue,
            };
            let role = role(nodes, node.id(), span);
            let attribute = matches!(role, Role::Attribute);
            let at = StringAt {
                value: match attribute {
                    true => decoded(value),
                    false => value.to_string(),
                },
                range: span.start as usize..span.end as usize,
                attribute,
            };
            match role {
                Role::Specifier => out.specifiers.push(at),
                Role::Value | Role::Attribute => out.values.push(at),
                Role::Neither => {}
            }
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODULE: &str = r##""use strict";
import { Picture, Slide } from "@typecore/components";
import type { Tone } from './tones';
import * as parts from "../parts";
export * from "./marks";
export { logo as "the logo" } from "./logo";

type Kind = "wide" | import("./kinds").Kind;
enum Photo { "first" = "img/first.png" }
const paths = { "img/key.png": "img/one.png", two: ["img/two.png", `img/three.png`] };
const looked = paths["img/key.png"];
const tagged = String.raw`img/tagged.png`;
const computed = `img/${looked}.png`;
const late = import("./late");
const later = [import(`./late`), import(`./${looked}`), import(looked)];

export default function One() {
  return (
    <Slide key="one" background={{ picture: 'img/back.png' as const }}>
      <Picture src="img/R&amp;D.png" alt={"img/four.png"} />
      <Text>{"img/drawn.png"} img/plain.png</Text>
      {looked === "img/five.png" ? <Picture src={load("img/six.png")} /> : null}
    </Slide>
  );
}
"##;

    #[test]
    fn a_modules_strings_are_its_specifiers_and_the_values_it_writes() {
        let strings = module_strings("slides/one.tsx", MODULE).unwrap();
        let of = |list: &[StringAt]| -> Vec<String> {
            list.iter()
                .map(|s| {
                    // The range is the literal's, quotes included.
                    assert!(
                        MODULE[s.range.clone()].starts_with(['"', '\'', '`']),
                        "{s:?}"
                    );
                    s.value.clone()
                })
                .collect()
        };
        assert_eq!(
            of(&strings.specifiers),
            [
                "@typecore/components",
                "./tones",
                "../parts",
                "./marks",
                "./logo",
                "./kinds",
                "./late",
                "./late"
            ]
        );
        let computed = strings.computed.iter().map(|at| &MODULE[at.clone()]);
        assert_eq!(computed.collect::<Vec<_>>(), ["`./${looked}`", "looked"]);
        assert_eq!(
            of(&strings.values),
            [
                "img/first.png",
                "img/one.png",
                "img/two.png",
                "img/three.png",
                "one",
                "img/back.png",
                "img/R&D.png",
                "img/four.png",
                "img/five.png",
                "img/six.png"
            ],
            "no key, no lookup, no type, no directive, no tagged or computed template, no text drawn"
        );
        let bare: Vec<&str> = strings
            .values
            .iter()
            .filter(|s| s.attribute)
            .map(|s| s.value.as_str())
            .collect();
        assert_eq!(bare, ["one", "img/R&D.png"]);
    }

    #[test]
    fn a_module_that_does_not_parse_answers_why() {
        assert!(module_strings("a.tsx", "const a = ;").is_err());
    }
}
