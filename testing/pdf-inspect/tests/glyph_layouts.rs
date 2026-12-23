//! Glyph origins in the two layouts a slide's PDF can put text in besides
//! a plain horizontal line: a vertical (`Identity-V`) column of CJK text,
//! and text drawn inside form XObjects.
//!
//! The vertical case is the CJK-equality evidence for the reader: four
//! columns of identical structure, one per script (Japanese kana, Hangul,
//! Simplified Chinese, Traditional Chinese), each with a glyph carrying
//! its own `/W2` entry, glyphs on the `/DW2` default (where `vx` is half
//! the horizontal width), `Tc` and a `TJ` step. The reader has no branch
//! per script, so the four columns must read alike, offset only by where
//! each column starts.

use std::fmt::Write as _;

use typecore_pdf_inspect::{GlyphError, read_glyphs};

use crate::common;

use common::{Expected, assert_glyphs, file, stream};

/// The four scripts, each three characters as UTF-16BE hex, in CID order
/// from 1: Japanese, Korean, Simplified Chinese, Traditional Chinese.
const SCRIPTS: [[&str; 3]; 4] = [
    ["3042", "3044", "3046"],
    ["AC00", "B098", "B2E4"],
    ["6C49", "8BED", "4E66"],
    ["6F22", "8A9E", "66F8"],
];

/// Where each script's column starts, x in points.
const COLUMN_X: [f64; 4] = [100.0, 160.0, 220.0, 280.0];

fn vertical_fixture() -> Vec<u8> {
    let mut cmap = String::from("begincmap\n12 beginbfchar\n");
    let mut widths = String::new();
    let mut vertical = String::new();
    let mut content = String::new();
    for (script, chars) in SCRIPTS.iter().enumerate() {
        let first = 1 + 3 * script;
        for (offset, unit) in chars.iter().enumerate() {
            let _ = writeln!(cmap, "<{:04X}> <{unit}>", first + offset);
        }
        // Horizontal widths w0: 1000, 880, 960. Only the first glyph has
        // a /W2 entry: w1y -1100, position vector (450, 870).
        let _ = write!(widths, "{first} [1000 880 960] ");
        let _ = write!(vertical, "{first} [-1100 450 870] ");
        let _ = writeln!(
            content,
            "BT /V1 20 Tf 0.5 Tc 1 0 0 1 {} 500 Tm [<{:04X}> 120 <{:04X}{:04X}>] TJ ET",
            COLUMN_X[script],
            first,
            first + 1,
            first + 2
        );
    }
    cmap.push_str("endbfchar\nendcmap\n");
    file(&[
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (
            2,
            b"<< /Type /Pages /MediaBox [0 0 720 540] /Count 1 /Kids [3 0 R] >>".to_vec(),
        ),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /Contents 5 0 R\n\
              /Resources << /Font << /V1 10 0 R >> >> >>"
                .to_vec(),
        ),
        (5, stream("", content.as_bytes())),
        (
            10,
            b"<< /Type /Font /Subtype /Type0 /BaseFont /ABCDEF+VerticalCJK\n\
              /Encoding /Identity-V /DescendantFonts [11 0 R] /ToUnicode 12 0 R >>"
                .to_vec(),
        ),
        (
            11,
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /ABCDEF+VerticalCJK\n\
                 /W [ {widths}] /W2 [ {vertical}] >>"
            )
            .into_bytes(),
        ),
        (12, stream("", cmap.as_bytes())),
    ])
}

#[test]
fn a_vertical_column_reads_alike_in_every_cjk_script() {
    let pages = read_glyphs(&vertical_fixture()).expect("the fixture reads");
    let glyphs = &pages[0].glyphs;
    assert!(glyphs.iter().all(|g| g.vertical), "every glyph is vertical");
    // Size 20, Tc 0.5. Each column's text position starts at (x, 500).
    // Glyph 1 (/W2: w1y -1100, v (450, 870)): origin (x - 9, 500 - 17.4);
    //   ty = -1100/1000 * 20 + 0.5 = -21.5, so the pen is at 478.5.
    // TJ 120: ty = -120/1000 * 20 = -2.4, the pen at 476.1.
    // Glyph 2 (/DW2: w1y -1000, vy 880, vx = 880/2): origin
    //   (x - 8.8, 476.1 - 17.6 = 458.5); ty -19.5, the pen at 456.6.
    // Glyph 3 (vx = 960/2): origin (x - 9.6, 456.6 - 17.6 = 439).
    let texts = [
        ["あ", "い", "う"],
        ["가", "나", "다"],
        ["汉", "语", "书"],
        ["漢", "語", "書"],
    ];
    let mut expected = Vec::new();
    for (column, x) in COLUMN_X.iter().enumerate() {
        let [one, two, three] = texts[column];
        for (text, dx, y) in [(one, 9.0, 482.6), (two, 8.8, 458.5), (three, 9.6, 439.0)] {
            expected.push(Expected {
                text,
                x_pt: x - dx,
                y_pt: y,
                font: "VerticalCJK",
                size_pt: 20.0,
            });
        }
    }
    assert_glyphs(glyphs, &expected);
}

fn form_fixture() -> Vec<u8> {
    file(&[
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (
            2,
            b"<< /Type /Pages /MediaBox [0 0 720 540] /Count 1 /Kids [3 0 R] >>".to_vec(),
        ),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /Contents 5 0 R\n\
              /Resources << /Font << /F1 20 0 R >>\n\
              /XObject << /Fm1 30 0 R /Fm2 31 0 R /Fm3 32 0 R >> >> >>"
                .to_vec(),
        ),
        (
            5,
            stream("", b"q 1 0 0 1 50 60 cm /Fm1 Do Q /Fm2 Do /Fm3 Do"),
        ),
        (
            20,
            b"<< /Type /Font /Subtype /TrueType /BaseFont /PageFont\n\
              /FirstChar 65 /Widths [500 600 700] >>"
                .to_vec(),
        ),
        (
            21,
            b"<< /Type /Font /Subtype /TrueType /BaseFont /FormFont\n\
              /FirstChar 65 /Widths [600 400] >>"
                .to_vec(),
        ),
        // A form with its own matrix and its own font.
        (
            30,
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Matrix [2 0 0 2 10 0]\n\
                 /Resources << /Font << /G1 21 0 R >> >>",
                b"BT /G1 10 Tf 1 0 0 1 5 7 Tm (AB) Tj ET",
            ),
        ),
        // A form stating no resources: it reads the page's.
        (
            31,
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 100 100]",
                b"BT /F1 12 Tf 1 0 0 1 100 200 Tm (C) Tj ET",
            ),
        ),
        // A form drawing the second inside its own matrix. Its resources
        // hold no font, so the inner form still reads the page's.
        (
            32,
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Matrix [1 0 0 1 0 -100]\n\
                 /Resources << /XObject << /Fm2 31 0 R >> >>",
                b"/Fm2 Do",
            ),
        ),
    ])
}

#[test]
fn text_inside_form_xobjects_stands_under_their_matrices() {
    let pages = read_glyphs(&form_fixture()).expect("the fixture reads");
    // Fm1: CTM = /Matrix x cm = [2 0 0 2 60 60]; (5, 7) -> (70, 74), size
    // 10 * 2. B is 0.6 * 10 = 6 units on: (2 * 11 + 60, 74) = (82, 74).
    // Fm2 alone: (100, 200). Fm2 inside Fm3: moved down 100.
    assert_glyphs(
        &pages[0].glyphs,
        &[
            Expected {
                text: "A",
                x_pt: 70.0,
                y_pt: 74.0,
                font: "FormFont",
                size_pt: 20.0,
            },
            Expected {
                text: "B",
                x_pt: 82.0,
                y_pt: 74.0,
                font: "FormFont",
                size_pt: 20.0,
            },
            Expected {
                text: "C",
                x_pt: 100.0,
                y_pt: 200.0,
                font: "PageFont",
                size_pt: 12.0,
            },
            Expected {
                text: "C",
                x_pt: 100.0,
                y_pt: 100.0,
                font: "PageFont",
                size_pt: 12.0,
            },
        ],
    );
}

#[test]
fn a_form_that_draws_itself_and_an_unknown_font_are_errors() {
    let looping = file(&[
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (
            2,
            b"<< /Type /Pages /MediaBox [0 0 720 540] /Count 1 /Kids [3 0 R] >>".to_vec(),
        ),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /Contents 5 0 R\n\
              /Resources << /XObject << /L 40 0 R >> >> >>"
                .to_vec(),
        ),
        (5, stream("", b"/L Do")),
        (
            40,
            stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 1 1]\n\
                 /Resources << /XObject << /L 40 0 R >> >>",
                b"/L Do",
            ),
        ),
    ]);
    assert_eq!(read_glyphs(&looping), Err(GlyphError::NestingTooDeep));

    let unknown = file(&[
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (
            2,
            b"<< /Type /Pages /MediaBox [0 0 720 540] /Count 1 /Kids [3 0 R] >>".to_vec(),
        ),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /Contents 5 0 R >>".to_vec(),
        ),
        (5, stream("", b"BT /Nope 10 Tf (A) Tj ET")),
    ]);
    assert!(matches!(
        read_glyphs(&unknown),
        Err(GlyphError::Malformed { .. })
    ));
}
