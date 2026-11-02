//! Which code points a file of the set may carry, pinned beside the lock.
//!
//! `fonts/coverage.lock` holds, for each file the chain ends in, one bit per page of
//! [`PAGE`] code points: set when the file's character map maps a code point of the page.
//! The table is keyed by the file's pinned SHA-256, so it describes exactly the bytes the lock
//! names, and a test compares it with the character maps of the fetched files. A walk for a
//! character skips an entry whose page bit is clear without reading its file; a set bit says
//! only that the file may carry the character, so the table can claim more than the file
//! holds and never less.

use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The code points one bit of the table stands for.
pub const PAGE: u32 = 128;

/// The pages of the code space: every code point up to U+10FFFF.
pub const PAGES: usize = 0x11_0000 / PAGE as usize;

const TABLE: &str = include_str!("../../../../fonts/coverage.lock");

/// The page bits of each file, by the file's pinned SHA-256 in lower-case hexadecimal.
fn tables() -> &'static BTreeMap<String, Vec<u8>> {
    static TABLES: OnceLock<BTreeMap<String, Vec<u8>>> = OnceLock::new();
    TABLES.get_or_init(|| parse(TABLE))
}

/// The tables `text` holds, one per `[[file]]` entry with a `sha256` and a `pages` field.
fn parse(text: &str) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut sha: Option<&str> = None;
    for line in text.lines().map(str::trim) {
        if line == "[[file]]" {
            sha = None;
        } else if let Some(value) = field(line, "sha256") {
            sha = Some(value);
        } else if let Some(pages) = field(line, "pages")
            && let Some(sha) = sha
            && let Some(bits) = decode(pages)
        {
            out.insert(sha.to_owned(), bits);
        }
    }
    out
}

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let (name, value) = line.split_once('=')?;
    if name.trim() != key {
        return None;
    }
    value.trim().strip_prefix('"')?.strip_suffix('"')
}

fn decode(hex: &str) -> Option<Vec<u8>> {
    if hex.len() != PAGES / 8 * 2 {
        return None;
    }
    hex.as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

/// Whether the file with `sha256` may carry `ch`: false only when the table has the file and
/// its page of `ch` is clear. A file the table does not hold may carry anything.
pub(super) fn may_carry(sha256: &[u8; 32], ch: char) -> bool {
    let key: String = sha256.iter().map(|byte| format!("{byte:02x}")).collect();
    let Some(bits) = tables().get(&key) else {
        return true;
    };
    let page = (u32::from(ch) / PAGE) as usize;
    bits.get(page / 8)
        .is_none_or(|byte| byte & (1 << (page % 8)) != 0)
}

/// The table of a file's bytes: the bit of every page holding a code point its character map
/// maps is set. A symbol map, which a reader finds a character in at its code point and at
/// the code point less U+F000, sets both pages.
///
/// # Errors
///
/// [`ttf_parser::FaceParsingError`] when the bytes do not parse as a face.
pub fn file_pages(bytes: &[u8]) -> Result<Vec<u8>, ttf_parser::FaceParsingError> {
    let face = ttf_parser::Face::parse(bytes, 0)?;
    let mut bits = vec![0_u8; PAGES / 8];
    let mut set = |cp: u32| {
        let page = (cp / PAGE) as usize;
        if let Some(byte) = bits.get_mut(page / 8) {
            *byte |= 1 << (page % 8);
        }
    };
    if let Some(cmap) = face.tables().cmap {
        for subtable in cmap.subtables {
            let unicode = subtable.is_unicode();
            subtable.codepoints(|cp| {
                set(cp);
                if !unicode {
                    set(cp.wrapping_sub(0xF000));
                }
            });
        }
    }
    Ok(bits)
}

/// `bits` as the lower-case hexadecimal the table file holds.
pub fn encode(bits: &[u8]) -> String {
    bits.iter().map(|byte| format!("{byte:02x}")).collect()
}
