//! What a product gives the shared queries ([`ProductLang`]): its components and library, the
//! members of its configuration the queries read, how its library calls are written and
//! imported, how it prints an evaluated element, how it pins library versions, and what its
//! checks build, keep and read.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use serde_json::Value;
use typecore_author::Product as AuthorProduct;
use typecore_author::edit::Patch;
use typecore_doc::variants::VariantEvaluated;
use typecore_doc::{Built, Difference, DocError, FieldPath, Files, Memo, ProfilePaths, Tier};
use typecore_font::AppFonts;
use typecore_model::assets::DocumentFiles;
use typecore_registry::glossary::GlossaryFile;
use typecore_registry::variants::VariantChoices;
use typecore_registry::variants::VariantSelection;
use typecore_registry::{Diagnostic, Node, Source};

use crate::batch::{BatchSettings, OutputFormat};
use crate::{ProductAnswer, ProductChecks, QueryError, Run};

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
    fn config(&self, files: &dyn DocumentFiles) -> Result<LangConfig, Box<Diagnostic>>;
    /// Whether `tag` is a tag of the product's library, imported from its library package.
    fn library_tag(&self, tag: &str) -> bool;
    /// The module of the document `files` that exports the tag of its own component `tag`;
    /// `None` for a tag the document declares no component for.
    fn document_tag(&self, files: &Files, tag: &str) -> Option<String>;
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
    /// An empty memoized build of the product's documents.
    fn memo(&self) -> Memo;
    /// An empty state of what the product's checks keep between runs.
    fn checks(&self) -> Box<dyn ProductChecks + Send>;
    /// The tree `files` evaluate to in `selection`, the entry module `entry`.
    ///
    /// # Errors
    ///
    /// The modules do not transform or do not evaluate.
    fn evaluate(
        &self,
        files: &Files,
        entry: &str,
        selection: &VariantSelection,
    ) -> Result<VariantEvaluated, DocError>;
    /// Whether `e` stopped the build after the evaluation, which leaves the evaluated tree in
    /// the memo.
    fn failed_after_evaluation(&self, e: &DocError) -> bool;
    /// Where the glossary is among the document's files.
    fn glossary_path(&self) -> &'static str;
    /// The finding that the product's plan file does not read, where it does not.
    fn plan_unreadable(&self, files: &Files) -> Option<Diagnostic>;
    /// The findings of the document variants' translations against `glossary`, the variants'
    /// axes and options as written in `variants`.
    fn translations(
        &self,
        files: &Files,
        glossary: &GlossaryFile,
        variants: Option<&Value>,
    ) -> Vec<Diagnostic>;
    /// Whether the file at `path`, which is not a module, is read without moving the measures
    /// of the texts: a file only the queries read, or a record that reaches the build as a
    /// module does.
    fn read_beside_measures(&self, path: &str) -> bool;
    /// The model path of the element written at `source` in `built`, where one is.
    fn element_field_path(&self, built: &Built, source: &Source) -> Option<FieldPath>;
    /// Whether the documents `a` and `b` are the same at `tier`, or where they differ.
    ///
    /// # Errors
    ///
    /// The differences, where there are any.
    fn same_document(&self, a: &Built, b: &Built, tier: &Tier) -> Result<(), Vec<Difference>>;
    /// One run of `files` in full: the evaluation from the entry module `entry`, the build,
    /// and the check of what it built, measuring text in `fonts`.
    fn run(&self, files: &Files, entry: &str, fonts: Option<&Arc<AppFonts>>) -> Run;
    /// The findings of the designs of the document's own components among the files `written`
    /// names, as the product's validation finds them, `tree` the tree the files evaluated to
    /// where they did.
    fn component_findings(
        &self,
        files: &Files,
        tree: Option<&Node>,
        fonts: Option<&Arc<AppFonts>>,
        written: &[String],
    ) -> Vec<Diagnostic>;
    /// The product's report of what kept edits changed, from `before` (a run of
    /// `before_files`) to `after` (a run of `after_files`); none where either did not build.
    fn edit_diff(
        &self,
        before: &Run,
        before_files: &Files,
        after: &Run,
        after_files: &Files,
        fonts: Option<&Arc<AppFonts>>,
    ) -> Option<Box<dyn ProductAnswer>>;
    /// The entry module of a document.
    fn entry(&self) -> &'static str;
    /// Where the batch settings are among the document's files.
    fn batch_path(&self) -> &'static str;
    /// The batch settings written in `bytes`.
    ///
    /// # Errors
    ///
    /// The settings do not read.
    fn read_batch(&self, bytes: &[u8]) -> Result<BatchSettings, serde_json::Error>;
    /// The formats a batch writes files in.
    fn batch_formats(&self) -> &'static [OutputFormat];
    /// The variant axes' options the configuration's `variants` declares; none where they do
    /// not read.
    fn variant_choices(&self, files: &Files, variants: Option<&Value>) -> Option<VariantChoices>;
}
