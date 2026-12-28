//! A name imported into a module, through the import of its source the module has or a new
//! import line after the module's last.

use oxc::ast::ast::{ImportDeclarationSpecifier, Statement};
use typecore_registry::ProductComponents;

use super::{EditError, Patch, fail, parsed};
use crate::sources::is_component_source;

/// The specifier the module at document path `from` imports the module at `to` by: relative,
/// with no extension (`./theme`, `../variables`).
pub fn relative_specifier(from: &str, to: &str) -> String {
    let mut from_dir: Vec<&str> = from.split('/').collect();
    from_dir.pop();
    let to_parts: Vec<&str> = to.split('/').collect();
    let shared = from_dir
        .iter()
        .zip(&to_parts)
        .take_while(|(a, b)| a == b)
        .count();
    let mut parts: Vec<String> = Vec::new();
    for _ in shared..from_dir.len() {
        parts.push("..".into());
    }
    for p in &to_parts[shared..] {
        parts.push((*p).to_string());
    }
    let mut joined = parts.join("/");
    for ext in [".tsx", ".ts", ".jsx", ".js"] {
        if let Some(stem) = joined.strip_suffix(ext) {
            joined = stem.to_string();
            break;
        }
    }
    if joined.starts_with("..") {
        joined
    } else {
        format!("./{joined}")
    }
}

/// The patch that makes the module at `path` import `name` from `specifier`, or none when
/// it does already. `names_source` says whether a specifier the module writes names the
/// same module (`./theme` and `./theme.ts` both do). An import of that source with named
/// specifiers takes the name among them; otherwise a new import line goes after the last
/// import, or after the comment lines that open the module. A module that binds `name` to
/// anything else answers an error.
pub fn import_name(
    path: &str,
    source: &str,
    name: &str,
    specifier: &str,
    names_source: &dyn Fn(&str) -> bool,
) -> Result<Option<Patch>, EditError> {
    import_from(path, source, name, specifier, names_source, names_source)
}

/// The patch that makes the module at `path` import the component `name` from the package of
/// `components`, or none when it takes the component already: from the package, or from another
/// of its entry points, each of which exports the same component under the types of its own
/// form (an imported document takes its shapes from the entry whose types take the file's own
/// numbers). A module that binds `name` to anything else answers an error.
pub fn import_component(
    path: &str,
    source: &str,
    name: &str,
    components: &ProductComponents,
) -> Result<Option<Patch>, EditError> {
    import_component_of(path, source, name, components.package, components)
}

/// [`import_component`], a component the module does not take yet imported from the entry point
/// `specifier`, such as the component library.
pub fn import_component_of(
    path: &str,
    source: &str,
    name: &str,
    specifier: &str,
    components: &ProductComponents,
) -> Result<Option<Patch>, EditError> {
    import_from(path, source, name, specifier, &|s| s == specifier, &|s| {
        is_component_source(components, s)
    })
}

/// [`import_name`], where an import of `name` from any source `gives_it` accepts serves as it
/// stands, and only an import of a source `names_source` accepts takes the name among its own.
fn import_from(
    path: &str,
    source: &str,
    name: &str,
    specifier: &str,
    names_source: &dyn Fn(&str) -> bool,
    gives_it: &dyn Fn(&str) -> bool,
) -> Result<Option<Patch>, EditError> {
    let (found, last_import, bound) = parsed(path, source, |program, semantic| {
        let mut found = None;
        let mut last = None;
        for statement in &program.body {
            let Statement::ImportDeclaration(i) = statement else {
                continue;
            };
            last = Some(i.span.end as usize);
            let joins = names_source(&i.source.value);
            if i.import_kind.is_type() || !(joins || gives_it(&i.source.value)) {
                continue;
            }
            let Some(specifiers) = &i.specifiers else {
                continue;
            };
            let mut named_end = None;
            for s in specifiers {
                if let ImportDeclarationSpecifier::ImportSpecifier(s) = s {
                    if s.local.name == name && s.imported.name() == name {
                        return (Some(None), last, false);
                    }
                    named_end = Some(s.span.end as usize);
                }
            }
            if let Some(end) = named_end.filter(|_| joins) {
                found = Some(Some(end));
            }
        }
        let scoping = semantic.scoping();
        let bound = scoping
            .get_binding(scoping.root_scope_id(), name.into())
            .is_some();
        (found, last, bound)
    })?;
    match found {
        Some(None) => return Ok(None),
        _ if bound => {
            return fail(format!(
                "{path}: `{name}` is already bound to something else in the module"
            ));
        }
        Some(Some(end)) => return Ok(Some(Patch::insert(path, end, format!(", {name}")))),
        None => {}
    }
    let line = format!("import {{ {name} }} from \"{specifier}\";");
    Ok(Some(match last_import {
        Some(end) => Patch::insert(path, end, format!("\n{line}")),
        None => {
            let mut at = 0;
            for l in source.split_inclusive('\n') {
                if l.trim_start().starts_with("//") {
                    at += l.len();
                } else {
                    break;
                }
            }
            Patch::insert(path, at, format!("{line}\n"))
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::support::apply;

    #[test]
    fn a_relative_specifier_climbs_out_of_the_module_folder() {
        assert_eq!(
            relative_specifier("deck.tsx", "variables.ts"),
            "./variables"
        );
        assert_eq!(
            relative_specifier("slides/a.tsx", "variables.ts"),
            "../variables"
        );
        assert_eq!(relative_specifier("slides/a.tsx", "slides/b.tsx"), "./b");
        assert_eq!(relative_specifier("a/b/c.tsx", "a/d/e.ts"), "../d/e");
    }

    #[test]
    fn a_name_joins_the_import_of_its_source_or_a_new_line() {
        let same = |s: &str| s == "./variables";
        let module = "import { Slide } from \"@typeslides/components\";\nimport { brand } from \"./variables\";\n\nexport default <Slide />;\n";
        let joined = apply(
            module,
            &[import_name("a.tsx", module, "accent", "./variables", &same)
                .unwrap()
                .unwrap()],
        );
        assert!(
            joined.contains("import { brand, accent } from \"./variables\";"),
            "{joined}"
        );
        assert_eq!(
            import_name("a.tsx", module, "brand", "./variables", &same).unwrap(),
            None
        );
        let none = "// typecore: imported\nexport default 1;\n";
        assert_eq!(
            apply(
                none,
                &[import_name("a.tsx", none, "x", "./variables", &same)
                    .unwrap()
                    .unwrap()]
            ),
            "// typecore: imported\nimport { x } from \"./variables\";\nexport default 1;\n"
        );
        let other = "import { Slide } from \"@typeslides/components\";\nconst accent = 1;\n";
        let line = apply(
            other,
            &[import_name("a.tsx", other, "brand", "./variables", &same)
                .unwrap()
                .unwrap()],
        );
        assert!(line.starts_with("import { Slide } from \"@typeslides/components\";\nimport { brand } from \"./variables\";\n"), "{line}");
        assert!(import_name("a.tsx", other, "accent", "./variables", &same).is_err());
    }

    #[test]
    fn a_name_another_source_gives_is_left_where_it_is() {
        const PACKAGE: &str = "@test/components";
        let module = "import { Page } from \"@test/components\";\nimport { Picture, Shape } from \"@test/components/primitives/shape\";\n\nexport default <Page />;\n";
        let import = |source: &str, name: &str| {
            import_from("a.tsx", source, name, PACKAGE, &|s| s == PACKAGE, &|s| {
                s.starts_with(PACKAGE)
            })
        };
        assert_eq!(import(module, "Shape").unwrap(), None);
        // The other source need not give another name: the package's own import takes it.
        let joined = apply(module, &[import(module, "Chart").unwrap().unwrap()]);
        assert!(
            joined.starts_with("import { Page, Chart } from \"@test/components\";\n"),
            "{joined}"
        );
        // A type under the name is no component.
        let typed = "import type { Shape } from \"@test/components/primitives/shape\";\nexport default 1;\n";
        assert!(import(typed, "Shape").is_err());
        assert!(import("const Shape = 1;\nexport default Shape;\n", "Shape").is_err());
    }
}
