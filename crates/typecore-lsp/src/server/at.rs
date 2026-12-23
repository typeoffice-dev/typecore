//! A protocol position resolved to its document.

use std::path::PathBuf;

use lsp_types::{Position, Uri};

use crate::{LineIndex, LspProduct, Server};

/// A document position resolved to its document: the document root, the document path, the text as it
/// is now and the byte offset.
pub struct At {
    pub root: PathBuf,
    pub path: String,
    pub text: String,
    pub lines: LineIndex,
    pub offset: usize,
}

pub fn at<P: LspProduct>(server: &mut Server<'_, P>, uri: &Uri, pos: Position) -> Option<At> {
    let (root, path) = server.locate(uri)?;
    let deck = server.decks.get(&root)?;
    let text = deck.text(&path)?.into_owned();
    let lines = LineIndex::new(&text);
    let offset = lines.offset(&text, pos);
    Some(At {
        root,
        path,
        text,
        lines,
        offset,
    })
}
