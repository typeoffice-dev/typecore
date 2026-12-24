//! The names a module reads and what binds each: what a copy of a part of the module needs where
//! it is written, an import of the module or a declaration of its own.

use std::collections::BTreeMap;
use std::ops::Range;

use oxc::ast::AstKind;
use oxc::ast::ast::{
    ExportDefaultDeclarationKind, IdentifierReference, JSXElementName, JSXMemberExpressionObject,
    Program, Statement,
};
use oxc::semantic::{AstNodes, NodeId, Semantic, SymbolId};
use oxc::span::{GetSpan, Span};

use crate::edit::{EditError, parsed};

/// What binds a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundBy {
    /// An import: the specifier as written, and what it takes from the module (none: the default
    /// export, `*`: all of it).
    Import {
        specifier: String,
        imported: Option<String>,
    },
    /// A declaration at the top level of the module.
    Module,
    /// A function or a block inside the module: a parameter, a variable of its body.
    Inside,
    /// The language, which every module has: `Math`, and the types a build takes out.
    Language,
    /// Nothing the module writes.
    Nothing,
}

/// The names a module reads without binding them, in byte order: those ECMA-262 gives the
/// global object, but for `Date`, which a document's modules do not have.
const LANGUAGE: &[&str] = &[
    "AggregateError",
    "Array",
    "ArrayBuffer",
    "Atomics",
    "BigInt",
    "BigInt64Array",
    "BigUint64Array",
    "Boolean",
    "DataView",
    "Error",
    "EvalError",
    "FinalizationRegistry",
    "Float16Array",
    "Float32Array",
    "Float64Array",
    "Function",
    "Infinity",
    "Int16Array",
    "Int32Array",
    "Int8Array",
    "Iterator",
    "JSON",
    "Map",
    "Math",
    "NaN",
    "Number",
    "Object",
    "Promise",
    "Proxy",
    "RangeError",
    "ReferenceError",
    "Reflect",
    "RegExp",
    "Set",
    "SharedArrayBuffer",
    "String",
    "Symbol",
    "SyntaxError",
    "TypeError",
    "URIError",
    "Uint16Array",
    "Uint32Array",
    "Uint8Array",
    "Uint8ClampedArray",
    "WeakMap",
    "WeakRef",
    "WeakSet",
    "arguments",
    "decodeURI",
    "decodeURIComponent",
    "encodeURI",
    "encodeURIComponent",
    "eval",
    "globalThis",
    "isFinite",
    "isNaN",
    "parseFloat",
    "parseInt",
    "undefined",
];

/// A name a part of a module reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadName {
    pub name: String,
    pub bound: BoundBy,
}

/// A declaration at the top level of a module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    /// The names it binds, in the order written.
    pub names: Vec<String>,
    /// Where it is written, without the `export` or `export default` before it.
    pub range: Range<usize>,
    /// Whether what it binds stays as it is declared: the module assigns none of its names
    /// anew, declares none again, and reads none in a statement that declares nothing
    /// (`list.push(1);`).
    pub settled: bool,
}

/// A name of the module: one binding, or one name nothing binds.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Named {
    name: String,
    bound: BoundBy,
    /// Where it is bound; none for a name nothing binds.
    at: Option<Range<usize>>,
}

/// A place that writes a name.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Place {
    range: Range<usize>,
    /// Its name, in [`ModuleNames::named`].
    named: usize,
    /// Whether it stands for a key too (`{ fill }`), which stays when the name changes.
    keyed: bool,
    /// Whether the place binds the name rather than reads it.
    binds: bool,
}

/// The names of one module.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModuleNames {
    named: Vec<Named>,
    /// Every place that writes one of them, in the order written.
    places: Vec<Place>,
    declared: Vec<Declared>,
    /// What does more than state a value ([`ModuleNames::states`]).
    running: Vec<Range<usize>>,
}

fn range(span: Span) -> Range<usize> {
    span.start as usize..span.end as usize
}

fn inside(inner: &Range<usize>, outer: &Range<usize>) -> bool {
    outer.start <= inner.start && inner.end <= outer.end
}

impl ModuleNames {
    /// The names `part` of the module reads and does not bind itself, each once, in the order
    /// first read.
    #[must_use]
    pub fn read_in(&self, part: &Range<usize>) -> Vec<ReadName> {
        let mut seen = Vec::new();
        for place in self.within(part).filter(|p| !p.binds) {
            let bound_there = self.named[place.named]
                .at
                .as_ref()
                .is_some_and(|at| inside(at, part));
            if !bound_there && !seen.contains(&place.named) {
                seen.push(place.named);
            }
        }
        seen.into_iter()
            .map(|n| ReadName {
                name: self.named[n].name.clone(),
                bound: self.named[n].bound.clone(),
            })
            .collect()
    }

    /// Whether `part` of the module reads `name`, a binding of the module's top level.
    #[must_use]
    pub fn reads(&self, part: &Range<usize>, name: &str) -> bool {
        self.within(part).any(|place| {
            let read = &self.named[place.named];
            let top = matches!(read.bound, BoundBy::Import { .. } | BoundBy::Module);
            !place.binds && top && read.name == name
        })
    }

    /// The top-level declaration that binds `name`.
    #[must_use]
    pub fn declaration(&self, name: &str) -> Option<&Declared> {
        self.declared
            .iter()
            .find(|d| d.names.iter().any(|n| n == name))
    }

    /// Whether the module writes `name` anywhere as a name, bound by it or not.
    #[must_use]
    pub fn writes(&self, name: &str) -> bool {
        self.named.iter().any(|n| n.name == name)
    }

    /// What binds `name` at the top level of the module; none for a name it does not bind there.
    #[must_use]
    pub fn bound(&self, name: &str) -> Option<&BoundBy> {
        self.named
            .iter()
            .filter(|n| matches!(n.bound, BoundBy::Import { .. } | BoundBy::Module))
            .find(|n| n.name == name)
            .map(|n| &n.bound)
    }

    /// Whether a function or a block inside the module binds `name`.
    #[must_use]
    pub fn binds_inside(&self, name: &str) -> bool {
        self.named
            .iter()
            .any(|n| n.name == name && n.bound == BoundBy::Inside)
    }

    /// The local names of the module's imports, each with the specifier and what it imports.
    pub fn imports(&self) -> impl Iterator<Item = (&str, &str, Option<&str>)> {
        self.named.iter().filter_map(|n| match &n.bound {
            BoundBy::Import {
                specifier,
                imported,
            } => Some((n.name.as_str(), specifier.as_str(), imported.as_deref())),
            _ => None,
        })
    }

    /// The edits that write the binding `name` of the module's top level as `new` in `part`.
    /// `new` is to be a name the module does not write ([`ModuleNames::writes`]), which no
    /// function inside `part` can then take for its own.
    #[must_use]
    pub fn renamed(
        &self,
        part: &Range<usize>,
        name: &str,
        new: &str,
    ) -> Vec<(Range<usize>, String)> {
        let of = |n: &Named| {
            n.name == name && matches!(n.bound, BoundBy::Import { .. } | BoundBy::Module)
        };
        self.within(part)
            .filter(|p| of(&self.named[p.named]))
            .map(|p| {
                let text = match p.keyed {
                    true => format!("{name}: {new}"),
                    false => new.to_string(),
                };
                (p.range.clone(), text)
            })
            .collect()
    }

    /// Whether `part` only states values: literals, elements, objects and arrays of them, and
    /// names with their members. Nothing in it is computed, called, assigned or declared.
    #[must_use]
    pub fn states(&self, part: &Range<usize>) -> bool {
        !self.running.iter().any(|r| inside(r, part))
    }

    fn within(&self, part: &Range<usize>) -> impl Iterator<Item = &Place> {
        let from = self.places.partition_point(|p| p.range.start < part.start);
        let end = part.end;
        self.places[from..]
            .iter()
            .take_while(move |p| p.range.start < end)
    }
}

/// The identifier a tag starts with: the component of `<Card>`, the object of `<S.Card>`.
fn root<'t, 'a>(name: &'t JSXElementName<'a>) -> Option<&'t IdentifierReference<'a>> {
    let mut object = match name {
        JSXElementName::IdentifierReference(r) => return Some(r),
        JSXElementName::MemberExpression(m) => &m.object,
        _ => return None,
    };
    loop {
        match object {
            JSXMemberExpressionObject::IdentifierReference(r) => return Some(r),
            JSXMemberExpressionObject::MemberExpression(m) => object = &m.object,
            JSXMemberExpressionObject::ThisExpression(_) => return None,
        }
    }
}

/// Whether the name written at `node` stands for a key too.
fn keyed(nodes: &AstNodes<'_>, node: NodeId) -> bool {
    let parent = nodes.parent_id(node);
    match nodes.kind(parent) {
        AstKind::ObjectProperty(p) => p.shorthand,
        AstKind::BindingProperty(p) => p.shorthand,
        AstKind::AssignmentTargetPropertyIdentifier(_) => true,
        // `{ fill = 1 }` in a pattern.
        AstKind::AssignmentPattern(_) => {
            matches!(nodes.parent_kind(parent), AstKind::BindingProperty(p) if p.shorthand)
        }
        _ => false,
    }
}

/// Whether a node of the kind states a value, or is a part of one that does.
fn states(kind: AstKind<'_>) -> bool {
    match kind {
        AstKind::JSXElement(_)
        | AstKind::JSXOpeningElement(_)
        | AstKind::JSXClosingElement(_)
        | AstKind::JSXFragment(_)
        | AstKind::JSXOpeningFragment(_)
        | AstKind::JSXClosingFragment(_)
        | AstKind::JSXAttribute(_)
        | AstKind::JSXSpreadAttribute(_)
        | AstKind::JSXExpressionContainer(_)
        | AstKind::JSXEmptyExpression(_)
        | AstKind::JSXText(_)
        | AstKind::JSXIdentifier(_)
        | AstKind::JSXNamespacedName(_)
        | AstKind::JSXMemberExpression(_)
        | AstKind::IdentifierReference(_)
        | AstKind::IdentifierName(_)
        | AstKind::StringLiteral(_)
        | AstKind::NumericLiteral(_)
        | AstKind::BooleanLiteral(_)
        | AstKind::NullLiteral(_)
        | AstKind::TemplateElement(_)
        | AstKind::ObjectExpression(_)
        | AstKind::ObjectProperty(_)
        | AstKind::ArrayExpression(_)
        | AstKind::Elision(_)
        | AstKind::SpreadElement(_)
        | AstKind::StaticMemberExpression(_)
        | AstKind::ParenthesizedExpression(_)
        | AstKind::TSAsExpression(_)
        | AstKind::TSTypeReference(_) => true,
        AstKind::TemplateLiteral(t) => t.expressions.is_empty(),
        AstKind::UnaryExpression(u) => u.operator.is_arithmetic(),
        _ => false,
    }
}

/// The declaration `statement` writes at the top level of a module, without its `export`.
fn declaration(statement: &Statement<'_>) -> Option<Span> {
    match statement {
        Statement::ExportDeclaration(e) => Some(e.declaration.span()),
        Statement::ExportDefaultDeclaration(e) => match &e.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(f) => Some(f.span),
            ExportDefaultDeclarationKind::ClassDeclaration(c) => Some(c.span),
            ExportDefaultDeclarationKind::TSInterfaceDeclaration(i) => Some(i.span),
            _ => None,
        },
        s if s.is_declaration() => Some(s.span()),
        _ => None,
    }
}

/// The module read, its names being gathered.
struct Reading<'s, 'a> {
    semantic: &'s Semantic<'a>,
    names: ModuleNames,
    symbols: BTreeMap<SymbolId, usize>,
    /// The names the module does not bind, each with whether the language has it.
    unbound: BTreeMap<(String, bool), usize>,
}

impl Reading<'_, '_> {
    fn bound_by(&self, symbol: SymbolId) -> BoundBy {
        let (scoping, nodes) = (self.semantic.scoping(), self.semantic.nodes());
        let declaration = scoping.symbol_declaration(symbol);
        let import = |imported: Option<String>| match nodes.parent_kind(declaration) {
            AstKind::ImportDeclaration(i) => BoundBy::Import {
                specifier: i.source.value.to_string(),
                imported,
            },
            _ => BoundBy::Module,
        };
        match nodes.kind(declaration) {
            AstKind::ImportSpecifier(s) => {
                let name = s.imported.name().to_string();
                import((name != "default").then_some(name))
            }
            AstKind::ImportDefaultSpecifier(_) => import(None),
            AstKind::ImportNamespaceSpecifier(_) => import(Some("*".to_string())),
            _ if scoping.symbol_scope_id(symbol) == scoping.root_scope_id() => BoundBy::Module,
            _ => BoundBy::Inside,
        }
    }

    /// The name of `symbol`, or `name` that the module does not bind and reads as a type alone
    /// or as a value.
    fn named(&mut self, symbol: Option<SymbolId>, name: &str, typed: bool) -> usize {
        let next = self.names.named.len();
        let Some(symbol) = symbol else {
            let bound = match typed || LANGUAGE.binary_search(&name).is_ok() {
                true => BoundBy::Language,
                false => BoundBy::Nothing,
            };
            let unbound = (name.to_string(), bound == BoundBy::Language);
            return *self.unbound.entry(unbound).or_insert_with(|| {
                self.names.named.push(Named {
                    name: name.to_string(),
                    bound,
                    at: None,
                });
                next
            });
        };
        if let Some(at) = self.symbols.get(&symbol) {
            return *at;
        }
        let bound = self.bound_by(symbol);
        self.names.named.push(Named {
            name: self.semantic.scoping().symbol_name(symbol).to_string(),
            bound,
            at: Some(range(self.semantic.scoping().symbol_span(symbol))),
        });
        self.symbols.insert(symbol, next);
        next
    }

    /// The name `reference` reads.
    fn read(&mut self, reference: &IdentifierReference<'_>) -> usize {
        let semantic = self.semantic;
        let read = reference
            .reference_id
            .get()
            .map(|id| semantic.scoping().get_reference(id));
        let typed = read.is_some_and(|r| r.is_type() && !r.is_value());
        self.named(read.and_then(|r| r.symbol_id()), &reference.name, typed)
    }

    fn place(&mut self, node: NodeId, span: Span, named: usize, binds: bool) {
        self.names.places.push(Place {
            range: range(span),
            named,
            keyed: keyed(self.semantic.nodes(), node),
            binds,
        });
    }

    fn places(&mut self) {
        let mut tags = Vec::new();
        let semantic = self.semantic;
        for node in semantic.nodes().iter() {
            let kind = node.kind();
            if !states(kind) {
                self.names.running.push(range(kind.span()));
            }
            match kind {
                // `const` of `as const` is no name.
                AstKind::IdentifierReference(r) if r.name != "const" => {
                    let named = self.read(r);
                    self.place(node.id(), r.span, named, false);
                }
                AstKind::BindingIdentifier(b) => {
                    let named = self.named(b.symbol_id.get(), &b.name, false);
                    self.place(node.id(), b.span, named, true);
                }
                AstKind::JSXElement(e) => {
                    let close = e.closing_element.as_ref().and_then(|c| root(&c.name));
                    if let (Some(open), Some(close)) = (root(&e.opening_element.name), close) {
                        tags.push((node.id(), open, close.span));
                    }
                }
                _ => {}
            }
        }
        self.names.places.sort_by_key(|p| p.range.start);
        // A closing tag names its component again.
        let read = self.names.places.len();
        for (node, open, close) in tags {
            let at = |p: &Place| p.range.start.cmp(&(close.start as usize));
            if self.names.places[..read].binary_search_by(at).is_err() {
                let named = self.read(open);
                self.place(node, close, named, false);
            }
        }
        self.names.places.sort_by_key(|p| p.range.start);
    }

    fn declared(&mut self, program: &Program<'_>) {
        let scoping = self.semantic.scoping();
        let mut top: Vec<SymbolId> = scoping
            .symbol_ids()
            .filter(|s| scoping.symbol_scope_id(*s) == scoping.root_scope_id())
            .collect();
        top.sort_by_key(|s| scoping.symbol_span(*s).start);
        let loose: Vec<Range<usize>> = program
            .body
            .iter()
            .filter(|s| !s.is_declaration() && !s.is_module_declaration())
            .map(|s| range(s.span()))
            .collect();
        let settled = |symbol: SymbolId| {
            !scoping.symbol_is_mutated(symbol)
                && scoping.symbol_redeclarations(symbol).is_empty()
                && !scoping.get_resolved_references(symbol).any(|r| {
                    let at = range(self.semantic.nodes().kind(r.node_id()).span());
                    loose.iter().any(|l| inside(&at, l))
                })
        };
        for span in program.body.iter().filter_map(declaration) {
            let whole = range(span);
            let symbols: Vec<SymbolId> = top
                .iter()
                .copied()
                .filter(|s| inside(&range(scoping.symbol_span(*s)), &whole))
                .collect();
            self.names.declared.push(Declared {
                names: symbols
                    .iter()
                    .map(|s| scoping.symbol_name(*s).to_string())
                    .collect(),
                range: whole,
                settled: symbols.into_iter().all(settled),
            });
        }
    }
}

/// The names of the module `text` at `path`.
///
/// # Errors
///
/// [`EditError`] for a text that does not parse.
pub fn module_names(path: &str, text: &str) -> Result<ModuleNames, EditError> {
    parsed(path, text, |program, semantic| {
        let mut reading = Reading {
            semantic,
            names: ModuleNames::default(),
            symbols: BTreeMap::new(),
            unbound: BTreeMap::new(),
        };
        reading.places();
        reading.declared(program);
        reading.names
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODULE: &str = r##"import { Layout, Shape, rgb } from "@typecore/components";
import * as styles from "../styles";
import brand, { accent as tone } from "../theme";
import type { Look } from "../looks";

const margin = 24, gap = 12;
const { fill, line: edge = gap } = styles.box;
let count = 0;
count += 1;
const marks = ["a"];
marks.push("b");
export const wide: Look = "wide";
export function Rule({ at }: { at: number }) {
  const inner = at + margin;
  return <Shape frame={{ x: inner, margin }}>{at}</Shape>;
}

export default function Master() {
  const own = 1;
  return (
    <Layout key="a" {...styles.body} color={tone}>
      <Rule at={margin}></Rule>
      <styles.Card look={{ fill, "a b": [-1, "x" as const] }}></styles.Card>
      {[1, 2].map((n) => <Shape key={n} fill={fill} own={own} brand={brand} size={Math.max(n, gap)} />)}
    </Layout>
  );
}
"##;

    /// Where `text` is written in [`MODULE`], from its `nth` occurrence.
    fn at(text: &str, nth: usize) -> Range<usize> {
        let (start, _) = MODULE.match_indices(text).nth(nth).unwrap();
        start..start + text.len()
    }

    fn layout() -> Range<usize> {
        at("<Layout", 0).start..at("</Layout>", 0).end
    }

    fn import(specifier: &str, imported: Option<&str>) -> BoundBy {
        BoundBy::Import {
            specifier: specifier.to_string(),
            imported: imported.map(str::to_string),
        }
    }

    /// `part` of [`MODULE`] with `edits` made.
    fn edited(part: &Range<usize>, edits: Vec<(Range<usize>, String)>) -> String {
        let mut text = MODULE.to_string();
        let mut end = part.end;
        for (range, new) in edits.into_iter().rev() {
            end = end + new.len() - range.len();
            text.replace_range(range, &new);
        }
        text[part.start..end].to_string()
    }

    #[test]
    fn a_part_answers_the_names_it_reads_and_what_binds_each() {
        let names = module_names("masters/a.tsx", MODULE).unwrap();
        let read: Vec<(String, BoundBy)> = names
            .read_in(&layout())
            .into_iter()
            .map(|r| (r.name, r.bound))
            .collect();
        let components = "@typecore/components";
        assert_eq!(
            read,
            [
                ("Layout", import(components, Some("Layout"))),
                ("styles", import("../styles", Some("*"))),
                ("tone", import("../theme", Some("accent"))),
                ("Rule", BoundBy::Module),
                ("margin", BoundBy::Module),
                ("fill", BoundBy::Module),
                ("Shape", import(components, Some("Shape"))),
                ("own", BoundBy::Inside),
                ("brand", import("../theme", None)),
                ("Math", BoundBy::Language),
                ("gap", BoundBy::Module),
            ]
            .map(|(name, bound)| (name.to_string(), bound)),
            "a name the part binds itself (n) is not one it reads"
        );
        // A type is read as a value is.
        let wide = names.declaration("wide").unwrap();
        let read = names.read_in(&wide.range);
        assert_eq!(read[0].name, "Look");
        assert_eq!(read[0].bound, import("../looks", Some("Look")));
    }

    #[test]
    fn a_name_of_the_language_is_told_from_one_nothing_binds() {
        assert!(LANGUAGE.is_sorted());
        let text = "export default (x: Record<string, 1>) => [x, parseInt(\"1\"), secret, Date];";
        let names = module_names("a.tsx", text).unwrap();
        let read: Vec<(String, BoundBy)> = names
            .read_in(&(0..text.len()))
            .into_iter()
            .map(|r| (r.name, r.bound))
            .collect();
        assert_eq!(
            read,
            [
                ("Record", BoundBy::Language),
                ("parseInt", BoundBy::Language),
                ("secret", BoundBy::Nothing),
                ("Date", BoundBy::Nothing),
            ]
            .map(|(name, bound)| (name.to_string(), bound))
        );
    }

    #[test]
    fn a_declaration_answers_its_names_its_text_and_whether_it_stays() {
        let names = module_names("masters/a.tsx", MODULE).unwrap();
        let of = |name: &str| {
            let d = names.declaration(name).unwrap();
            (d.names.join(" "), &MODULE[d.range.clone()], d.settled)
        };
        assert_eq!(
            of("gap"),
            ("margin gap".into(), "const margin = 24, gap = 12;", true)
        );
        assert_eq!(
            of("edge"),
            (
                "fill edge".into(),
                "const { fill, line: edge = gap } = styles.box;",
                true
            )
        );
        assert_eq!(of("wide").1, "const wide: Look = \"wide\";");
        assert!(of("Rule").1.starts_with("function Rule("));
        assert!(of("Master").1.starts_with("function Master("));
        // Assigned anew, and changed by a statement of the module.
        assert_eq!(of("count"), ("count".into(), "let count = 0;", false));
        assert_eq!(
            of("marks"),
            ("marks".into(), "const marks = [\"a\"];", false)
        );
        assert_eq!(
            names.declaration("styles"),
            None,
            "an import declares nothing"
        );
        assert_eq!(names.bound("styles"), Some(&import("../styles", Some("*"))));
        assert_eq!(names.bound("margin"), Some(&BoundBy::Module));
        assert_eq!(names.bound("own"), None);
        assert!(names.binds_inside("own") && !names.binds_inside("margin"));
        assert!(names.writes("own") && names.writes("Math") && !names.writes("margin2"));
    }

    #[test]
    fn a_part_that_reads_a_binding_of_the_module_is_told_from_one_that_does_not() {
        let names = module_names("masters/a.tsx", MODULE).unwrap();
        let before = 0..layout().start;
        assert!(names.reads(&layout(), "brand") && !names.reads(&before, "brand"));
        assert!(
            names.reads(&before, "styles"),
            "an import does not read what it binds"
        );
        assert!(names.reads(&layout(), "Rule") && !names.reads(&layout(), "gap2"));
        assert!(!names.reads(&layout(), "own"), "a name a function binds");
    }

    #[test]
    fn a_name_is_renamed_where_a_part_writes_it() {
        let names = module_names("masters/a.tsx", MODULE).unwrap();
        let rename = |part: &Range<usize>, name: &str| {
            edited(part, names.renamed(part, name, &format!("{name}2")))
        };
        let rule = names.declaration("Rule").unwrap().range.clone();
        let text = rename(&rule, "margin");
        assert!(text.contains("const inner = at + margin2;"), "{text}");
        assert!(
            text.contains("frame={{ x: inner, margin: margin2 }}"),
            "a key keeps its name: {text}"
        );
        assert!(rename(&rule, "Rule").starts_with("function Rule2({ at }"));
        let text = rename(&layout(), "Rule");
        assert!(text.contains("<Rule2 at={margin}></Rule2>"), "{text}");
        let text = rename(&layout(), "styles");
        assert!(text.contains("{...styles2.body}"), "{text}");
        assert!(text.contains("<styles2.Card look="), "{text}");
        assert!(text.contains("></styles2.Card>"), "{text}");
        let pattern = names.declaration("fill").unwrap().range.clone();
        assert_eq!(
            rename(&pattern, "fill"),
            "const { fill: fill2, line: edge = gap } = styles.box;"
        );
        // A name a function binds is not the module's.
        assert!(names.renamed(&layout(), "own", "own2").is_empty());
    }

    #[test]
    fn a_part_that_states_values_runs_nothing() {
        let names = module_names("masters/a.tsx", MODULE).unwrap();
        let states = |text: &str| names.states(&at(text, 0));
        assert!(states("<Rule at={margin}></Rule>"));
        assert!(states("look={{ fill, \"a b\": [-1, \"x\" as const] }}"));
        assert!(states("{...styles.body}"));
        assert!(!states("size={Math.max(n, gap)}"), "a call");
        assert!(!states("at + margin"), "a computed value");
        assert!(!names.states(&layout()));
    }

    #[test]
    fn a_module_that_does_not_parse_answers_why() {
        assert!(module_names("a.tsx", "const a = ;").is_err());
    }
}
