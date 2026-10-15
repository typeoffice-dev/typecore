//! What this crate makes of every metafile in a directory:
//! `cargo run -p slideglance-emf --example corpus <dir>`. The evaluation
//! in the crate's module doc was taken with this.

use std::path::PathBuf;
use std::{env, fs};

use slideglance_emf::{extract_raster, to_svg};

fn main() {
    let dir = env::args().nth(1).expect("a directory of metafiles");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("read dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("emf") || e.eq_ignore_ascii_case("wmf"))
        })
        .collect();
    files.sort();
    for path in files {
        let bytes = fs::read(&path).expect("read");
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let raster = extract_raster(&bytes)
            .map(|r| format!("{} {} B", r.format.media_type(), r.bytes.len()));
        let svg_note = match to_svg(&bytes) {
            Ok(v) => format!("svg {} B", v.len()),
            Err(e) => format!("{e}"),
        };
        println!("{name:38} raster={raster:?}  {svg_note}");
    }
}
