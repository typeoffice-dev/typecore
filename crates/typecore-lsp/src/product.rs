//! What a product gives the language server ([`LspProduct`]): its queries, the analysis each
//! build runs with the answers it gives beside the check, what the server reads of those
//! answers, the completion items, and the requests the product answers itself.

use std::sync::Arc;

#[cfg(feature = "server")]
use serde_json::Value;
use typecore_doc::Changed;
use typecore_doc::{Built, DocumentFaces, Files};
use typecore_font::AppFonts;
use typecore_lang::{ProductLang, Run};
use typecore_model::language::Said;
use typecore_registry::Diagnostic;

use crate::complete::{ChildOption, ProductCompletion};
#[cfg(feature = "server")]
use crate::{Answer, Decks, Server};

/// One analysis of a document's files: the run, and the product's answers beside it where the
/// document built.
pub struct Analysed<L, C> {
    pub run: Run,
    pub layout: Option<L>,
    pub context: Option<C>,
}

/// A component offered at a child position: the snippet written for it, and the module it is
/// imported from.
pub struct TagSnippet {
    pub snippet: String,
    pub source: String,
}

/// A field of a prop's object, as signature help shows it.
pub struct PropField {
    pub name: String,
    /// Its TypeScript type (`Length`, `"rnd" | "sq" | "flat"`).
    pub ts: String,
    pub optional: bool,
    pub doc: String,
}

/// What a component takes as its children at a position.
pub struct ChildOptions {
    /// The components it takes there, in completion order.
    pub children: Vec<ChildOption>,
    /// Whether it takes text.
    pub text: bool,
}

/// A request the product answers from a document's last good build.
#[cfg(feature = "server")]
pub struct ProductRequest<P: LspProduct> {
    /// The method's name on the wire.
    pub method: &'static str,
    pub answer: fn(&P, &Decks<'_, P>, Value) -> Answer,
}

/// A request the product answers over the server: positions, indexes and builds.
#[cfg(feature = "server")]
pub struct ServerRequest<P: LspProduct> {
    /// The method's name on the wire.
    pub method: &'static str,
    pub answer: fn(&mut Server<'_, P>, Value) -> Answer,
}

/// What a product gives the language server.
pub trait LspProduct: Send + Sync + Sized + 'static {
    /// The product's layout report, answered beside the check.
    type Layout: Send + Sync + 'static;
    /// The product's document context, answered beside the check.
    type Context: Send + Sync + 'static;
    /// What a later layout report is compared with.
    type History: Send + Sync + 'static;
    /// The memoized analysis a document's build thread runs.
    type Analyser: 'static;

    /// The product's shared queries.
    fn lang(&self) -> &'static dyn ProductLang;
    /// The completion items the product offers.
    fn completion(&self) -> ProductCompletion<Self>;
    /// The name the server answers `initialize` with.
    fn server_name(&self) -> &'static str;
    /// The version the server answers `initialize` with: the product's own, not this
    /// crate's.
    fn server_version(&self) -> &'static str;
    /// The name the server's diagnostics carry as their source.
    fn diagnostic_source(&self) -> &'static str;
    /// The section of the client's settings the server reads.
    fn settings_section(&self) -> &'static str;
    /// What the server's own methods are named after (`<prefix>built`, `<prefix>render`,
    /// `<prefix>allowedChildren`).
    fn method_prefix(&self) -> &'static str;
    /// The prefixes earlier versions of the product named its methods after, newest first: a
    /// request named after one is answered as the method of that name under
    /// [`method_prefix`](Self::method_prefix), for one release.
    fn earlier_method_prefixes(&self) -> &'static [&'static str] {
        &[]
    }
    /// The settings sections earlier versions of the product read, newest first: read while the
    /// client's settings hold no [`settings_section`](Self::settings_section), for one release.
    fn earlier_settings_sections(&self) -> &'static [&'static str] {
        &[]
    }
    /// A new, empty analysis.
    fn analyser(&self) -> Self::Analyser;
    /// The analysis of `files` (`changed` since the last), with the layout report and the
    /// context.
    fn analyse(
        &self,
        analyser: &mut Self::Analyser,
        changed: &Changed,
        files: &Files,
        fonts: Option<&Arc<AppFonts>>,
    ) -> Analysed<Self::Layout, Self::Context>;
    /// The faces of the document's own fonts the analysis's build parsed.
    fn document_faces<'a>(&self, analyser: &'a mut Self::Analyser) -> &'a mut DocumentFaces;
    /// The finding that a file the product derives from the build is out of date, with its
    /// fix; none where it is current or absent.
    fn stale(&self, files: &Files, built: &Built) -> Option<Diagnostic>;
    /// The index of the part keyed `key` in `built`.
    fn part_named(&self, built: &Built, key: &str) -> Option<usize>;
    /// What a later layout report is compared with, kept of `layout` and the build's
    /// `diagnostics`.
    fn history(&self, layout: &Self::Layout, diagnostics: &[Arc<Diagnostic>]) -> Self::History;
    /// The hover of the element named `name` whose tag starts at `file:line:column`, as
    /// Markdown paragraphs made in the client's language; none where the layout report holds
    /// no element there.
    fn hover(
        &self,
        layout: &Self::Layout,
        name: &str,
        file: &str,
        line: u32,
        column: u32,
    ) -> Option<Vec<Said>>;
    /// The inlay label after the opening tag of the element whose tag starts at
    /// `file:line:column` (`12 × 3.2 cm · 3 lines`).
    fn inlay(&self, layout: &Self::Layout, file: &str, line: u32, column: u32) -> Option<Said>;
    /// The component a tag of the product's package names; none for a tag that names none.
    fn component_named(&self, tag: &str) -> Option<String>;
    /// What `component` takes as its children where its element children are already the
    /// components `siblings`; none where `component` is no component.
    fn child_options(&self, component: &str, siblings: &[String]) -> Option<ChildOptions>;
    /// Where a tier's components sort among the children offered, first lowest.
    fn tier_rank(&self, tier: &str) -> u8;
    /// The name a completion's detail gives the tier `tier`.
    fn tier_name(&self, tier: &str) -> Said;
    /// The snippet and import of the component `name` offered at a child position.
    fn tag_snippet(&self, name: &str) -> Option<TagSnippet>;
    /// The fields of the object at `path` (a prop, then keys) of `component`'s props; none
    /// where the path names no object.
    fn prop_fields(&self, component: &str, path: &[&str]) -> Option<Vec<PropField>>;
    /// The requests the product answers itself.
    #[cfg(feature = "server")]
    fn requests(&self) -> &[ProductRequest<Self>] {
        &[]
    }
    /// The requests the product answers over the server, among them the standard ones whose
    /// meaning is the product's (definition, rename, symbols); the server claims a standard
    /// capability only where the product answers its method.
    #[cfg(feature = "server")]
    fn server_requests(&self) -> &[ServerRequest<Self>] {
        &[]
    }
    /// The code lenses over each page element of a module: their titles and command ids, and
    /// the name the page's key goes by in their argument.
    fn lenses(&self) -> (Vec<(Said, &'static str)>, &'static str);
}
