//! What the server holds of each document: the document its queries read, its build thread,
//! and what the client was told of it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};

use crossbeam_channel::Sender;
use lsp_types::{TextDocumentContentChangeEvent, Uri};

use super::worker::{Job, Work};
use crate::documents::{Documents, Open};
use crate::{LspProduct, path_uri};

/// One document of the server.
pub struct Deck<P: LspProduct> {
    pub(crate) documents: Documents<P>,
    /// The name the protocol diagnostics of the document carry as their source.
    pub(crate) source: &'static str,
    pub(crate) root: PathBuf,
    pub(super) jobs: Sender<Work>,
    /// What was kept of the last builds' layout reports, by edit count, for `sinceVersion`.
    pub(crate) history: VecDeque<(u64, P::History)>,
    /// The files diagnostics were last published for.
    pub(super) published: BTreeSet<String>,
}

impl<P: LspProduct> Deref for Deck<P> {
    type Target = Documents<P>;

    fn deref(&self) -> &Documents<P> {
        &self.documents
    }
}

impl<P: LspProduct> DerefMut for Deck<P> {
    fn deref_mut(&mut self) -> &mut Documents<P> {
        &mut self.documents
    }
}

impl<P: LspProduct> Deck<P> {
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
        self.documents.indexes.retain(|p, _| !delta.contains_key(p));
        // A build thread that is gone leaves the document answering from its last build.
        let _ = self.jobs.send(Work::Edit(Job {
            generation: self.documents.generation,
            delta,
            all,
        }));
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
    open.replace(start..end, &change.text, generation);
}
