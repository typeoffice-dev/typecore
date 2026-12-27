//! The queries an editor asks of a document's TSX text (`docs/design/agent-authoring.md`,
//! language server): completion, hover, definition, rename and quick fixes over a [`Documents`]
//! set, answered in document paths and byte ranges, and, with the `server` feature, the language
//! server that asks them over the protocol ([`serve_product`]).
//!
//! The queries answer from what the set holds: each open file's text and structure index, parsed
//! again on every change (the `A` requests), and the document's last builds (the `B` and `C`
//! requests). Positions from a build are moved over the edits made since it, and a finding
//! whose element was edited away is dropped.

mod answer;
mod complete;
mod documents;
mod fixes;
mod inspect;
mod navigate;
mod place;
mod product;
#[cfg(feature = "server")]
mod server;
mod snapshot;
mod stale;
mod text;

use typecore_model::language::Catalog;

pub use answer::{Place, Refusal, RefusalKind, TextChange};
pub use complete::{
    ChildOption, ChildrenAt, CompletionContext, CompletionEntry, Completions, ProductCompletion,
    attribute_text, children_at_offset, completion_at, component_of,
};
pub use documents::Documents;
pub use fixes::{QuickFix, moved_edits, quick_fixes};
pub use inspect::{HoverPlace, HoverText, hover_at, hover_place};
pub use navigate::{
    ValueAt, built_start, literal_text, node_of, nodes, prop_number, prop_str, tag_place, value_at,
};
pub use place::current;
pub use product::{Analysed, ChildOptions, LspProduct, PropField, TagSnippet};
#[cfg(feature = "server")]
pub use product::{ProductRequest, ServerRequest};
#[cfg(feature = "server")]
pub use server::*;
pub use snapshot::{Snapshot, module_texts};
pub use stale::shifted;
pub use text::{Edit, LineIndex, path_uri, shift, source_offset, source_range, unshift, uri_path};

static LSP_WORDS: Catalog = Catalog::new(
    &[include_str!("../strings/en/lsp.ftl")],
    &[include_str!("../strings/ko/lsp.ftl")],
);

/// The server's own words (`strings/<tag>/lsp.ftl`), made in the client's language.
pub fn lsp_words() -> &'static Catalog {
    &LSP_WORDS
}

#[cfg(test)]
mod words {
    use super::lsp_words;

    #[test]
    fn the_servers_words_are_whole_in_every_language() {
        assert_eq!(lsp_words().problems(), Vec::<String>::new());
    }
}
