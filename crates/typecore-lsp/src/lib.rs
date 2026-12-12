//! The language server's message loop (`docs/design/agent-authoring.md`, language server):
//! one loop over a [`Connection`], which the product's command opens over standard input and output and a
//! test or a program in the same process opens in memory ([`Connection::memory`]).
//!
//! The loop answers from what it holds: each open file's text and structure index, parsed
//! again on every change (the `A` requests), and each document's last build (the `B` and `C`
//! requests). Builds run on one thread per document ([`worker`]) after the edits pause, so a
//! request is never held up by a build; positions from a build are moved over the edits made
//! since it, and a diagnostic whose element was edited away is dropped. The server never
//! writes a file: fixes and renames go back to the client as workspace edits.

mod complete;
mod convert;
mod inspect;
mod navigate;
mod product;
mod publish;
mod requests;
mod schemas;
mod signature;
mod stale;
mod state;
mod sync;
mod text;
mod worker;

use std::collections::{BTreeMap, VecDeque};
use std::error::Error;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, select, unbounded};
use lsp_server::{Connection, ErrorCode, Message, Notification, ProtocolError, Request, Response};
use lsp_types::notification::{
    DidChangeConfiguration, DidChangeTextDocument, DidChangeWatchedFiles, DidCloseTextDocument,
    DidOpenTextDocument, Notification as _,
};
use lsp_types::request::{
    CodeActionRequest, CodeActionResolveRequest, CodeLensRequest, Completion,
    DocumentSymbolRequest, FoldingRangeRequest, GotoDefinition, HoverRequest, InlayHintRequest,
    References, Rename, Request as _, SignatureHelpRequest, WorkspaceSymbolRequest,
};
use lsp_types::{
    CodeActionKind, DidChangeConfigurationParams, DidChangeWatchedFilesParams,
    DidCloseTextDocumentParams, DidOpenTextDocumentParams, FoldingRangeProviderCapability,
};
use lsp_types::{
    CodeActionOptions, CodeActionProviderCapability, CodeLensOptions, CompletionOptions,
    DidChangeTextDocumentParams, HoverProviderCapability, InitializeParams, OneOf,
    PositionEncodingKind, ServerCapabilities, SignatureHelpOptions, TextDocumentSyncCapability,
    TextDocumentSyncKind,
};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use typecore_doc::Built;
use typecore_doc::DocumentFaces;
use typecore_doc::Files;
use typecore_font::AppFonts;
use typecore_lang::QueryError;
use typecore_model::language::{Catalog, Language};
use typecore_registry::Diagnostic;

pub use complete::{ChildOption, ChildrenAt, CompletionContext, ProductCompletion};
pub use complete::{attribute_text, component_of};
pub use convert::{add, current, edit_of};
pub use navigate::{
    At, ValueAt, at, built_start, literal_text, node_of, nodes, prop_number, prop_str,
    tag_location, value_at,
};
pub use product::{
    Analysed, ChildOptions, LspProduct, ProductRequest, PropField, ServerRequest, TagSnippet,
};
pub(crate) use requests::base64;
pub use requests::{RenderParams, RenderResult};
pub use schemas::response_schemas;
pub use stale::shifted;
pub use state::Deck;
pub(crate) use state::Open;
pub use text::{Edit, LineIndex, path_uri, shift, source_offset, source_range, unshift, uri_path};
use worker::Event;
pub use worker::Snapshot;

/// What a transport gives the message loop: the document files on disk and drawing.
pub trait Host: Send + Sync {
    /// The document folder a file belongs to: the nearest folder above it holding
    /// the product's entry module.
    fn document_root(&self, file: &Path) -> Option<PathBuf>;
    /// Every file of the document folder `root`, by document path.
    fn read_document(&self, root: &Path) -> io::Result<Files>;
    /// The file at document path `path` of the document folder `root`; `None` where there is none.
    fn read_file(&self, root: &Path, path: &str) -> io::Result<Option<Vec<u8>>>;
    /// Part `slide` (from 0) of `built`, the document built from `files`, drawn as `format` at
    /// `scale`. `faces` holds the document's own fonts as the build parsed them: a host that
    /// resolves text through them takes them rather than parsing the fonts again.
    fn render(
        &self,
        built: &Built,
        files: &Files,
        faces: &mut DocumentFaces,
        slide: usize,
        format: RenderFormat,
        scale: f64,
    ) -> Result<Vec<u8>, String>;
}

/// What the product's `render` request draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum RenderFormat {
    Png,
    Svg,
}

/// How the server runs.
#[derive(Clone)]
pub struct Options {
    /// The app font set every build measures text in; by estimate where none is given.
    pub fonts: Option<Arc<AppFonts>>,
    /// How long the edits of a document pause before it is built.
    pub debounce: Duration,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            fonts: None,
            debounce: DEBOUNCE,
        }
    }
}

/// The pause after the last edit before a document is built.
pub const DEBOUNCE: Duration = Duration::from_millis(150);

/// The edits kept since the last build that built, while the document does not build: past them
/// the queries answer from the latest build instead.
const EDITS_KEPT: usize = 4096;

/// The builds whose layout reports a request may diff against.
pub const HISTORY: usize = 8;

/// Why the loop stopped before the client asked it to exit.
#[derive(Debug)]
pub enum ServeError {
    Protocol(ProtocolError),
    /// A message could not be sent: the client is gone.
    Disconnected,
}

impl fmt::Display for ServeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServeError::Protocol(e) => write!(f, "{e}"),
            ServeError::Disconnected => write!(f, "the client is gone"),
        }
    }
}

impl Error for ServeError {}

impl From<ProtocolError> for ServeError {
    fn from(e: ProtocolError) -> Self {
        ServeError::Protocol(e)
    }
}

static LSP_WORDS: Catalog = Catalog::new(
    &[include_str!("../strings/en/lsp.ftl")],
    &[include_str!("../strings/ko/lsp.ftl")],
);

/// The server's own words (`strings/<tag>/lsp.ftl`), made in the client's language.
pub fn lsp_words() -> &'static Catalog {
    &LSP_WORDS
}

/// The client settings the server reads (under the product's settings section).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    /// Whether the diagnostics TypeScript already reports are sent.
    report_type_expressible: bool,
    inlay_hints: InlayHintSettings,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct InlayHintSettings {
    /// Whether an element's box and lines are shown after its opening tag.
    frames: bool,
}

impl Default for InlayHintSettings {
    fn default() -> Self {
        InlayHintSettings { frames: true }
    }
}

/// The server's notification that a document was built: the edit count the build saw, which a
/// later layout report request names as `sinceVersion`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BuiltParams {
    pub root: String,
    pub version: u64,
    pub errors: usize,
}

/// Runs the server of `product` over `connection` until the client exits.
pub fn serve_product<P: LspProduct>(
    connection: &Connection,
    host: Arc<dyn Host>,
    options: Options,
    product: P,
) -> Result<(), ServeError> {
    let (id, params) = connection.initialize_start()?;
    let init: InitializeParams = serde_json::from_value(params).unwrap_or_default();
    let settings = init
        .initialization_options
        .as_ref()
        .and_then(|v| serde_json::from_value::<Settings>(v.clone()).ok())
        .unwrap_or_default();
    let language = init
        .locale
        .as_deref()
        .and_then(Language::from_tag)
        .unwrap_or_default();
    let result = serde_json::json!({
        "capabilities": capabilities(&product),
        "serverInfo": { "name": product.server_name(), "version": product.server_version() },
    });
    connection.initialize_finish(id, result)?;
    let (events, built) = unbounded();
    let mut server = Server {
        connection,
        host,
        product: Arc::new(product),
        options,
        settings,
        language,
        decks: BTreeMap::new(),
        events,
    };
    server.run(&built)
}

/// `method` named under `prefix` when it is named after one of the `earlier` prefixes.
fn current_method(method: &str, prefix: &str, earlier: &[&str]) -> Option<String> {
    earlier
        .iter()
        .find_map(|e| method.strip_prefix(e))
        .map(|name| format!("{prefix}{name}"))
}

/// The client's settings under `section`, else under the first of the `earlier` sections they
/// hold.
fn settings_section<'a>(settings: &'a Value, section: &str, earlier: &[&str]) -> Option<&'a Value> {
    std::iter::once(section)
        .chain(earlier.iter().copied())
        .find_map(|name| settings.get(name))
}

fn capabilities<P: LspProduct>(product: &P) -> ServerCapabilities {
    let answers = |method: &str| product.server_requests().iter().any(|r| r.method == method);
    ServerCapabilities {
        position_encoding: Some(PositionEncodingKind::UTF16),
        text_document_sync: Some(TextDocumentSyncCapability::Kind(
            TextDocumentSyncKind::INCREMENTAL,
        )),
        completion_provider: Some(CompletionOptions {
            trigger_characters: Some(vec!["<".into(), "\"".into(), "'".into(), "{".into()]),
            ..CompletionOptions::default()
        }),
        hover_provider: Some(HoverProviderCapability::Simple(true)),
        signature_help_provider: Some(SignatureHelpOptions {
            trigger_characters: Some(vec!["{".into(), ",".into(), ":".into()]),
            retrigger_characters: Some(vec![" ".into()]),
            ..SignatureHelpOptions::default()
        }),
        definition_provider: answers(GotoDefinition::METHOD).then_some(OneOf::Left(true)),
        references_provider: Some(OneOf::Left(true)),
        rename_provider: answers(Rename::METHOD).then_some(OneOf::Left(true)),
        document_symbol_provider: answers(DocumentSymbolRequest::METHOD)
            .then_some(OneOf::Left(true)),
        workspace_symbol_provider: answers(WorkspaceSymbolRequest::METHOD)
            .then_some(OneOf::Left(true)),
        code_action_provider: Some(CodeActionProviderCapability::Options(CodeActionOptions {
            code_action_kinds: Some(vec![CodeActionKind::QUICKFIX]),
            resolve_provider: Some(true),
            ..CodeActionOptions::default()
        })),
        code_lens_provider: Some(CodeLensOptions {
            resolve_provider: Some(false),
        }),
        inlay_hint_provider: Some(OneOf::Left(true)),
        folding_range_provider: Some(FoldingRangeProviderCapability::Simple(true)),
        ..ServerCapabilities::default()
    }
}

pub struct Server<'c, P: LspProduct> {
    connection: &'c Connection,
    host: Arc<dyn Host>,
    /// The product the documents are written for.
    pub(crate) product: Arc<P>,
    options: Options,
    settings: Settings,
    /// The language the server's words are made in: the client's (`initialize`'s `locale`),
    /// English when the builder holds no text in it.
    language: Language,
    pub(crate) decks: BTreeMap<PathBuf, Deck<P>>,
    events: Sender<Event<P>>,
}

impl<P: LspProduct> Server<'_, P> {
    /// The language the server's words are made in.
    pub fn language(&self) -> Language {
        self.language
    }

    /// The root folders of the documents the server holds.
    pub fn roots(&self) -> Vec<PathBuf> {
        self.decks.keys().cloned().collect()
    }

    /// The document at root folder `root` and the product it is written for; `None` where no
    /// document is open there.
    pub fn deck(&mut self, root: &Path) -> Option<(&mut Deck<P>, &P)> {
        let deck = self.decks.get_mut(root)?;
        Some((deck, self.product.as_ref()))
    }
}

/// The documents a product's request may name.
pub struct Decks<'d, P: LspProduct> {
    decks: &'d BTreeMap<PathBuf, Deck<P>>,
}

/// The document a product's request names, read from its last good build.
pub struct RequestDocument<'d, P: LspProduct> {
    good: Option<Arc<Snapshot<P>>>,
    history: &'d VecDeque<(u64, P::History)>,
}

impl<'d, P: LspProduct> Decks<'d, P> {
    /// The document a request names by its root folder, or the only one the server holds.
    ///
    /// # Errors
    ///
    /// No document is open at `root`, or none or several are open and no root is named.
    pub fn named(&self, root: Option<&str>) -> Result<RequestDocument<'d, P>, (ErrorCode, String)> {
        let deck = requests::deck_in(self.decks, root)?;
        Ok(RequestDocument {
            good: deck.good(),
            history: &deck.history,
        })
    }
}

impl<P: LspProduct> RequestDocument<'_, P> {
    fn good(&self) -> Result<&Snapshot<P>, (ErrorCode, String)> {
        self.good.as_deref().ok_or_else(|| {
            (
                ErrorCode::ContentModified,
                "the document is not built yet".to_string(),
            )
        })
    }

    /// The why of a build that gave no answers.
    fn not_built(snapshot: &Snapshot<P>) -> (ErrorCode, String) {
        let error = QueryError::NotBuilt {
            check: Box::new(snapshot.report.clone()),
        };
        (ErrorCode::RequestFailed, error.to_string())
    }

    /// The layout report of the last good build, with that build's diagnostics.
    ///
    /// # Errors
    ///
    /// The document has not built yet, or its last build gave no report.
    pub fn layout(&self) -> Result<(&P::Layout, &[Arc<Diagnostic>]), RequestError> {
        let snapshot = self.good()?;
        let layout = snapshot
            .layout
            .as_ref()
            .ok_or_else(|| Self::not_built(snapshot))?;
        Ok((layout, &snapshot.report.diagnostics))
    }

    /// The context of the last good build.
    ///
    /// # Errors
    ///
    /// The document has not built yet, or its last build gave no context.
    pub fn context(&self) -> Result<&P::Context, (ErrorCode, String)> {
        let snapshot = self.good()?;
        snapshot
            .context
            .as_ref()
            .ok_or_else(|| Self::not_built(snapshot))
    }

    /// What was kept of the build that reached edit count `generation`, among the last
    /// [`HISTORY`] builds.
    pub fn kept(&self, generation: u64) -> Option<&P::History> {
        self.history
            .iter()
            .find(|(g, _)| *g == generation)
            .map(|(_, kept)| kept)
    }
}

/// Why a request has no answer: its error code and message.
pub type RequestError = (ErrorCode, String);

/// What a request handler answers: the result, or an error code and message.
pub type Answer = Result<Value, RequestError>;

/// A handler's typed answer as JSON.
pub fn json<T: Serialize>(answer: Result<T, RequestError>) -> Answer {
    answer.map(|v| serde_json::to_value(v).unwrap_or(Value::Null))
}

/// The error of a request whose parameters do not fit what it reads.
pub fn invalid(message: impl Into<String>) -> RequestError {
    (ErrorCode::InvalidParams, message.into())
}

impl<P: LspProduct> Server<'_, P> {
    fn run(&mut self, built: &Receiver<Event<P>>) -> Result<(), ServeError> {
        loop {
            select! {
                recv(self.connection.receiver) -> message => {
                    let Ok(message) = message else { return Ok(()) };
                    match message {
                        Message::Request(request) => {
                            if self.connection.handle_shutdown(&request)? {
                                return Ok(());
                            }
                            self.request(request)?;
                        }
                        Message::Notification(n) => self.notification(n)?,
                        Message::Response(_) => {}
                    }
                }
                recv(built) -> event => {
                    let Ok(event) = event else { return Ok(()) };
                    self.event(event)?;
                }
            }
        }
    }

    fn send(&self, message: Message) -> Result<(), ServeError> {
        self.connection
            .sender
            .send(message)
            .map_err(|_| ServeError::Disconnected)
    }

    fn notify(&self, method: &str, params: impl Serialize) -> Result<(), ServeError> {
        let params = serde_json::to_value(params).unwrap_or(Value::Null);
        self.send(Message::Notification(Notification::new(
            method.to_string(),
            params,
        )))
    }

    fn request(&mut self, mut request: Request) -> Result<(), ServeError> {
        if let Some(method) = current_method(
            &request.method,
            self.product.method_prefix(),
            self.product.earlier_method_prefixes(),
        ) {
            request.method = method;
        }
        let id = request.id.clone();
        // A part is drawn on the document's build thread, which answers when it is done.
        if request.method == format!("{}render", self.product.method_prefix()) {
            return match self.render(id.clone(), request.params) {
                Ok(()) => Ok(()),
                Err((code, message)) => self.send(Message::Response(Response::new_err(
                    id,
                    code as i32,
                    message,
                ))),
            };
        }
        let answer = self.answer(&request.method, request.params);
        let response = match answer {
            Ok(result) => Response::new_ok(id, result),
            Err((code, message)) => Response::new_err(id, code as i32, message),
        };
        self.send(Message::Response(response))
    }

    fn answer(&mut self, method: &str, params: Value) -> Answer {
        fn take<T: DeserializeOwned>(params: Value) -> Result<T, (ErrorCode, String)> {
            serde_json::from_value(params).map_err(|e| invalid(e.to_string()))
        }
        match method {
            Completion::METHOD => json(complete::completion(self, take(params)?)),
            HoverRequest::METHOD => json(inspect::hover(self, take(params)?)),
            SignatureHelpRequest::METHOD => json(signature::signature_help(self, take(params)?)),
            References::METHOD => json(navigate::references(self, take(params)?)),
            InlayHintRequest::METHOD => {
                let frames = self.settings.inlay_hints.frames;
                json(inspect::inlay_hints(self, take(params)?, frames))
            }
            CodeLensRequest::METHOD => json(inspect::code_lenses(self, take(params)?)),
            FoldingRangeRequest::METHOD => json(inspect::folding_ranges(self, take(params)?)),
            CodeActionRequest::METHOD => json(convert::code_actions(self, take(params)?)),
            CodeActionResolveRequest::METHOD => json(convert::resolve_action(self, take(params)?)),
            _ if method == format!("{}allowedChildren", self.product.method_prefix()) => {
                json(complete::allowed_children_at(self, take(params)?))
            }
            _ => {
                let product = Arc::clone(&self.product);
                if let Some(request) = product
                    .server_requests()
                    .iter()
                    .find(|r| r.method == method)
                {
                    return (request.answer)(self, params);
                }
                match product.requests().iter().find(|r| r.method == method) {
                    Some(request) => {
                        let decks = Decks { decks: &self.decks };
                        (request.answer)(&product, &decks, params)
                    }
                    None => Err((
                        ErrorCode::MethodNotFound,
                        format!("{} does not answer {method}", product.server_name()),
                    )),
                }
            }
        }
    }

    fn notification(&mut self, n: Notification) -> Result<(), ServeError> {
        match n.method.as_str() {
            DidOpenTextDocument::METHOD => {
                if let Ok(p) = serde_json::from_value::<DidOpenTextDocumentParams>(n.params) {
                    self.open(
                        &p.text_document.uri,
                        p.text_document.version,
                        p.text_document.text,
                    )?;
                }
            }
            DidChangeTextDocument::METHOD => {
                if let Ok(p) = serde_json::from_value::<DidChangeTextDocumentParams>(n.params) {
                    self.change(p)?;
                }
            }
            DidCloseTextDocument::METHOD => {
                if let Ok(p) = serde_json::from_value::<DidCloseTextDocumentParams>(n.params) {
                    self.close(&p.text_document.uri)?;
                }
            }
            DidChangeWatchedFiles::METHOD => {
                if let Ok(p) = serde_json::from_value::<DidChangeWatchedFilesParams>(n.params) {
                    self.watched(p)?;
                }
            }
            DidChangeConfiguration::METHOD => {
                if let Ok(p) = serde_json::from_value::<DidChangeConfigurationParams>(n.params)
                    && let Some(s) = settings_section(
                        &p.settings,
                        self.product.settings_section(),
                        self.product.earlier_settings_sections(),
                    )
                    && let Ok(settings) = serde_json::from_value::<Settings>(s.clone())
                {
                    self.settings = settings;
                    let roots: Vec<PathBuf> = self.decks.keys().cloned().collect();
                    for root in roots {
                        self.publish(&root)?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod earlier_names {
    use super::*;

    #[test]
    fn a_method_named_after_an_earlier_prefix_is_answered_under_the_prefix() {
        let earlier = ["before/", "older/"];
        assert_eq!(
            current_method("before/render", "now/", &earlier).as_deref(),
            Some("now/render")
        );
        assert_eq!(
            current_method("older/catalog", "now/", &earlier).as_deref(),
            Some("now/catalog")
        );
        assert_eq!(current_method("now/render", "now/", &earlier), None);
        assert_eq!(current_method("textDocument/hover", "now/", &earlier), None);
    }

    #[test]
    fn the_earlier_settings_section_is_read_while_the_section_is_absent() {
        let earlier = serde_json::json!({ "before": { "fonts": "a" } });
        assert_eq!(
            settings_section(&earlier, "now", &["before"]),
            Some(&serde_json::json!({ "fonts": "a" }))
        );
        let both = serde_json::json!({ "now": { "fonts": "b" }, "before": { "fonts": "a" } });
        assert_eq!(
            settings_section(&both, "now", &["before"]),
            Some(&serde_json::json!({ "fonts": "b" }))
        );
        assert_eq!(settings_section(&both, "other", &[]), None);
    }
}

#[cfg(test)]
mod words {
    use super::lsp_words;

    #[test]
    fn the_servers_words_are_whole_in_every_language() {
        assert_eq!(lsp_words().problems(), Vec::<String>::new());
    }
}
