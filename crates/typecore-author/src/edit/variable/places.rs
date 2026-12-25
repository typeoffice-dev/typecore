//! Where document variables stand in a document: the places that read each of them, the
//! literals that hold the words of one without reading it, and a variable no place reads taken
//! out of its module.

use std::collections::BTreeMap;
use std::ops::Range;

use oxc::ast::AstKind;
use oxc::ast::ast::{Declaration, ImportDeclaration, ImportDeclarationSpecifier, Statement};
use oxc::semantic::{NodeId, Semantic, SymbolId};
use oxc::span::{GetSpan, Span};

use super::Use;
use crate::edit::{EditError, Patch, fail, js_string, parsed};
use crate::index::resolve_import;
use crate::provenance::Form;

/// A place of the document: a module and the bytes of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub file: String,
    pub range: Range<usize>,
}

fn range(span: Span) -> Range<usize> {
    span.start as usize..span.end as usize
}

/// The name of the file at `path` without its extension, which every specifier that names the
/// module holds.
fn stem(path: &str) -> &str {
    path.rsplit('/')
        .next()
        .and_then(|f| f.split('.').next())
        .unwrap_or(path)
}

/// The variables of `variables_module` the module `path` (`text`) reads, with the bytes of each
/// read, in the order of the imports and of the text: the resolved references of the local name
/// each import binds. `exists` answers whether the document holds a module at a path. The module
/// is parsed only when its text names the variables module's file stem, so one that cannot import
/// it costs a substring search. One that does not parse reads nothing.
pub fn variables_read(
    path: &str,
    text: &str,
    variables_module: &str,
    exists: &dyn Fn(&str) -> bool,
) -> Vec<(String, Range<usize>)> {
    if path == variables_module || !text.contains(stem(variables_module)) {
        return Vec::new();
    }
    parsed(path, text, |program, semantic| {
        let mut found = Vec::new();
        for statement in &program.body {
            let Statement::ImportDeclaration(i) = statement else {
                continue;
            };
            if resolve_import(path, &i.source.value, exists).as_deref() != Some(variables_module) {
                continue;
            }
            for s in i.specifiers.iter().flatten() {
                if let ImportDeclarationSpecifier::ImportSpecifier(s) = s {
                    let name = s.imported.name().to_string();
                    found.extend(
                        reads(semantic, s.local.symbol_id.get())
                            .into_iter()
                            .map(|r| (name.clone(), r)),
                    );
                }
            }
        }
        found
    })
    .unwrap_or_default()
}

/// The places that read each variable of `variables_module` among `modules`, in the order of
/// the modules and of each module's text ([`variables_read`]).
pub fn variable_places(
    modules: &[(&str, &str)],
    variables_module: &str,
) -> BTreeMap<String, Vec<Place>> {
    let exists = |c: &str| modules.iter().any(|(p, _)| *p == c);
    let mut out: BTreeMap<String, Vec<Place>> = BTreeMap::new();
    for (path, text) in modules {
        for (name, range) in variables_read(path, text, variables_module, &exists) {
            out.entry(name).or_default().push(Place {
                file: (*path).to_string(),
                range,
            });
        }
    }
    out
}

/// Where the binding `symbol` is read, in the order of the text.
fn reads(semantic: &Semantic<'_>, symbol: Option<SymbolId>) -> Vec<Range<usize>> {
    let Some(symbol) = symbol else {
        return Vec::new();
    };
    let mut out: Vec<_> = semantic
        .scoping()
        .get_resolved_references(symbol)
        .map(|r| range(semantic.nodes().kind(r.node_id()).span()))
        .collect();
    out.sort_by_key(|r| r.start);
    out
}

/// The words as a JSX text writes them.
fn as_jsx_text(words: &str) -> String {
    words
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Whether `raw` holds the piece at `range` as words of its own: a Latin letter or a digit at an
/// end of the piece does not go on in the text beside it (`2026` in `12026`). A Korean particle
/// after the piece is no part of it.
fn stands_alone(raw: &str, range: &Range<usize>) -> bool {
    let joined = |a: Option<char>, b: Option<char>| {
        a.zip(b)
            .is_some_and(|(a, b)| a.is_ascii_alphanumeric() && b.is_ascii_alphanumeric())
    };
    let piece = &raw[range.clone()];
    !joined(raw[..range.start].chars().next_back(), piece.chars().next())
        && !joined(piece.chars().next_back(), raw[range.end..].chars().next())
}

/// Whether the string at `node` is a value the document holds, not a part of the code: the
/// source of an import, a type, a key of an object or of an element, a directive, or what a value
/// is compared with.
fn is_value(semantic: &Semantic<'_>, node: NodeId, span: Span) -> bool {
    match semantic.nodes().parent_kind(node) {
        AstKind::ImportDeclaration(_)
        | AstKind::ImportExpression(_)
        | AstKind::ImportAttribute(_)
        | AstKind::ImportSpecifier(_)
        | AstKind::ExportFromDeclaration(_)
        | AstKind::ExportAllDeclaration(_)
        | AstKind::ExportSpecifier(_)
        | AstKind::Directive(_)
        | AstKind::TSLiteralType(_)
        | AstKind::TSImportType(_)
        | AstKind::TSEnumMember(_)
        | AstKind::TSExternalModuleReference(_)
        | AstKind::TSExternalModuleDeclaration(_)
        | AstKind::BinaryExpression(_)
        | AstKind::SwitchCase(_)
        | AstKind::StaticMemberExpression(_)
        | AstKind::ComputedMemberExpression(_)
        | AstKind::TaggedTemplateExpression(_) => false,
        AstKind::ObjectProperty(p) => p.key.span() != span,
        AstKind::JSXAttribute(a) => !a.is_key(),
        _ => true,
    }
}

/// The literals of the module `path` (`text`) that hold `words` and read no variable, in the
/// order of the text: every place the words stand by themselves in a text between tags, and every
/// string that is the words. A module that does not hold the words is not parsed, and one that
/// does not parse holds none.
pub fn equal_words(path: &str, text: &str, words: &str) -> Vec<Use> {
    let words = words.trim();
    let in_text = as_jsx_text(words);
    let quoted = js_string(words);
    let escaped = &quoted[1..quoted.len() - 1];
    if words.is_empty() || ![words, &in_text, escaped].iter().any(|w| text.contains(w)) {
        return Vec::new();
    }
    let found = parsed(path, text, |_, semantic| {
        let nodes = semantic.nodes();
        let mut found: Vec<(Range<usize>, Form)> = Vec::new();
        for node in nodes.iter() {
            match node.kind() {
                AstKind::JSXText(t) => {
                    let whole = range(t.span);
                    let raw = &text[whole.clone()];
                    found.extend(
                        raw.match_indices(in_text.as_str())
                            .map(|(at, piece)| at..at + piece.len())
                            .filter(|r| stands_alone(raw, r))
                            .map(|r| (whole.start + r.start..whole.start + r.end, Form::JsxText)),
                    );
                }
                AstKind::StringLiteral(s)
                    if s.value.trim() == words && is_value(semantic, node.id(), s.span) =>
                {
                    let form = match nodes.parent_kind(node.id()) {
                        AstKind::JSXAttribute(_) => Form::JsxAttribute,
                        _ => Form::Quoted,
                    };
                    found.push((range(s.span), form));
                }
                AstKind::TemplateLiteral(t)
                    if t.expressions.is_empty()
                        && is_value(semantic, node.id(), t.span)
                        && t.quasis
                            .first()
                            .and_then(|q| q.value.cooked.as_ref())
                            .is_some_and(|c| c.trim() == words) =>
                {
                    found.push((range(t.span), Form::Template));
                }
                _ => {}
            }
        }
        found.sort_by_key(|(r, _)| r.start);
        found
    });
    found
        .unwrap_or_default()
        .into_iter()
        .map(|(range, form)| Use {
            file: path.to_string(),
            range,
            form,
        })
        .collect()
}

/// The end of the line that holds byte `at`, past its line break.
fn line_after(source: &str, at: usize) -> usize {
    let rest = &source[at..];
    let blank = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    let rest = &rest[blank..];
    match rest {
        _ if rest.starts_with("\r\n") => at + blank + 2,
        _ if rest.starts_with('\n') => at + blank + 1,
        _ => at,
    }
}

/// The bytes that go with entry `i` of a list whose entries stand at `entries`: up to the next
/// entry, or from the one before for the last.
fn entry_with_comma(entries: &[Range<usize>], i: usize) -> Range<usize> {
    match (entries.get(i + 1), i.checked_sub(1)) {
        (Some(next), _) => entries[i].start..next.start,
        (None, Some(before)) => entries[before].end..entries[i].end,
        (None, None) => entries[i].clone(),
    }
}

/// What takes the name `name` out of the import `i`: the entry, or the whole statement with its
/// line where it imports nothing else.
fn import_without(source: &str, i: &ImportDeclaration<'_>, name: &str) -> Vec<Range<usize>> {
    let all: Vec<_> = i.specifiers.iter().flatten().collect();
    let named: Vec<_> = all
        .iter()
        .filter_map(|s| match s {
            ImportDeclarationSpecifier::ImportSpecifier(s) => {
                Some((s.imported.name() == name, range(s.span)))
            }
            _ => None,
        })
        .collect();
    if !named.iter().any(|(is, _)| *is) {
        return Vec::new();
    }
    if named.iter().all(|(is, _)| *is) && named.len() == all.len() {
        let statement = range(i.span);
        let with_its_line = statement.start..line_after(source, statement.end);
        return vec![with_its_line];
    }
    let entries: Vec<_> = named.iter().map(|(_, r)| r.clone()).collect();
    (0..named.len())
        .filter(|at| named[*at].0)
        .map(|at| entry_with_comma(&entries, at))
        .collect()
}

/// Takes the variable `name` out of the variables module: its declaration with its `@variable`
/// comment, and the imports of it that read it nowhere. A variable a place reads is refused, and
/// so is one another module exports again.
pub fn remove_variable(
    modules: &[(&str, &str)],
    variables_module: &str,
    name: &str,
) -> Result<Vec<Patch>, EditError> {
    let Some((_, source)) = modules.iter().find(|(p, _)| *p == variables_module) else {
        return fail(format!(
            "the document has no variables module {variables_module}"
        ));
    };
    let read = variable_places(modules, variables_module);
    if let Some(at) = read.get(name).and_then(|places| places.first()) {
        return fail(format!("{}: reads the variable `{name}`", at.file));
    }
    let declared = parsed(variables_module, source, |program, _| {
        program.body.iter().find_map(|statement| {
            let Statement::ExportDeclaration(e) = statement else {
                return None;
            };
            let Declaration::VariableDeclaration(list) = &e.declaration else {
                return None;
            };
            let names: Vec<_> = list
                .declarations
                .iter()
                .map(|d| (d.id.get_identifier_name(), range(d.span)))
                .collect();
            let at = names
                .iter()
                .position(|(n, _)| n.as_ref().is_some_and(|n| n.as_str() == name))?;
            if names.len() > 1 {
                let entries: Vec<_> = names.into_iter().map(|(_, r)| r).collect();
                return Some(entry_with_comma(&entries, at));
            }
            let start = program
                .comments
                .iter()
                .filter(|c| c.attached_to == e.span.start)
                .map(|c| c.span.start as usize)
                .find(|c| source[*c..].starts_with("/**"))
                .unwrap_or(e.span.start as usize);
            Some(start..line_after(source, e.span.end as usize))
        })
    })?;
    let Some(declared) = declared else {
        return fail(format!("{variables_module}: exports no variable `{name}`"));
    };
    let mut patches = vec![Patch::new(variables_module, declared, "")];
    let exists = |c: &str| modules.iter().any(|(p, _)| *p == c);
    for (path, text) in modules {
        if *path == variables_module || !text.contains(stem(variables_module)) {
            continue;
        }
        let names_it =
            |s: &str| resolve_import(path, s, exists).as_deref() == Some(variables_module);
        let (dropped, exported) = parsed(path, text, |program, _| {
            let mut dropped = Vec::new();
            let mut exported = false;
            for statement in &program.body {
                match statement {
                    Statement::ImportDeclaration(i) if names_it(&i.source.value) => {
                        dropped.extend(import_without(text, i, name));
                    }
                    Statement::ExportFromDeclaration(e) if names_it(&e.source.value) => {
                        exported |= e.specifiers.iter().any(|s| s.local.name() == name);
                    }
                    _ => {}
                }
            }
            (dropped, exported)
        })?;
        if exported {
            return fail(format!("{path}: exports the variable `{name}` again"));
        }
        patches.extend(dropped.into_iter().map(|r| Patch::new(path, r, "")));
    }
    Ok(patches)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::support::apply_to;
    use crate::edit::{VARIABLES, use_variable};

    const VARS: &str = "/** @variable {\"label\":\"발표일\",\"kind\":\"text\"} */\nexport const day = \"2026-10-20\";\n/** @variable {\"label\":\"고객사\",\"kind\":\"text\"} */\nexport const customer = \"한빛전자\";\n";
    const COVER: &str = "import { day } from \"../variables\";\n\nexport default (\n  <Slide>\n    <Text name=\"2026-10-20\">경영지원본부 · {day}</Text>\n    <Text>작성일 2026-10-20, 번호 2026-10-201</Text>\n    <Text>{\"2026-10-20\"}</Text>\n  </Slide>\n);\n";

    fn written(uses: &[Use], source: &str) -> Vec<(String, Form)> {
        uses.iter()
            .map(|u| (source[u.range.clone()].to_string(), u.form))
            .collect()
    }

    #[test]
    fn the_places_that_read_a_variable_are_told_in_the_order_of_the_text() {
        let twice =
            "import { day as when } from \"./variables\";\nexport const x = [when, when];\n";
        let modules = [(VARIABLES, VARS), ("slides/a.tsx", COVER), ("b.ts", twice)];
        let places = variable_places(&modules, VARIABLES);
        let files: Vec<_> = places["day"].iter().map(|p| p.file.as_str()).collect();
        assert_eq!(files, ["slides/a.tsx", "b.ts", "b.ts"]);
        assert_eq!(&COVER[places["day"][0].range.clone()], "day");
        assert!(places["day"][1].range.start < places["day"][2].range.start);
        assert!(!places.contains_key("customer"));
    }

    #[test]
    fn equal_words_are_found_in_texts_and_strings_and_point_at_the_variable() {
        let modules = [(VARIABLES, VARS), ("slides/a.tsx", COVER)];
        let found = equal_words("slides/a.tsx", COVER, "2026-10-20");
        assert_eq!(
            written(&found, COVER),
            [
                ("\"2026-10-20\"".to_string(), Form::JsxAttribute),
                ("2026-10-20".to_string(), Form::JsxText),
                ("\"2026-10-20\"".to_string(), Form::Quoted),
            ]
        );
        let patches = use_variable(&modules, VARIABLES, "day", None, &found).unwrap();
        let linked = apply_to("slides/a.tsx", COVER, &patches);
        assert!(linked.contains("<Text name={day}>경영지원본부 · {day}</Text>"));
        assert!(linked.contains("<Text>작성일 {day}, 번호 2026-10-201</Text>"));
        assert!(linked.contains("<Text>{day}</Text>"));
        assert!(equal_words("slides/a.tsx", COVER, " ").is_empty());
    }

    #[test]
    fn a_string_that_is_code_holds_no_words_of_the_document() {
        let code = "import x from \"a\";\ntype T = \"a\";\nconst o = { \"a\": 1 };\nexport const y = x === \"a\" ? o[\"a\"] : { b: \"a\" };\n";
        let found = equal_words("c.ts", code, "a");
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(code[..found[0].range.start].ends_with("b: "));
        // The key of an element names it and shows nowhere.
        let keyed = "export default <Text key=\"a\" name=\"a\" />;\n";
        let found = equal_words("e.tsx", keyed, "a");
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(keyed[..found[0].range.start].ends_with("name="));
        // A text writes `&` and `<` as character references.
        let text = "export default <Text>R&amp;D 센터</Text>;\n";
        let found = equal_words("d.tsx", text, "R&D 센터");
        assert_eq!(&text[found[0].range.clone()], "R&amp;D 센터");
    }

    #[test]
    fn a_variable_no_place_reads_goes_with_its_comment_and_its_imports() {
        let unread = "import { customer, day } from \"./variables\";\nexport const x = day;\n";
        let alone = "import { customer } from \"./variables\";\nexport const y = 1;\n";
        let modules = [(VARIABLES, VARS), ("b.ts", unread), ("c.ts", alone)];
        let patches = remove_variable(&modules, VARIABLES, "customer").unwrap();
        assert_eq!(
            apply_to(VARIABLES, VARS, &patches),
            "/** @variable {\"label\":\"발표일\",\"kind\":\"text\"} */\nexport const day = \"2026-10-20\";\n"
        );
        assert_eq!(
            apply_to("b.ts", unread, &patches),
            "import { day } from \"./variables\";\nexport const x = day;\n"
        );
        assert_eq!(apply_to("c.ts", alone, &patches), "export const y = 1;\n");
        assert!(remove_variable(&modules, VARIABLES, "day").is_err());
        assert!(remove_variable(&modules, VARIABLES, "none").is_err());
        let again = [
            (VARIABLES, VARS),
            ("d.ts", "export { customer } from \"./variables\";\n"),
        ];
        assert!(remove_variable(&again, VARIABLES, "customer").is_err());
    }

    #[test]
    fn a_variable_of_a_list_goes_alone() {
        let list = "export const a = 1, b = 2, c = 3;\n";
        let left = |name: &str| {
            let patches = remove_variable(&[(VARIABLES, list)], VARIABLES, name).unwrap();
            apply_to(VARIABLES, list, &patches)
        };
        assert_eq!(left("a"), "export const b = 2, c = 3;\n");
        assert_eq!(left("b"), "export const a = 1, c = 3;\n");
        assert_eq!(left("c"), "export const a = 1, b = 2;\n");
    }
}
