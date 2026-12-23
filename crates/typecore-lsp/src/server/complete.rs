//! Completion and the children request over the protocol.

use lsp_server::ErrorCode;
use lsp_types::{
    CompletionItem, CompletionList, CompletionParams, CompletionResponse, CompletionTextEdit,
    InsertTextFormat, TextDocumentPositionParams, TextEdit,
};

use crate::complete::{CompletionEntry, children_at_offset, completion_at};
use crate::{ChildrenAt, LineIndex, LspProduct, Server, invalid};

/// Completion at a child position or in a prop value the document decides.
pub(crate) fn completion<P: LspProduct>(
    server: &mut Server<'_, P>,
    p: CompletionParams,
) -> Result<Option<CompletionResponse>, (ErrorCode, String)> {
    let at = p.text_document_position;
    let Some((root, path)) = server.locate(&at.text_document.uri) else {
        return Ok(None);
    };
    let language = server.language();
    let Server { decks, product, .. } = server;
    let Some(deck) = decks.get_mut(&root) else {
        return Ok(None);
    };
    let Some(text) = deck.text(&path).map(|t| t.into_owned()) else {
        return Ok(None);
    };
    let lines = LineIndex::new(&text);
    let offset = lines.offset(&text, at.position);
    let Some(found) = completion_at(deck, product.as_ref(), &path, offset, language) else {
        return Ok(None);
    };
    let items = found
        .items
        .into_iter()
        .map(|e| item(e, &text, &lines))
        .collect();
    Ok(Some(CompletionResponse::List(CompletionList {
        is_incomplete: found.incomplete,
        items,
    })))
}

fn item(e: CompletionEntry, text: &str, lines: &LineIndex) -> CompletionItem {
    let also: Vec<TextEdit> = e
        .also
        .into_iter()
        .map(|c| TextEdit::new(lines.range(text, c.range), c.text))
        .collect();
    CompletionItem {
        label: e.label,
        kind: Some(e.kind),
        detail: e.detail,
        sort_text: Some(e.sort_text),
        filter_text: e.filter_text,
        insert_text_format: e.snippet.then_some(InsertTextFormat::SNIPPET),
        text_edit: Some(CompletionTextEdit::Edit(TextEdit::new(
            lines.range(text, e.replace),
            e.text,
        ))),
        additional_text_edits: (!also.is_empty()).then_some(also),
        ..CompletionItem::default()
    }
}

/// The product's `allowedChildren` request.
pub(crate) fn allowed_children_at<P: LspProduct>(
    server: &mut Server<'_, P>,
    p: TextDocumentPositionParams,
) -> Result<ChildrenAt, (ErrorCode, String)> {
    let (root, path) = server
        .locate(&p.text_document.uri)
        .ok_or_else(|| invalid("the file is not in a document"))?;
    let Server { decks, product, .. } = server;
    let deck = decks.get_mut(&root).ok_or_else(|| invalid("no document"))?;
    let text = deck
        .text(&path)
        .ok_or_else(|| invalid("no such file"))?
        .into_owned();
    let offset = LineIndex::new(&text).offset(&text, p.position);
    children_at_offset(deck, product.as_ref(), &path, offset).ok_or_else(|| {
        (
            ErrorCode::ContentModified,
            "the file does not parse".to_string(),
        )
    })
}
