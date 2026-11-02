//! Writes `fonts/coverage.lock`: for each file the chain ends in, the pages of code points its
//! character map maps ([`slideglance_font::app_fonts::coverage`]).
//!
//! `cargo run -p slideglance-font --example font_coverage -- <fonts dir> > fonts/coverage.lock`
//! after `scripts/fetch-fonts.py` has fetched the set the lock pins.

use std::path::PathBuf;
use std::process::ExitCode;

use slideglance_font::app_fonts::coverage::{encode, file_pages};
use slideglance_font::{AppStyle, LAST_RESORT_FAMILIES, app_font_files};

fn main() -> ExitCode {
    let Some(dir) = std::env::args_os().nth(1).map(PathBuf::from) else {
        eprintln!("usage: font_coverage <fonts dir>");
        return ExitCode::FAILURE;
    };
    let files = match app_font_files() {
        Ok(files) => files,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "# Which pages of {} code points each file the chain ends in maps, one bit per page,",
        slideglance_font::app_fonts::coverage::PAGE
    );
    println!("# keyed by the file's pinned SHA-256. Written by the font_coverage example of");
    println!(
        "# slideglance-font from the fetched files; a test compares it with their character maps."
    );
    for file in files.iter().filter(|file| {
        matches!(file.style, AppStyle::Regular | AppStyle::Variable)
            && LAST_RESORT_FAMILIES.contains(&file.family.as_str())
    }) {
        let bytes = match std::fs::read(dir.join(&file.file)) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("{}: {error}", file.file);
                return ExitCode::FAILURE;
            }
        };
        let bits = match file_pages(&bytes) {
            Ok(bits) => bits,
            Err(error) => {
                eprintln!("{}: {error}", file.file);
                return ExitCode::FAILURE;
            }
        };
        let sha: String = file
            .sha256
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        println!("\n[[file]]");
        println!("file = \"{}\"", file.file);
        println!("sha256 = \"{sha}\"");
        println!("pages = \"{}\"", encode(&bits));
    }
    ExitCode::SUCCESS
}
