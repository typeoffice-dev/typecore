//! References (`docs/design/agent-authoring.md`, language server, features): every place a
//! code name of the document is written, in its module and the document modules that import it, so
//! the uses of a document variable or a component are found the way an edit renames them.

use lsp_server::ErrorCode;
use lsp_types::{Location, ReferenceParams};
use typecore_author::edit::{OccurrenceKind, references as occurrences};
use typecore_doc::is_module;

use crate::LineIndex;
use crate::LspProduct;
use crate::Server;
use crate::server::at;

/// The places the binding named at the position is written: its uses, the imports of it and
/// the closing tags of a component, and its declaration when the request asks for it. A
/// position on no binding answers none.
pub(crate) fn references<P: LspProduct>(
    server: &mut Server<'_, P>,
    p: ReferenceParams,
) -> Result<Option<Vec<Location>>, (ErrorCode, String)> {
    let pos = p.text_document_position;
    let Some(at) = at(server, &pos.text_document.uri, pos.position) else {
        return Ok(None);
    };
    let Some(deck) = server.decks.get(&at.root) else {
        return Ok(None);
    };
    let mut paths: Vec<&str> = deck
        .files
        .keys()
        .chain(deck.open.keys())
        .map(String::as_str)
        .filter(|p| is_module(p))
        .collect();
    paths.sort_unstable();
    paths.dedup();
    let texts: Vec<(&str, String)> = paths
        .into_iter()
        .filter_map(|p| Some((p, deck.text(p)?.into_owned())))
        .collect();
    let modules: Vec<(&str, &str)> = texts.iter().map(|(p, t)| (*p, t.as_str())).collect();
    let Ok(found) = occurrences(&modules, &at.path, at.offset) else {
        return Ok(None);
    };
    let mut out = Vec::new();
    for o in found {
        if o.kind == OccurrenceKind::Declaration && !p.context.include_declaration {
            continue;
        }
        let Some((_, text)) = modules.iter().find(|(path, _)| *path == o.file) else {
            continue;
        };
        let Some(uri) = deck.uri(&o.file) else {
            continue;
        };
        let range = LineIndex::new(text).range(text, o.range);
        out.push(Location { uri, range });
    }
    Ok(Some(out))
}
