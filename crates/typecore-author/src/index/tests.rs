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
        resolve_import("deck.tsx", "@slideglance/components", exists),
        None
    );
}
