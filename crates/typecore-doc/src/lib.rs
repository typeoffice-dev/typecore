//! The document every product shares: its files and where they are read from, the reading of a
//! document folder confined to that folder, the reading of a folder others write to
//! ([`SharedFolder`]), the files a document links to outside it, the pixel
//! sizes of its pictures, the structure indexes of its modules, the transforms of its modules,
//! and the model a product built from it ([`DocumentModel`]).
//!
//! A product decides which hidden files a folder's reading keeps ([`read_folder`]) and which
//! product a module is indexed against ([`ModuleIndexes::new`]).

mod built;
mod chain;
mod changed;
mod config;
#[cfg(not(target_arch = "wasm32"))]
mod confine;
pub mod data;
mod error;
mod eval;
mod faces;
mod fonts;
mod linked;
mod memo;
mod model;
mod modules;
mod names;
mod own_folder;
mod picture;
mod placed;
mod product;
mod same;
#[cfg(any(unix, windows))]
mod shared_folder;
mod sources;
pub mod terms;
mod unfollowed;
pub mod variants;
mod work;

use std::collections::BTreeMap;
#[cfg(not(target_arch = "wasm32"))]
use std::io;
#[cfg(not(target_arch = "wasm32"))]
use std::path::Path;

pub use built::Built;
pub use chain::{ChainError, EmbeddedSource, OwnFaces, own_faces, require_readable, text_resolver};
pub use changed::Changed;
pub use config::{
    Kept, ProfilePaths, ReviewSettings, profiles, read_config, variables_findings, variables_module,
};
#[cfg(not(target_arch = "wasm32"))]
pub use confine::{
    FolderStanding, append_deck_file, folder_standing, list_deck_files, move_deck_entry,
    read_deck_file, remove_deck_file, stands_in_deck, write_by_rename, write_deck_file,
};
pub use error::{DocError, ProductError};
pub use eval::{EvalError, EvalWork, TransformCache, Transformed, transform_modules};
pub use faces::{
    DocumentFaces, Embedded, EmbeddedList, EmbeddedTypeface, FolderFace, UnreadFace, UnreadReason,
    Unwrap, face_parses,
};
pub use fonts::{FONT_FOLDER, is_font_path};
pub use linked::{LinkedReader, MAX_LINKED_BYTES, MAX_LINKED_FILES, resolve_local};
pub use memo::{FontsSeen, Memo, STUB_MIN_BYTES, Work};
pub use model::{DocumentModel, SharedModel};
pub use modules::{ModuleIndexError, ModuleIndexes};
pub use names::FileNames;
pub use own_folder::OwnFolder;
pub use picture::pixel_size;
pub use placed::{DiagnosticPlace, ElementDescription, PlacedDiagnostic};
pub use product::{BuildRequest, InputKind, LocalBoxFuture, Overlaid, Product, ProductInputs};
pub use same::{Difference, FieldPath, Tier, ValueOrigin};
#[cfg(any(unix, windows))]
pub use shared_folder::{SharedEntries, SharedFolder, SharedWrite};
#[cfg(not(target_arch = "wasm32"))]
pub use sources::{FolderSource, disk_path};
pub use sources::{ModuleText, Sources};
use typecore_model::assets::DocumentFiles;
pub use variants::{ModuleKeys, VariantCache};
pub use work::{PartMemo, PartWork};

/// Whether a path is a source the document's modules are made from: a TSX, TS, JSX or JS file
/// that is not a declaration file. Every other file is one the modules refer to.
pub fn is_module(path: &str) -> bool {
    [".tsx", ".ts", ".jsx", ".js"]
        .iter()
        .any(|ext| path.ends_with(ext))
        && !path.ends_with(".d.ts")
}

/// A document's files by document-relative path: its module sources and the files they refer
/// to.
pub type Files = BTreeMap<String, Vec<u8>>;

/// Whether a document folder's reading skips the entry named `name` (a file or a folder, at any
/// depth): a hidden entry or `node_modules`. The hidden files a product keeps are read besides.
/// A host that reads a folder without [`read_folder`] skips the same entries.
#[must_use]
pub fn skipped_in_document_folder(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules"
}

/// Reads a document folder: every file under it, by document-relative path with `/`
/// separators, skipping `node_modules` and hidden entries but for the hidden files `kept`
/// ([`skipped_in_document_folder`]).
#[cfg(not(target_arch = "wasm32"))]
pub fn read_folder(root: &Path, kept: &[&str]) -> io::Result<Files> {
    read_folder_in(root, None, kept)
}

/// Reads a document folder as [`read_folder`] does, the kept files inside the product's own
/// folder `own` read from an earlier folder while the folder is absent
/// ([`OwnFolder::read_from`]), under their own paths.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_folder_in(root: &Path, own: Option<&OwnFolder>, kept: &[&str]) -> io::Result<Files> {
    let mut out = BTreeMap::new();
    visit_folder(root, own, kept, |path, bytes| {
        out.insert(path, bytes);
    })?;
    Ok(out)
}

/// Hands every file [`read_folder`] reads to `visit`, one at a time, by document path.
#[cfg(not(target_arch = "wasm32"))]
fn visit_folder(
    root: &Path,
    own: Option<&OwnFolder>,
    kept: &[&str],
    mut visit: impl FnMut(String, Vec<u8>),
) -> io::Result<()> {
    let deck = confine::DeckRoot::new(root)?;
    let from = own.map(|own| (own, own.read_from(root)));
    for &kept in kept {
        let read = from.map_or_else(|| kept.to_string(), |(own, from)| own.read_path(kept, from));
        if root.join(&read).is_file() {
            visit(kept.to_string(), deck.read(&read)?);
        }
    }
    deck.walk(skipped_in_document_folder, visit)
}
