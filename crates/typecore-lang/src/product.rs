//! What a product gives the shared queries ([`ProductLang`]): its components and library, the
//! members of its configuration the queries read, how its library calls are written and
//! imported, how it prints an evaluated element, and how it pins library versions.

use std::collections::BTreeSet;
use std::fmt;

use serde_json::Value;
use typecore_author::Product as AuthorProduct;
use typecore_author::edit::Patch;
use typecore_doc::{Files, ProfilePaths};
use typecore_model::assets::DeckFiles;
use typecore_registry::{Diagnostic, Node};

use crate::QueryError;

/// The members of a document's configuration the shared queries read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LangConfig {
    /// The variables module's path in the document folder, where the configuration names one.
    pub variables: Option<String>,
    /// The document variants' axes and options, as written.
    pub variants: Option<Value>,
    /// The path rules of the lint profiles.
    pub profiles: ProfilePaths,
}

/// Where a value a product's structure component writes comes from, as the value source
/// query answers it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StructureValue {
    /// The structure computes it.
    Computed,
    /// Nothing writes it.
    Unwritten,
    /// It is the value at `path` of the element at `element`.
    At { element: String, path: Vec<String> },
}

/// What a product gives the shared queries.
pub trait ProductLang: fmt::Debug + Send + Sync + 'static {
    /// The components and library the document's modules are written against.
    fn author(&self) -> AuthorProduct;
    /// Where the configuration is among the document's files.
    fn config_path(&self) -> &'static str;
    /// The members of the configuration the queries read: the default when the document has
    /// none, the finding that it does not read otherwise.
    fn config(&self, files: &dyn DeckFiles) -> Result<LangConfig, Box<Diagnostic>>;
    /// Whether `tag` is a tag of the product's library, imported from its library package.
    fn library_tag(&self, tag: &str) -> bool;
    /// The entry point a module imports the component `tag` from, the one of a module that
    /// holds the import marker where `units`; none for a tag the product does not register.
    fn entry_point(&self, tag: &str, units: bool) -> Option<String>;
    /// `tsx` with every library call that names no design given its default design, so an
    /// edit that writes a call pins the design it draws.
    fn designed(&self, tsx: &str) -> String;
    /// The JSX of the evaluated element `node`, a node `verbatim` answers written as it
    /// answers, with the names it binds.
    fn print_element(
        &self,
        node: &Node,
        verbatim: &dyn Fn(&Node) -> Option<String>,
    ) -> (String, BTreeSet<String>);
    /// The patch of the configuration that pins the library `pins`, each a key and version.
    ///
    /// # Errors
    ///
    /// The configuration cannot be written to.
    fn set_library_pins(&self, files: &Files, pins: &[(String, u32)]) -> Result<Patch, QueryError>;
    /// Where the value at `path` of `node`, an element of `tree`, comes from when one of the
    /// product's structure components writes it from the document's structure; `None` for a
    /// value no structure component writes.
    fn structure_value(&self, tree: &Node, node: &Node, path: &[String]) -> Option<StructureValue>;
    /// The component whose element is one page of the document. The value source query counts
    /// a literal as shared only when it is in a function component called below the nearest
    /// such element.
    fn page_component(&self) -> &'static str;
}
