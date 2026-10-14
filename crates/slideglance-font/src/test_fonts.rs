//! Font files for this crate's unit tests.
//!
//! A file is looked for among the repository's fixtures first and then in the app font cache
//! that `scripts/fetch-fonts.py` fills (`$SLIDEGLANCE_FONTS`, or `target/fonts` at the
//! repository root).

use std::io;
use std::path::PathBuf;

/// The bytes of `name`, from the fixtures or the app font cache.
///
/// # Errors
///
/// `NotFound` naming both places when neither holds the file.
pub(crate) fn read(name: &str) -> io::Result<Vec<u8>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture = root.join("testing/fixtures/fonts").join(name);
    if fixture.exists() {
        return std::fs::read(fixture);
    }
    let cache = std::env::var_os("SLIDEGLANCE_FONTS")
        .map_or_else(|| root.join("target/fonts"), PathBuf::from);
    std::fs::read(cache.join(name)).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "{name} is neither a fixture nor in the app font cache {}; run scripts/fetch-fonts.py ({error})",
                cache.display()
            ),
        )
    })
}

/// The app set's last-resort faces, read from the app font cache.
///
/// # Panics
///
/// When the cache lacks one of them, naming the script that fills it.
pub(crate) fn last_resort_faces() -> Vec<std::sync::Arc<crate::opentype::FontFace>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cache = std::env::var_os("SLIDEGLANCE_FONTS")
        .map_or_else(|| root.join("target/fonts"), PathBuf::from);
    let set = crate::app_fonts::AppFonts::new(crate::app_fonts::DirectorySource::new(cache))
        .expect("the lock reads");
    let faces = set.last_resort_faces();
    assert!(
        set.failures().is_empty(),
        "run scripts/fetch-fonts.py: {:?}",
        set.failures()
    );
    faces
}
