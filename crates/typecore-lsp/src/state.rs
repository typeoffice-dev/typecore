//! What the server holds: each document with its files, open buffers and builds.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crossbeam_channel::Sender;
use lsp_types::{TextDocumentContentChangeEvent, Uri};
use typecore_author::{StructureIndex, index};
use typecore_doc::{Files, is_module};
use typecore_lang::ProductLang;
use typecore_registry::Diagnostic;

use super::LspProduct;
use super::worker::{Job, Snapshot, Work};
use crate::{Edit, LineIndex, path_uri, shifted};

/// One open file.
pub(crate) struct Open {
    pub version: i32,
    pub text: String,
    pub lines: LineIndex,
    /// The structure index of the text as it is now: parsed from it, or, while it does not
    /// parse, the last index parsed moved over the edits since ([`stale`]).
    pub index: Option<Arc<StructureIndex>>,
    /// The text's syntax diagnostics; empty where it parses.
    pub syntax: Vec<Diagnostic>,
    /// The last index parsed, and the edits made since it.
    pub(super) parsed: Option<Arc<StructureIndex>>,
    pub(super) since_parse: Vec<Edit>,
    /// The edits since the document's last build, by the edit count each brought the document to.
    pub edits: Vec<(u64, Edit)>,
}

/// One document: its files with the open buffers over them, and its last build.
pub struct Deck<P: LspProduct> {
    /// The product the document's modules are written for.
    pub(crate) lang: &'static dyn ProductLang,
    /// The name the protocol diagnostics of the document carry as their source.
    pub(crate) source: &'static str,
    pub(crate) root: PathBuf,
    pub(crate) files: Files,
    pub(crate) open: BTreeMap<String, Open>,
    /// Structure indexes of modules that are not open, parsed when a request needs one.
    pub(crate) indexes: BTreeMap<String, Option<Arc<StructureIndex>>>,
    pub(super) jobs: Sender<Work>,
    pub(crate) generation: u64,
    pub(crate) snapshot: Option<Arc<Snapshot<P>>>,
    /// The last build of the document that built: what completion, hover, definition and the
    /// reports answer from while the document does not build.
    pub(crate) good: Option<Arc<Snapshot<P>>>,
    /// What was kept of the last builds' layout reports, by edit count, for `sinceVersion`.
    pub(crate) history: VecDeque<(u64, P::History)>,
    /// The files diagnostics were last published for.
    pub(super) published: BTreeSet<String>,
}

impl<P: LspProduct> Deck<P> {
    /// The text of the module at `path`: its open buffer, or the file.
    pub fn text(&self, path: &str) -> Option<Cow<'_, str>> {
        match self.open.get(path) {
            Some(o) => Some(Cow::Borrowed(o.text.as_str())),
            None => self.files.get(path).map(|b| String::from_utf8_lossy(b)),
        }
    }

    /// The structure index of the module at `path` as it is now.
    pub fn index(&mut self, path: &str) -> Option<Arc<StructureIndex>> {
        if let Some(o) = self.open.get(path) {
            return o.index.clone();
        }
        if let Some(i) = self.indexes.get(path) {
            return i.clone();
        }
        let parsed = self
            .files
            .get(path)
            .and_then(|b| str::from_utf8(b).ok())
            .and_then(|t| index(path, t, self.lang.author()).ok())
            .map(Arc::new);
        self.indexes.insert(path.to_string(), parsed.clone());
        parsed
    }

    /// The edits made to `path` after the document's edit count `generation`: those since the
    /// build that saw it.
    pub(crate) fn edits_since(&self, path: &str, generation: u64) -> Vec<Edit> {
        self.open
            .get(path)
            .map(|o| {
                o.edits
                    .iter()
                    .filter(|(g, _)| *g > generation)
                    .map(|(_, e)| *e)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The last build that built, or the last build where none has.
    pub fn good(&self) -> Option<Arc<Snapshot<P>>> {
        self.good.clone().or_else(|| self.snapshot.clone())
    }

    /// The path of a file of the document as the document names it.
    pub(crate) fn deck_path(&self, file: &Path) -> Option<String> {
        let rel = file.strip_prefix(&self.root).ok()?;
        let parts: Vec<String> = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        Some(parts.join("/"))
    }

    pub fn uri(&self, path: &str) -> Option<Uri> {
        path_uri(&self.root.join(path))
    }

    pub(super) fn send(&mut self, delta: BTreeMap<String, Option<Vec<u8>>>, all: bool) {
        self.generation += 1;
        self.indexes.retain(|p, _| !delta.contains_key(p));
        // A build thread that is gone leaves the document answering from its last build.
        let _ = self.jobs.send(Work::Edit(Job {
            generation: self.generation,
            delta,
            all,
        }));
    }
}

/// Parses an open file again: its structure index and syntax diagnostics, the last index
/// moved over the edits since it where the text does not parse. A file that is not a
/// module has neither.
pub(super) fn reparse(lang: &dyn ProductLang, path: &str, open: &mut Open) {
    if !is_module(path) {
        return;
    }
    match index(path, &open.text, lang.author()) {
        Ok(i) => {
            let i = Arc::new(i);
            open.index = Some(Arc::clone(&i));
            open.parsed = Some(i);
            open.since_parse.clear();
            open.syntax.clear();
        }
        Err(syntax) => {
            open.syntax = syntax;
            open.index = open
                .parsed
                .as_ref()
                .map(|p| Arc::new(shifted(p, &open.since_parse)));
        }
    }
}

/// Applies one content change to an open file, recording it as an edit.
pub(super) fn apply(open: &mut Open, change: TextDocumentContentChangeEvent, generation: u64) {
    let (start, end) = match change.range {
        Some(range) => (
            open.lines.offset(&open.text, range.start),
            open.lines.offset(&open.text, range.end),
        ),
        None => (0, open.text.len()),
    };
    let end = end.max(start);
    open.text.replace_range(start..end, &change.text);
    open.lines = LineIndex::new(&open.text);
    let edit = Edit {
        start,
        end,
        len: change.text.len(),
    };
    open.edits.push((generation, edit));
    open.since_parse.push(edit);
}
