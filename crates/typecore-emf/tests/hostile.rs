//! Hostile metafiles: the interpreter is never left to panic.
//!
//! A `wasm32-unknown-unknown` build aborts on a panic, so every metafile the
//! interpreter would panic on has to be refused before it runs. This test is
//! where the cases came from and what keeps them closed: it mutates the test
//! metafiles (every truncation, every 16- and 32-bit field set to a value at
//! a limit, and bit flips from a fixed seed) and requires that no result is
//! the native fallback's report that the interpreter panicked. Each case it
//! found is checked in `src/validate.rs`.

use std::panic;
use std::path::PathBuf;

use typecore_emf::{VectorError, to_svg};

/// What `to_svg` reports, natively, when the interpreter panicked.
pub(crate) const PANICKED: &str = "the interpreter panicked";

fn fixture(name: &str) -> Vec<u8> {
    let path: PathBuf = [
        env!("CARGO_MANIFEST_DIR"),
        "..",
        "..",
        "testing",
        "fixtures",
        name,
    ]
    .iter()
    .collect();
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub(crate) fn words(values: &[i32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn shorts(values: &[i16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

pub(crate) fn record(kind: u32, payload: &[u8]) -> Vec<u8> {
    let size = u32::try_from(8 + payload.len()).expect("small");
    [kind.to_le_bytes().as_slice(), &size.to_le_bytes(), payload].concat()
}

/// An EMF of `records` after a header naming five handles, closed by an
/// end-of-file record.
pub(crate) fn emf(mut records: Vec<Vec<u8>>) -> Vec<u8> {
    records.push(record(14, &words(&[0, 16, 20])));
    let total = 88 + records.iter().map(Vec::len).sum::<usize>();
    let mut out = record(1, &[]);
    out.truncate(4);
    out.extend_from_slice(&88u32.to_le_bytes());
    out.extend(words(&[0, 0, 199, 119, 0, 0, 5292, 3175]));
    out.extend_from_slice(&0x464D_4520u32.to_le_bytes());
    out.extend_from_slice(&0x0001_0000u32.to_le_bytes());
    out.extend_from_slice(&u32::try_from(total).expect("small").to_le_bytes());
    out.extend_from_slice(
        &u32::try_from(records.len() + 1)
            .expect("small")
            .to_le_bytes(),
    );
    out.extend_from_slice(&5u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend(words(&[0, 0, 0, 1920, 1080, 508, 286]));
    assert_eq!(out.len(), 88);
    for r in records {
        out.extend(r);
    }
    out
}

/// An EMF of the records a drawing program writes, one of each kind the
/// interpreter reads lengths or object indexes from: the window, pens and
/// brushes, shapes, polygons in both widths, arcs, a path, a font and text,
/// a palette, a bitmap, and deletions.
fn drawing_emf() -> Vec<u8> {
    let mut r = vec![
        record(9, &words(&[200, 120])),
        record(11, &words(&[200, 120])),
        record(38, &words(&[1, 0, 2, 0, 0x0000_00FF])),
        record(39, &words(&[2, 0, 0x0000_FF00, 0])),
        record(37, &words(&[1])),
        record(37, &words(&[2])),
        record(43, &words(&[10, 10, 50, 40])),
        record(42, &words(&[60, 10, 100, 40])),
        record(44, &words(&[10, 50, 50, 90, 5, 5])),
    ];
    r.push(record(
        86,
        &[words(&[0, 0, 100, 100, 3]), shorts(&[0, 0, 40, 0, 20, 30])].concat(),
    ));
    r.push(record(
        87,
        &[words(&[0, 0, 100, 100, 3]), shorts(&[5, 5, 45, 5, 25, 35])].concat(),
    ));
    r.push(record(
        91,
        &[
            words(&[0, 0, 100, 100, 2, 6, 3, 3]),
            shorts(&[0, 0, 10, 0, 10, 10, 20, 20, 30, 20, 30, 30]),
        ]
        .concat(),
    ));
    r.push(record(
        4,
        &[words(&[0, 0, 100, 100, 2]), words(&[1, 1, 60, 60])].concat(),
    ));
    r.push(record(45, &words(&[10, 10, 90, 90, 10, 50, 90, 50])));
    r.push(record(47, &words(&[10, 10, 90, 90, 10, 50, 90, 50])));
    r.push(record(59, &[]));
    r.push(record(27, &words(&[5, 5])));
    r.push(record(54, &words(&[50, 50])));
    r.push(record(60, &[]));
    r.push(record(62, &words(&[0, 0, 100, 100])));
    // EMR_EXTCREATEFONTINDIRECTW: index 3, a LOGFONTW of 92 bytes and the
    // rest of a LOGFONTPANOSE's 320, then selected.
    let mut font = words(&[3, -12, 0, 0, 0, 400]);
    font.extend([0u8; 8]);
    font.extend("Arial".encode_utf16().flat_map(u16::to_le_bytes));
    font.resize(4 + 320, 0);
    r.push(record(82, &font));
    r.push(record(37, &words(&[3])));
    // EMR_EXTTEXTOUTW: bounds, mode, scales, then the text structure with its
    // string and spacing after it.
    let mut text = words(&[0, 0, 100, 100, 1]);
    text.extend(1.0f32.to_le_bytes());
    text.extend(1.0f32.to_le_bytes());
    text.extend(words(&[10, 10, 2, 76, 0, 0, 0, 100, 100, 80]));
    text.extend("Hi".encode_utf16().flat_map(u16::to_le_bytes));
    text.extend(words(&[7, 7]));
    r.push(record(84, &text));
    // EMR_CREATEPALETTE: index 4, version 0x300, two entries.
    let mut palette = words(&[4]);
    palette.extend(0x300u16.to_le_bytes());
    palette.extend(2u16.to_le_bytes());
    palette.extend([1, 2, 3, 0, 4, 5, 6, 0]);
    r.push(record(49, &palette));
    // EMR_STRETCHDIBITS of one 24-bit pixel: its info header at 80, its
    // pixel at 120.
    let mut bitmap = words(&[
        0,
        0,
        10,
        10,
        0,
        0,
        0,
        0,
        1,
        1,
        80,
        40,
        120,
        4,
        0,
        0x00CC_0020,
        10,
        10,
    ]);
    bitmap.extend(words(&[40, 1, 1]));
    bitmap.extend(1u16.to_le_bytes());
    bitmap.extend(24u16.to_le_bytes());
    bitmap.extend(words(&[0, 4, 0, 0, 0, 0]));
    bitmap.extend([0, 0, 255, 0]);
    r.push(record(81, &bitmap));
    r.push(record(40, &words(&[1])));
    r.push(record(40, &words(&[2])));
    emf(r)
}

/// A placeable WMF drawing a pen, a rectangle and a triangle.
fn drawing_wmf() -> Vec<u8> {
    let records: [&[u16]; 5] = [
        &[0x02FA, 0, 1, 0, 0, 0x00FF, 0],
        &[0x012D, 0],
        &[0x041B, 50, 60, 10, 20],
        &[0x0324, 3, 0, 0, 40, 0, 20, 30],
        &[0x0000],
    ];
    let mut body = Vec::new();
    let mut largest = 0u32;
    for r in records {
        let size = u32::try_from(r.len() + 2).expect("small");
        largest = largest.max(size);
        body.extend_from_slice(&size.to_le_bytes());
        body.extend(r.iter().flat_map(|w| w.to_le_bytes()));
    }
    let mut out = 0x9AC6_CDD7u32.to_le_bytes().to_vec();
    out.extend(0u16.to_le_bytes());
    out.extend(shorts(&[0, 0, 100, 100]));
    out.extend(1440u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    let checksum = out
        .as_chunks::<2>()
        .0
        .iter()
        .fold(0u16, |x, c| x ^ u16::from_le_bytes([c[0], c[1]]));
    out.extend(checksum.to_le_bytes());
    for w in [1u16, 9, 0x0300] {
        out.extend(w.to_le_bytes());
    }
    out.extend(
        u32::try_from(9 + body.len() / 2)
            .expect("small")
            .to_le_bytes(),
    );
    out.extend(1u16.to_le_bytes());
    out.extend(largest.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(body);
    out
}

/// Every mutation of `seed` the test plays.
fn mutations(seed: &[u8], flips: usize) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = (0..seed.len()).map(|cut| seed[..cut].to_vec()).collect();
    for at in (0..seed.len().saturating_sub(3)).step_by(2) {
        for v in [
            0u32,
            1,
            0x7FFF,
            0x8000,
            0xFFFF,
            0x0001_0000,
            0x7FFF_FFFF,
            0x8000_0000,
            u32::MAX,
        ] {
            let mut m = seed.to_vec();
            m[at..at + 4].copy_from_slice(&v.to_le_bytes());
            out.push(m);
            let mut m = seed.to_vec();
            m[at..at + 2].copy_from_slice(&v.to_le_bytes()[..2]);
            out.push(m);
        }
    }
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..flips {
        let mut m = seed.to_vec();
        for _ in 0..=next() % 4 {
            let at = usize::try_from(next() % seed.len() as u64).expect("small");
            m[at] ^= 1 << (next() % 8);
        }
        out.push(m);
    }
    out
}

#[test]
fn the_seeds_play() {
    assert!(to_svg(&fixture("vector-metafile.emf")).is_ok());
    let svg = to_svg(&drawing_emf()).expect("the drawing EMF plays");
    let svg = String::from_utf8(svg).expect("UTF-8");
    assert!(svg.contains("Hi"), "the text is drawn");
    assert!(to_svg(&drawing_wmf()).is_ok());
}

#[test]
fn no_mutated_metafile_reaches_a_panic() {
    // The native fallback catches the panics; their messages are noise here.
    panic::set_hook(Box::new(|_| {}));
    let seeds = [fixture("vector-metafile.emf"), drawing_emf(), drawing_wmf()];
    let mut played = 0;
    let mut panicked = Vec::new();
    for (n, seed) in seeds.iter().enumerate() {
        for (i, m) in mutations(seed, 3000).iter().enumerate() {
            played += 1;
            if to_svg(m) == Err(VectorError::Unreadable(PANICKED.to_owned())) {
                panicked.push((n, i));
            }
        }
    }
    let _ = panic::take_hook();
    assert!(played > 25_000, "{played}");
    assert!(
        panicked.is_empty(),
        "{} of {played} panicked, first {:?}",
        panicked.len(),
        &panicked[..panicked.len().min(5)]
    );
}

#[test]
fn a_header_shorter_than_its_fields_is_refused() {
    // The interpreter reads the header's 88 bytes whatever its size says, then
    // the records after them; a walk that took the size at its word would read
    // the header's last fields as a record and never reach the deletion of an
    // object the table has no room for.
    let mut stated_short = emf(vec![record(40, &words(&[99]))]);
    stated_short[4..8].copy_from_slice(&72u32.to_le_bytes());
    assert!(matches!(to_svg(&stated_short), Err(VectorError::Unreadable(why)) if why != PANICKED));
}
