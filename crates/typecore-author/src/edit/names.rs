//! The names a piece of a module reads from around it: what has to mean the same where its text
//! is put for it to be the same there.

use std::ops::Range;

use oxc::ast::AstKind;
use oxc::semantic::Semantic;
use oxc::span::GetSpan;

use super::{EditError, parsed};

/// The names a piece of a module reads that are bound outside it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OuterNames {
    /// The names the module's top level binds, its imports and the components JSX names
    /// included, in source order, each once.
    pub module: Vec<String>,
    /// The names a scope around the piece binds below the module's top level: a parameter, a
    /// `map` item, a constant of the function it is written in.
    pub around: Vec<String>,
}

pub(super) fn inside(outer: &Range<usize>, inner: &Range<usize>) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

impl OuterNames {
    /// The names read within `selection` that are bound outside it, but for the reads `covered`
    /// answers for.
    pub(super) fn read(
        semantic: &Semantic<'_>,
        selection: &Range<usize>,
        covered: impl Fn(&Range<usize>) -> bool,
    ) -> OuterNames {
        let scoping = semantic.scoping();
        let mut out = OuterNames::default();
        for n in semantic.nodes().iter() {
            let AstKind::IdentifierReference(r) = n.kind() else {
                continue;
            };
            let at = r.span.start as usize..r.span.end as usize;
            if !inside(selection, &at) || covered(&at) {
                continue;
            }
            let Some(symbol) = r
                .reference_id
                .get()
                .and_then(|id| scoping.get_reference(id).symbol_id())
            else {
                continue;
            };
            let declared = scoping.symbol_span(symbol);
            let names = if scoping.symbol_scope_id(symbol) == scoping.root_scope_id() {
                &mut out.module
            } else if !inside(selection, &(declared.start as usize..declared.end as usize)) {
                &mut out.around
            } else {
                continue;
            };
            if !names.iter().any(|known| *known == r.name.as_str()) {
                names.push(r.name.to_string());
            }
        }
        out
    }
}

/// The names the source of the module at `path` reads within `range`, an element, a value or
/// what stands between an element's tags, that are bound outside it.
///
/// # Errors
///
/// A module that does not parse.
pub fn outer_names(
    path: &str,
    source: &str,
    range: &Range<usize>,
) -> Result<OuterNames, EditError> {
    parsed(path, source, |_, semantic| {
        OuterNames::read(semantic, range, |_| false)
    })
}

/// Whether a scope below the top level of the module at `path` binds each of `names` where byte
/// `at` stands: a text that reads them finds them there.
///
/// # Errors
///
/// A module that does not parse.
pub fn bound_around(
    path: &str,
    source: &str,
    at: usize,
    names: &[String],
) -> Result<bool, EditError> {
    parsed(path, source, |_, semantic| {
        let scoping = semantic.scoping();
        // The innermost node around the byte: a node comes after those it stands in.
        let innermost = semantic.nodes().iter().filter(|n| {
            let span = n.kind().span();
            span.start as usize <= at && at < span.end as usize
        });
        let scope = innermost
            .last()
            .map_or_else(|| scoping.root_scope_id(), |n| n.scope_id());
        names.iter().all(|name| {
            scoping
                .find_binding(scope, name.as_str().into())
                .is_some_and(|symbol| scoping.symbol_scope_id(symbol) != scoping.root_scope_id())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATH: &str = "slides/plan.tsx";
    const SLIDE: &str = "import { Shape, Slide, TextBox } from \"@typeslides/components\";\n\nconst brand = \"#1F4E79\";\n\nexport default function Plan({ items }) {\n  return (\n    <Slide>\n      <Shape fill={brand} name=\"Badge\" />\n      {items.map((it) => (\n        <TextBox key={it}>{it}</TextBox>\n      ))}\n    </Slide>\n  );\n}\n";

    fn piece(text: &str) -> Range<usize> {
        let start = SLIDE.find(text).unwrap();
        start..start + text.len()
    }

    #[test]
    fn the_names_a_piece_reads_from_outside_it_are_told_by_where_they_are_bound() {
        let names = |text| outer_names(PATH, SLIDE, &piece(text)).unwrap();
        // The tag it is written as and the constant its fill reads.
        let shape = names("<Shape fill={brand} name=\"Badge\" />");
        assert_eq!(shape.module, ["Shape", "brand"]);
        assert!(shape.around.is_empty(), "{shape:?}");
        // The item of the callback it stands in.
        let item = names("<TextBox key={it}>{it}</TextBox>");
        assert_eq!(item.around, ["it"]);
        // What a piece binds for itself is no name from outside it.
        let mapped =
            names("{items.map((it) => (\n        <TextBox key={it}>{it}</TextBox>\n      ))}");
        assert_eq!(mapped.around, ["items"]);
        // A value of its own reads nothing.
        assert_eq!(names("\"Badge\""), OuterNames::default());
    }

    #[test]
    fn a_name_is_bound_around_a_place_by_the_functions_it_stands_in() {
        let bound = |text: &str, name: &str| {
            bound_around(PATH, SLIDE, piece(text).start, &[name.to_string()]).unwrap()
        };
        assert!(bound("<TextBox key={it}>", "it"));
        assert!(bound("<TextBox key={it}>", "items"));
        assert!(bound("<Shape fill", "items"));
        assert!(!bound("<Shape fill", "it"));
        // A name of the module's top level is not one of a scope below it.
        assert!(!bound("<Shape fill", "brand"));
    }
}
