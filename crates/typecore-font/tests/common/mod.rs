//! Font files for the integration tests: the repository's fixtures first, then the app font
//! cache that `scripts/fetch-fonts.py` fills (`$TYPECORE_FONTS`, or `target/fonts` at the
//! repository root).

use std::path::PathBuf;

/// The repository root.
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The directory the app font set is cached in.
pub fn app_font_dir() -> PathBuf {
    typecore_font::env::FONTS
        .get()
        .map_or_else(|| root().join("target/fonts"), PathBuf::from)
}

/// The bytes of `name`, a fixture or a file of the app font set.
///
/// # Panics
///
/// When neither place holds it, naming the script that fills the cache.
pub fn font(name: &str) -> Vec<u8> {
    let fixture = root().join("testing/fixtures/fonts").join(name);
    if fixture.exists() {
        return std::fs::read(fixture).expect("a fixture reads");
    }
    let cached = app_font_dir().join(name);
    std::fs::read(&cached).unwrap_or_else(|error| {
        panic!(
            "{name} is neither a fixture nor in {}; run scripts/fetch-fonts.py ({error})",
            app_font_dir().display()
        )
    })
}
