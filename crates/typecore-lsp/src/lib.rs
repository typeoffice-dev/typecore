//! The language server every product shares: positions and ranges between the protocol and
//! the source text, the edits made to an open text since it last parsed, and the structure
//! index of the last parse moved over them.

mod stale;
mod text;

pub use stale::shifted;
pub use text::{Edit, LineIndex, path_uri, shift, source_offset, source_range, unshift, uri_path};
