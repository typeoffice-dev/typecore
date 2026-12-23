use super::*;

#[test]
fn a_relative_import_resolves_by_extension_and_index_and_stays_in_the_deck() {
    let files = ["parts.tsx", "sections/a.ts", "lib/index.tsx"];
    let exists = |p: &str| files.contains(&p);
    assert_eq!(
        resolve_import("deck.tsx", "./parts", exists).as_deref(),
        Some("parts.tsx")
    );
    assert_eq!(
        resolve_import("sections/b.tsx", "./a", exists).as_deref(),
        Some("sections/a.ts")
    );
    assert_eq!(
        resolve_import("sections/b.tsx", "../lib", exists).as_deref(),
        Some("lib/index.tsx")
    );
    assert_eq!(resolve_import("deck.tsx", "../outside", exists), None);
    assert_eq!(
        resolve_import("deck.tsx", "@typeslides/components", exists),
        None
    );
}

#[test]
fn an_import_path_resolves_to_a_module_exactly_when_the_module_lists_it() {
    let modules = [
        "parts.tsx",
        "parts.ts",
        "sections/a.ts",
        "lib/index.tsx",
        "lib/index.js",
        "lib.js",
        "index.tsx",
    ];
    let exists = |p: &str| modules.contains(&p);
    let written = [
        "parts",
        "parts.ts",
        "parts.tsx",
        "sections/a",
        "lib",
        "lib/index",
        "lib/index.js",
        "index",
        "",
        "missing",
    ];
    for module in modules {
        let listed: Vec<&str> = import_paths_of(module)
            .filter(|w| resolve_import_path(w, exists).as_deref() == Some(module))
            .collect();
        for path in written {
            assert_eq!(
                listed.contains(&path),
                resolve_import_path(path, exists).as_deref() == Some(module),
                "{path:?} to {module}"
            );
        }
    }
    // The first the document holds: `parts.tsx` stands before `parts.ts`, and the module `lib.js`
    // before the folder's index.
    assert_eq!(
        resolve_import_path("parts", exists).as_deref(),
        Some("parts.tsx")
    );
    assert_eq!(
        resolve_import_path("lib", exists).as_deref(),
        Some("lib.js")
    );
    assert_eq!(
        import_path("sections/b.tsx", "../lib/./index").as_deref(),
        Some("lib/index")
    );
    assert_eq!(import_path("deck.tsx", "../outside"), None);
    assert_eq!(import_path("deck.tsx", "package"), None);
}
