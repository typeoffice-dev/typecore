//! The resolver chain a document's text is measured and drawn through: the document's own
//! faces (the font files of its folder's `fonts/` and the faces its package embeds), then the
//! app font set. The layout measures the words through it and a renderer handed the same chain
//! draws every run in the face the layout measured.
//!
//! Which parts of a package are embedded faces, and how a part's bytes are read into one, is
//! the product's: it answers through [`EmbeddedSource`]. The order of the chain is the core's.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use typecore_font::{
    AppFontError, AppFonts, FontReport, FontResolver, ParsedSetFont, deck_resolver_parsed,
};
use typecore_model::assets::DocumentFiles;

use crate::faces::{DocumentFaces, Embedded, UnreadFace};

/// What a document's product reads of the faces its package embeds.
pub trait EmbeddedSource {
    /// The faces the document embeds and the parts that gave none, taken from what `faces`
    /// keeps where a part's content is unchanged ([`DocumentFaces::embedded`]).
    fn embedded(&self, faces: &mut DocumentFaces) -> Embedded;
}

/// Why a resolver chain could not be made.
#[derive(Debug)]
pub enum ChainError {
    /// One of the document's embedded faces was read and does not parse: the parser's
    /// message.
    Faces(String),
    /// The app font set reads no face, so no family resolves through the chain.
    App(AppFontError),
}

impl fmt::Display for ChainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChainError::Faces(message) => write!(f, "the document's faces: {message}"),
            ChainError::App(e) => write!(f, "{e}"),
        }
    }
}

impl Error for ChainError {}

/// A document's own faces: its folder's and the embedded ones.
pub struct OwnFaces {
    folder: Vec<Arc<ParsedSetFont>>,
    embedded: Vec<Arc<ParsedSetFont>>,
    /// The parser's message for the first embedded face that was read and does not parse.
    invalid: Option<String>,
}

impl OwnFaces {
    /// The faces in the order [`deck_resolver_parsed`] takes them. The chain lets the later of
    /// two equally near faces for one name win, so the faces of higher priority go last: the
    /// embedded faces, which an exported package carries, over the folder's, which it does
    /// not.
    ///
    /// # Errors
    ///
    /// [`ChainError::Faces`] when one of the embedded faces does not parse.
    pub fn parsed(self) -> Result<Vec<Arc<ParsedSetFont>>, ChainError> {
        if let Some(message) = self.invalid {
            return Err(ChainError::Faces(message));
        }
        let mut faces = self.folder;
        faces.extend(self.embedded);
        Ok(faces)
    }
}

/// The document's own faces, the folder's under `files`' `fonts/` and the ones `source`
/// embeds, taken from `faces` where their content is unchanged, with the files that did not
/// read: the embedded parts' first, then the folder's.
pub fn own_faces(
    source: &dyn EmbeddedSource,
    files: &dyn DocumentFiles,
    faces: &mut DocumentFaces,
) -> (OwnFaces, Vec<UnreadFace>) {
    let embedded = source.embedded(faces);
    let mut unread = embedded.unread;
    let (folder, unread_folder) = faces.faces(files);
    unread.extend(unread_folder);
    let own = OwnFaces {
        folder,
        embedded: embedded.faces,
        invalid: embedded.invalid,
    };
    (own, unread)
}

/// The app font set a text is measured and drawn in must read at least one of the faces
/// every resolver chain ends in ([`AppFonts::reads_a_face`]). A set that reads none (its
/// folder missing, nothing fetched) resolves no family, and measuring through it walks the
/// whole failing chain for every fragment of every text.
///
/// # Errors
///
/// [`ChainError::App`] when `app` reads no face.
pub fn require_readable(app: &AppFonts) -> Result<(), ChainError> {
    app.require_a_face().map_err(ChainError::App)
}

/// The resolver chain the document's text is drawn through: its own faces ([`own_faces`])
/// and then `app`, recording into `report` which step answered each family it is asked for.
/// The resolver may be shared with threads that draw the document's pages.
///
/// # Errors
///
/// [`ChainError::App`] when `app` reads no face, [`ChainError::Faces`] when one of the
/// document's embedded faces does not parse.
pub fn text_resolver(
    source: &dyn EmbeddedSource,
    files: &dyn DocumentFiles,
    app: &Arc<AppFonts>,
    faces: &mut DocumentFaces,
    report: &Arc<FontReport>,
) -> Result<Box<dyn FontResolver + Send + Sync>, ChainError> {
    require_readable(app)?;
    let (own, _) = own_faces(source, files, faces);
    Ok(Box::new(deck_resolver_parsed(&own.parsed()?, app, report)))
}
