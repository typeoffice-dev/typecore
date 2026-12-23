//! What the server sends back from a build: the document's snapshot kept, the edits a request
//! still needs kept, the diagnostics of every file published, and the product's `built` notification.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use lsp_server::{ErrorCode, Message, Response};
use lsp_types::PublishDiagnosticsParams;
use lsp_types::notification::{Notification as _, PublishDiagnostics};

use super::convert;
use super::worker::Event;
use crate::place::file_of;
use crate::{BuiltParams, HISTORY, LspProduct, ServeError, Server};

impl<P: LspProduct> Server<'_, P> {
    pub(super) fn event(&mut self, event: Event<P>) -> Result<(), ServeError> {
        let (root, snapshot) = match event {
            Event::Built { root, snapshot } => (root, snapshot),
            Event::Rendered { id, result } => {
                let response = match result {
                    Ok(r) => Response::new_ok(id, r),
                    Err(e) => Response::new_err(id, ErrorCode::RequestFailed as i32, e),
                };
                return self.send(Message::Response(response));
            }
        };
        let Some(deck) = self.decks.get_mut(&root) else {
            return Ok(());
        };
        let generation = snapshot.generation;
        deck.take_built(Arc::clone(&snapshot));
        if let Some(report) = &snapshot.layout {
            deck.history.push_back((
                generation,
                self.product.history(report, &snapshot.report.diagnostics),
            ));
            while deck.history.len() > HISTORY {
                deck.history.pop_front();
            }
        }
        let errors = snapshot.report.errors;
        self.publish(&root)?;
        self.notify(
            &format!("{}built", self.product.method_prefix()),
            BuiltParams {
                root: root.to_string_lossy().into_owned(),
                version: generation,
                errors,
            },
        )
    }

    /// Publishes the diagnostics of every file of the document that has any or had some.
    pub(super) fn publish(&mut self, root: &Path) -> Result<(), ServeError> {
        let Some(deck) = self.decks.get(root) else {
            return Ok(());
        };
        let mut paths: BTreeSet<String> = deck.published.clone();
        paths.extend(deck.open.keys().cloned());
        if let Some(s) = &deck.snapshot {
            for d in s
                .report
                .diagnostics
                .iter()
                .map(AsRef::as_ref)
                .chain(&s.types_stale)
            {
                paths.insert(file_of(d, deck.lang.entry()).to_string());
            }
        }
        for path in paths {
            self.publish_file(root, &path)?;
        }
        Ok(())
    }

    /// Publishes the diagnostics of one file: its syntax as it is now, and its build's.
    pub(super) fn publish_file(&mut self, root: &Path, path: &str) -> Result<(), ServeError> {
        let report_typed = self.settings.report_type_expressible;
        let language = self.language();
        let Some(deck) = self.decks.get_mut(root) else {
            return Ok(());
        };
        let diagnostics = convert::diagnostics_of(deck, path, report_typed, language);
        let Some(uri) = deck.uri(path) else {
            return Ok(());
        };
        if diagnostics.is_empty() {
            if !deck.published.remove(path) && !deck.open.contains_key(path) {
                return Ok(());
            }
        } else {
            deck.published.insert(path.to_string());
        }
        let version = deck.open.get(path).map(|o| o.version);
        self.notify(
            PublishDiagnostics::METHOD,
            PublishDiagnosticsParams {
                uri,
                diagnostics,
                version,
            },
        )
    }
}
