//! The component names a module's JSX elements are written with, each as the name it is
//! imported as (`import { KpiCard as Card }` gives `KpiCard`): what the host reads to know
//! which of the document's own components a module calls, so an edit of one of their designs runs
//! that module again (`docs/design/component-model.md`, library components and document
//! components). A name bound some other way counts as written; one more module run again is
//! all an extra name costs.

use std::collections::{BTreeMap, BTreeSet};

use oxc::allocator::Allocator;
use oxc::ast::ast::{
    ImportDeclarationSpecifier, JSXElementName, JSXOpeningElement, Program, Statement,
};
use oxc::ast_visit::{Visit, walk};
use oxc::parser::Parser;
use oxc::span::SourceType;

/// The names of `source`'s JSX element tags, each by the name it is imported as; empty for a
/// source that does not parse, whose transform reports it.
pub fn jsx_tags(path: &str, source: &str) -> BTreeSet<String> {
    let Ok(source_type) = SourceType::from_path(path) else {
        return BTreeSet::new();
    };
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();
    tags_of(&parsed.program)
}

fn tags_of(program: &Program<'_>) -> BTreeSet<String> {
    let mut imported = BTreeMap::new();
    for statement in &program.body {
        let Statement::ImportDeclaration(i) = statement else {
            continue;
        };
        for s in i.specifiers.iter().flatten() {
            if let ImportDeclarationSpecifier::ImportSpecifier(s) = s {
                imported.insert(s.local.name.to_string(), s.imported.name().to_string());
            }
        }
    }
    let mut tags = Tags {
        imported,
        out: BTreeSet::new(),
    };
    tags.visit_program(program);
    tags.out
}

struct Tags {
    imported: BTreeMap<String, String>,
    out: BTreeSet<String>,
}

impl Tags {
    fn named(&mut self, name: &str) {
        let name = self.imported.get(name).map_or(name, String::as_str);
        self.out.insert(name.to_string());
    }
}

impl<'a> Visit<'a> for Tags {
    fn visit_jsx_opening_element(&mut self, element: &JSXOpeningElement<'a>) {
        match &element.name {
            JSXElementName::IdentifierReference(ident) => self.named(&ident.name),
            JSXElementName::Identifier(ident) => self.named(&ident.name),
            JSXElementName::MemberExpression(member) => {
                self.out.insert(member.property.name.to_string());
            }
            JSXElementName::NamespacedName(_) | JSXElementName::ThisExpression(_) => {}
        }
        walk::walk_jsx_opening_element(self, element);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_named_as_imported() {
        let source = "import { KpiCard as Card } from \"../components\";\nimport { Slide } from \"@slideglance/components\";\nexport default <Slide><Card /><Loose /><lib.Badge /></Slide>;\n";
        let tags: Vec<String> = jsx_tags("slides/a.tsx", source).into_iter().collect();
        assert_eq!(tags, ["Badge", "KpiCard", "Loose", "Slide"]);
    }
}
