//! The chart and extended chart readers take a build unit's theme alone: none of their
//! modules names the inheritance scope a presentation resolves placeholders through.

use std::fs;
use std::path::{Path, PathBuf};

/// The Rust files of the chart readers.
fn reader_files() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![root.join("chartex/read.rs")];
    for entry in fs::read_dir(root.join("chart/read")).expect("the chart reader folder") {
        files.push(entry.expect("an entry").path());
    }
    files
}

#[test]
fn the_chart_readers_name_no_scope() {
    let files = reader_files();
    assert!(files.len() > 1);
    let naming: Vec<&PathBuf> = files
        .iter()
        .filter(|f| {
            fs::read_to_string(f)
                .expect("a reader file")
                .contains("Scope")
        })
        .collect();
    assert!(naming.is_empty(), "{naming:?}");
}
