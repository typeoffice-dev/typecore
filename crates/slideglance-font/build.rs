//! Turns `data/extracted-metrics.tsv` into the faces and packed advances that
//! `src/extracted_metrics.rs` includes from `OUT_DIR`.
//!
//! The text table is the only committed form of the extracted metrics, so the
//! Rust statics and the advance blob are always built from the same rows.
//! Layout of the blob, per face, in little-endian u16s: the 224 advances of
//! U+0020..U+00FF, then (first, last, advance) per block, then (character,
//! advance) per exception. A face's `vertical` rows become its
//! `vertical_forms` pairs.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

const TABLE: &str = "data/extracted-metrics.tsv";
const SCALARS: [&str; 14] = [
    "weight",
    "italic",
    "units_per_em",
    "ascender",
    "descender",
    "line_gap",
    "typo_ascender",
    "typo_descender",
    "typo_line_gap",
    "win_ascent",
    "win_descent",
    "use_typo_metrics",
    "cap_height",
    "x_height",
];
const BOOLEANS: [&str; 2] = ["italic", "use_typo_metrics"];
const BASIC_LEN: usize = 0xE0;

struct Face {
    source: String,
    blocks: usize,
    exceptions: usize,
    widths_at: usize,
    vertical: Vec<(u16, u16)>,
}

fn main() {
    println!("cargo:rerun-if-changed={TABLE}");
    let text = fs::read_to_string(TABLE).unwrap_or_else(|e| panic!("{TABLE}: {e}"));
    let mut blob: Vec<u8> = Vec::new();
    let mut faces: Vec<Face> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = || format!("{TABLE}:{}", index + 1);
        let fields: Vec<&str> = line.split('\t').collect();
        match fields[0] {
            "face" => faces.push(face(&fields, blob.len() / 2, &at())),
            "basic" => {
                let advances: Vec<u16> =
                    fields[1].split(' ').map(|w| number(w, 10, &at())).collect();
                assert_eq!(
                    advances.len(),
                    BASIC_LEN,
                    "{}: basic needs {BASIC_LEN} advances",
                    at()
                );
                push(&mut blob, &advances);
            }
            "block" => {
                let row = [
                    number(fields[1], 16, &at()),
                    number(fields[2], 16, &at()),
                    number(fields[3], 10, &at()),
                ];
                push(&mut blob, &row);
                current(&mut faces, &at()).blocks += 1;
            }
            "exception" => {
                let row = [number(fields[1], 16, &at()), number(fields[2], 10, &at())];
                push(&mut blob, &row);
                current(&mut faces, &at()).exceptions += 1;
            }
            "vertical" => {
                let pair = (number(fields[1], 16, &at()), number(fields[2], 16, &at()));
                current(&mut faces, &at()).vertical.push(pair);
            }
            other => panic!("{}: unknown row kind {other:?}", at()),
        }
    }

    let mut rust = String::from(
        "// Offsets are generated, not read by a person.\n#[allow(clippy::unreadable_literal)]\nstatic FACES: &[Face] = &[\n",
    );
    for f in &faces {
        let mut vertical = f.vertical.clone();
        vertical.sort_unstable();
        let pairs: Vec<String> = vertical
            .iter()
            .map(|(from, to)| format!("('\\u{{{from:04X}}}', '\\u{{{to:04X}}}')"))
            .collect();
        let _ = writeln!(
            rust,
            "    Face {{ {} vertical_forms: &[{}], widths_at: {}, block_count: {}, exception_count: {} }},",
            f.source,
            pairs.join(", "),
            f.widths_at,
            f.blocks,
            f.exceptions
        );
    }
    rust.push_str("];\n");

    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    fs::write(out.join("extracted_metrics.rs"), rust).expect("write extracted_metrics.rs");
    fs::write(out.join("extracted_widths.bin"), blob).expect("write extracted_widths.bin");
}

fn face(fields: &[&str], widths_at: usize, at: &str) -> Face {
    assert_eq!(
        fields.len(),
        3 + SCALARS.len(),
        "{at}: a face row has {} fields",
        3 + SCALARS.len()
    );
    let aliases: Vec<String> = fields[2]
        .split('|')
        .filter(|a| !a.is_empty())
        .map(|a| format!("{a:?}"))
        .collect();
    let mut source = format!(
        "family: {:?}, aliases: &[{}],",
        fields[1],
        aliases.join(", ")
    );
    for (name, value) in SCALARS.iter().zip(&fields[3..]) {
        let value = if BOOLEANS.contains(name) {
            match *value {
                "0" => "false",
                "1" => "true",
                other => panic!("{at}: {name} is {other:?}, not 0 or 1"),
            }
        } else {
            value
                .parse::<i32>()
                .unwrap_or_else(|e| panic!("{at}: {name} {value:?}: {e}"));
            value
        };
        let _ = write!(source, " {name}: {value},");
    }
    Face {
        source,
        blocks: 0,
        exceptions: 0,
        widths_at,
        vertical: Vec::new(),
    }
}

fn current<'a>(faces: &'a mut [Face], at: &str) -> &'a mut Face {
    faces
        .last_mut()
        .unwrap_or_else(|| panic!("{at}: a row before any face"))
}

fn number(text: &str, radix: u32, at: &str) -> u16 {
    u16::from_str_radix(text, radix).unwrap_or_else(|e| panic!("{at}: {text:?}: {e}"))
}

fn push(blob: &mut Vec<u8>, words: &[u16]) {
    for word in words {
        blob.extend_from_slice(&word.to_le_bytes());
    }
}
