//! A name imported into a module, through the import of its source the module has or a new
//! import line after the module's last.

use oxc::ast::ast::{ImportDeclarationSpecifier, Statement};

use super::{EditError, Patch, fail, parsed};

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
    let (found, last_import, bound) = parsed(path, source, |program, semantic| {
        let mut found = None;
        let mut last = None;
        for statement in &program.body {
            let Statement::ImportDeclaration(i) = statement else {
                continue;
            };
            last = Some(i.span.end as usize);
            if !names_source(&i.source.value) || i.import_kind.is_type() {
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
            if let Some(end) = named_end {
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
        let module = "import { Slide } from \"@slideglance/components\";\nimport { brand } from \"./variables\";\n\nexport default <Slide />;\n";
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
        let none = "// slideglance: imported\nexport default 1;\n";
        assert_eq!(
            apply(
                none,
                &[import_name("a.tsx", none, "x", "./variables", &same)
                    .unwrap()
                    .unwrap()]
            ),
            "// slideglance: imported\nimport { x } from \"./variables\";\nexport default 1;\n"
        );
        let other = "import { Slide } from \"@slideglance/components\";\nconst accent = 1;\n";
        let line = apply(
            other,
            &[import_name("a.tsx", other, "brand", "./variables", &same)
                .unwrap()
                .unwrap()],
        );
        assert!(line.starts_with("import { Slide } from \"@slideglance/components\";\nimport { brand } from \"./variables\";\n"), "{line}");
        assert!(import_name("a.tsx", other, "accent", "./variables", &same).is_err());
    }
}
