//! viewer.md, the design document that holds the tables the look's tokens and lists are held to,
//! for the tests that compare a value or a list with it. It is a product's document (the
//! TypeSlides builder's `docs/design/viewer.md`): `SLIDEGLANCE_VIEWER_MD` names it.

use std::path::PathBuf;

/// viewer.md.
pub fn viewer_md() -> String {
    design_file("viewer.md")
}

/// The file at `path` beside viewer.md: viewer.md and the design assets beside it.
pub fn design_file(path: &str) -> String {
    let doc = std::env::var_os("SLIDEGLANCE_VIEWER_MD")
        .expect("SLIDEGLANCE_VIEWER_MD names the builder's docs/design/viewer.md");
    let file = PathBuf::from(doc)
        .parent()
        .expect("SLIDEGLANCE_VIEWER_MD names a file")
        .join(path);
    std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()))
}
