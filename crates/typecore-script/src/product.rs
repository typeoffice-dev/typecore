//! What a product gives the script host: the modules it compiles in, its design modules as
//! transformed, and the names of its components.

use std::collections::BTreeMap;

use typecore_registry::ProductComponents;

/// A product as the script host runs it. The product builds each answer once; the host reads
/// them on every evaluation.
pub trait ProductModules: Sync {
    /// The product's registration: the package a document imports components from, and its
    /// library, aliases and entries by which an import names a compiled-in module.
    fn components(&self) -> &'static ProductComponents;

    /// The modules the product compiles in, each by the specifier it is imported by. The module
    /// `<package>/jsx-dev-runtime`, `package` that of [`ProductModules::components`], is the JSX
    /// runtime: it makes the elements of a document and states what the host asks of them as the
    /// global `__tcRuntime`.
    fn modules(&self) -> &'static [(&'static str, &'static str)];

    /// The product's design modules written in TSX, each by its specifier as transformed, or
    /// why it does not transform (its diagnostics, one a line).
    fn designs(&self) -> &BTreeMap<String, Result<String, String>>;

    /// The names of the product's components, among which an unknown component written in a
    /// document is offered the nearest.
    fn component_names(&self) -> &[String];
}
