//! The packages a document imports components from, as the product registers them.

use typecore_registry::ProductComponents;

/// Whether `specifier` names a module of the product's components package or of its library
/// package, whose exports are component tags.
pub fn is_component_source(components: &ProductComponents, specifier: &str) -> bool {
    let specifier = components.resolve_specifier(specifier);
    let specifier = specifier.as_ref();
    [Some(components.package), components.library]
        .into_iter()
        .flatten()
        .any(|source| {
            specifier == source
                || specifier
                    .strip_prefix(source)
                    .is_some_and(|rest| rest.starts_with('/'))
        })
}
