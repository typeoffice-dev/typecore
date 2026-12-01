//! The documents and document files the server holds: a document read and its build thread started
//! for the first file of it the client names, and the open buffers and watched files kept in
//! step with the client, each change sent to the document's build.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lsp_types::DidChangeWatchedFilesParams;
use lsp_types::{DidChangeTextDocumentParams, FileChangeType, Uri};

use super::LspProduct;
use super::state::{apply, reparse};
use super::{Deck, Open, ServeError, Server, worker};
use crate::{LineIndex, uri_path};

impl<P: LspProduct> Server<'_, P> {
    /// The document a file belongs to, read and its build started when it is the first file of
    /// the document the server sees.
    pub(super) fn deck_of(&mut self, file: &Path) -> Option<PathBuf> {
        if let Some(root) = self.decks.keys().find(|r| file.starts_with(r)) {
            return Some(root.clone());
        }
        let root = self.host.document_root(file)?;
        let files = self.host.read_document(&root).ok()?;
        let jobs = worker::spawn(
            Arc::clone(&self.product),
            root.clone(),
            Arc::clone(&self.host),
            self.options.fonts.clone(),
            self.options.debounce,
            self.events.clone(),
        )
        .ok()?;
        let mut deck = Deck {
            lang: self.product.lang(),
            source: self.product.diagnostic_source(),
            root: root.clone(),
            files: files.clone(),
            open: BTreeMap::new(),
            indexes: BTreeMap::new(),
            jobs,
            generation: 0,
            snapshot: None,
            good: None,
            history: VecDeque::new(),
            published: BTreeSet::new(),
        };
        deck.send(files.into_iter().map(|(p, b)| (p, Some(b))).collect(), true);
        self.decks.insert(root.clone(), deck);
        Some(root)
    }

    /// The document folder and document path of the file at `uri`; `None` for a file outside
    /// every document.
    pub fn locate(&mut self, uri: &Uri) -> Option<(PathBuf, String)> {
        let file = uri_path(uri)?;
        let root = self.deck_of(&file)?;
        let path = self.decks.get(&root)?.deck_path(&file)?;
        Some((root, path))
    }

    pub(super) fn open(&mut self, uri: &Uri, version: i32, text: String) -> Result<(), ServeError> {
        let Some((root, path)) = self.locate(uri) else {
            return Ok(());
        };
        let Some(deck) = self.decks.get_mut(&root) else {
            return Ok(());
        };
        let same = deck.files.get(&path).is_some_and(|b| b == text.as_bytes());
        let mut open = Open {
            version,
            lines: LineIndex::new(&text),
            text: text.clone(),
            index: None,
            syntax: Vec::new(),
            parsed: None,
            since_parse: Vec::new(),
            edits: Vec::new(),
        };
        reparse(deck.lang, &path, &mut open);
        deck.open.insert(path.clone(), open);
        if !same {
            deck.files.insert(path.clone(), text.clone().into_bytes());
            deck.send(
                BTreeMap::from([(path.clone(), Some(text.into_bytes()))]),
                false,
            );
        }
        self.publish_file(&root, &path)
    }

    pub(super) fn change(&mut self, p: DidChangeTextDocumentParams) -> Result<(), ServeError> {
        let Some((root, path)) = self.locate(&p.text_document.uri) else {
            return Ok(());
        };
        let Some(deck) = self.decks.get_mut(&root) else {
            return Ok(());
        };
        let generation = deck.generation + 1;
        let Some(open) = deck.open.get_mut(&path) else {
            return Ok(());
        };
        for change in p.content_changes {
            apply(open, change, generation);
        }
        open.version = p.text_document.version;
        reparse(deck.lang, &path, open);
        let bytes = open.text.clone().into_bytes();
        deck.files.insert(path.clone(), bytes.clone());
        deck.send(BTreeMap::from([(path.clone(), Some(bytes))]), false);
        self.publish_file(&root, &path)
    }

    pub(super) fn close(&mut self, uri: &Uri) -> Result<(), ServeError> {
        let Some((root, path)) = self.locate(uri) else {
            return Ok(());
        };
        let host = Arc::clone(&self.host);
        let Some(deck) = self.decks.get_mut(&root) else {
            return Ok(());
        };
        deck.open.remove(&path);
        // The buffer goes; the file on disk is the document's again.
        let disk = host.read_file(&root, &path).ok().flatten();
        if deck.files.get(&path) != disk.as_ref() {
            match &disk {
                Some(b) => deck.files.insert(path.clone(), b.clone()),
                None => deck.files.remove(&path),
            };
            deck.send(BTreeMap::from([(path, disk)]), false);
        }
        Ok(())
    }

    pub(super) fn watched(&mut self, p: DidChangeWatchedFilesParams) -> Result<(), ServeError> {
        let host = Arc::clone(&self.host);
        let mut deltas: BTreeMap<PathBuf, BTreeMap<String, Option<Vec<u8>>>> = BTreeMap::new();
        for change in p.changes {
            let Some(file) = uri_path(&change.uri) else {
                continue;
            };
            let Some(root) = self.decks.keys().find(|r| file.starts_with(r)).cloned() else {
                continue;
            };
            let Some(deck) = self.decks.get(&root) else {
                continue;
            };
            let Some(path) = deck.deck_path(&file) else {
                continue;
            };
            // An open buffer stands over its file until it is closed.
            if deck.open.contains_key(&path) {
                continue;
            }
            let bytes = if change.typ == FileChangeType::DELETED {
                None
            } else {
                host.read_file(&root, &path).ok().flatten()
            };
            deltas.entry(root).or_default().insert(path, bytes);
        }
        for (root, delta) in deltas {
            if let Some(deck) = self.decks.get_mut(&root) {
                for (path, bytes) in &delta {
                    match bytes {
                        Some(b) => deck.files.insert(path.clone(), b.clone()),
                        None => deck.files.remove(path),
                    };
                }
                deck.send(delta, false);
            }
        }
        Ok(())
    }
}
