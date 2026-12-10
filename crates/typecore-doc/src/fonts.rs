//! The font files a document keeps of its own: the files under `fonts/` of a font file's
//! extension, which the layout reads beside the document's embedded faces and the app font set.

/// The folder a document keeps its own fonts in, by document path.
pub const FONT_FOLDER: &str = "fonts/";
/// The extensions of a font file, compared without regard to case.
const EXTENSIONS: [&str; 3] = ["ttf", "otf", "ttc"];

/// Whether `path` names a font file of the document's own: a font under `fonts/`, by its
/// extension. The layout reads these beside the document's embedded faces and the app font
/// set.
pub fn is_font_path(path: &str) -> bool {
    path.starts_with(FONT_FOLDER)
        && path
            .rsplit_once('.')
            .is_some_and(|(_, ext)| EXTENSIONS.iter().any(|e| ext.eq_ignore_ascii_case(e)))
}
