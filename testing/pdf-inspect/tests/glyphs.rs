//! Glyph origins read out of a PDF assembled here byte by byte, in the
//! shape macOS Quartz writes for PowerPoint: a `Tf` size of 1 with the
//! size carried by `Tm` and a scaling `cm`, simple TrueType fonts with
//! one-byte codes and a `bfrange` `ToUnicode` map, `TJ` kerning steps,
//! `Tc` and `Tz` set inside a `q` that `Q` undoes. A second page carries
//! a composite `Identity-H` font in a Flate stream whose `/Length` is an
//! indirect object, under a page tree that passes its media box down.
//!
//! Every expected figure is worked out from the operators in the
//! comments beside it, and none is an integer, so a reader that rounds,
//! truncates, drops `Tz` from the kerning step or keeps `Tc` past `Q`
//! answers a different number.

use miniz_oxide::deflate::compress_to_vec_zlib;
use typecore_pdf_inspect::{GlyphError, read_glyphs};

use crate::common;

use common::{EPSILON, Expected, assert_glyphs, file, stream};

/// Page 1's content: one text object of two lines, Quartz-shaped.
///
/// The device matrix is `Tm × CTM` = `[50 0 0 50 0 2250] × [0.24 0 0 0.24
/// 52.2 -59.52]` = `[12 0 0 12 52.2 480.48]`, so one text space unit is
/// 12 pt and the font size the page reads is 12.
const PAGE_ONE: &str = "q 0.24 0 0 0.24 52.2 -59.52 cm\n\
    BT 0.0125 Tc 90 Tz 0.75 TL 50 0 0 50 0 2250 Tm /TT2 1 Tf\n\
    [ (AB) -37 (C) 12.5 (D) ] TJ\n\
    T* 0.05 Ts 0.1 Tw (A C) Tj\n\
    ET Q\n";

/// Page 2's content: a composite font, two lines, `Tz` and `Tc` back to
/// their defaults because page 1's `Q` is not this page's concern and no
/// `q` here sets them.
const PAGE_TWO: &str = "q 1 0 0 1 100 100 cm\n\
    BT /F2 18 Tf 1 0 0 1 10 20 Tm 1.5 Tc <000100020003> Tj\n\
    30 -25.5 Td <0003 0001 0002> Tj ET Q\n\
    BT /TT2 10 Tf 1 0 0 1 300 400 Tm (DD) Tj ET\n";

const SIMPLE_CMAP: &str = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap\n\
    /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
    /CMapName /Adobe-Identity-UCS def /CMapType 2 def\n\
    1 begincodespacerange <00><FF> endcodespacerange\n\
    2 beginbfrange\n<41><44><0041>\n<20><20><0020>\nendbfrange\n\
    endcmap CMapName currentdict /CMap defineresource pop end end\n";

const COMPOSITE_CMAP: &str = "begincmap\n\
    1 begincodespacerange <0000><FFFF> endcodespacerange\n\
    1 beginbfchar\n<0001> <AC00>\nendbfchar\n\
    1 beginbfrange\n<0002><0003>[<B098> <B2E4>]\nendbfrange\nendcmap\n";

fn fixture() -> Vec<u8> {
    let compressed = compress_to_vec_zlib(PAGE_TWO.as_bytes(), 6);
    let mut page_two_stream = b"<< /Filter /FlateDecode /Length 20 0 R >>\nstream\r\n".to_vec();
    page_two_stream.extend(&compressed);
    page_two_stream.extend(b"\r\nendstream");
    file(&[
        (1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()),
        (
            2,
            b"<< /Type /Pages /MediaBox [0 0 720 540] /Count 2 /Kids [3 0 R 4 0 R]\n\
              /Resources << /Font << /TT2 10 0 R /F2 12 0 R >> >> >>"
                .to_vec(),
        ),
        (
            3,
            b"<< /Type /Page /Parent 2 0 R /Contents 5 0 R >>".to_vec(),
        ),
        (
            4,
            b"<< /Type /Page /Parent 2 0 R /Contents 6 0 R >>".to_vec(),
        ),
        (5, stream("", PAGE_ONE.as_bytes())),
        (6, page_two_stream),
        (
            10,
            b"<< /Type /Font /Subtype /TrueType /BaseFont /AAAAAC+Calibri-Bold\n\
              /FirstChar 65 /LastChar 68 /Widths [ 500 600 700 400 ]\n\
              /FontDescriptor 11 0 R /ToUnicode 13 0 R >>"
                .to_vec(),
        ),
        (
            11,
            b"<< /Type /FontDescriptor /FontName /AAAAAC+Calibri-Bold /MissingWidth 250 >>"
                .to_vec(),
        ),
        (
            12,
            b"<< /Type /Font /Subtype /Type0 /BaseFont /BCDEFG+NotoSansCJKkr-Regular\n\
              /Encoding /Identity-H /DescendantFonts [14 0 R] /ToUnicode 15 0 R >>"
                .to_vec(),
        ),
        (13, stream("", SIMPLE_CMAP.as_bytes())),
        (
            14,
            b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /BCDEFG+NotoSansCJKkr-Regular\n\
              /DW 1000 /W [ 1 [ 550 650 ] 3 3 750 ] >>"
                .to_vec(),
        ),
        (15, stream("", COMPOSITE_CMAP.as_bytes())),
        (20, compressed.len().to_string().into_bytes()),
    ])
}

#[test]
fn a_quartz_shaped_page_reads_each_glyph_at_its_origin() {
    let pages = read_glyphs(&fixture()).expect("the fixture reads");
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].media_box, [0.0, 0.0, 720.0, 540.0]);
    let calibri = "Calibri-Bold";
    // The pen in text space units, Th = 0.9, Tc = 0.0125, one unit 12 pt:
    // A at 0; B at (0.5 + 0.0125) * 0.9 = 0.46125;
    // C at 0.46125 + (0.6 + 0.0125) * 0.9 + 37/1000 * 0.9 = 1.0458;
    // D at 1.0458 + (0.7 + 0.0125) * 0.9 - 12.5/1000 * 0.9 = 1.6758.
    // x = 52.2 + 12 * pen; the baseline 0.24 * 2250 - 59.52 = 480.48.
    let line_one = 480.48;
    // T* moves down TL = 0.75 units, 9 pt; Ts 0.05 lifts by 0.6 pt.
    let line_two = 480.48 - 9.0 + 0.6;
    // The space (code 32, below /FirstChar) takes /MissingWidth 250, and
    // Tw 0.1 because it is the one-byte code 32:
    // C at 0.46125 + (0.25 + 0.0125 + 0.1) * 0.9 = 0.7875.
    assert_glyphs(
        &pages[0].glyphs,
        &[
            Expected {
                text: "A",
                x_pt: 52.2,
                y_pt: line_one,
                font: calibri,
                size_pt: 12.0,
            },
            Expected {
                text: "B",
                x_pt: 57.735,
                y_pt: line_one,
                font: calibri,
                size_pt: 12.0,
            },
            Expected {
                text: "C",
                x_pt: 64.7496,
                y_pt: line_one,
                font: calibri,
                size_pt: 12.0,
            },
            Expected {
                text: "D",
                x_pt: 72.3096,
                y_pt: line_one,
                font: calibri,
                size_pt: 12.0,
            },
            Expected {
                text: "A",
                x_pt: 52.2,
                y_pt: line_two,
                font: calibri,
                size_pt: 12.0,
            },
            Expected {
                text: " ",
                x_pt: 57.735,
                y_pt: line_two,
                font: calibri,
                size_pt: 12.0,
            },
            Expected {
                text: "C",
                x_pt: 61.65,
                y_pt: line_two,
                font: calibri,
                size_pt: 12.0,
            },
        ],
    );
    // A's own advance: 0.5 * 0.9 units of 12 pt, with no Tc in it.
    assert!((pages[0].glyphs[0].advance_pt - 5.4).abs() < EPSILON);
    assert!(
        pages[0]
            .glyphs
            .iter()
            .all(|g| g.object == 0 && !g.invisible)
    );
}

#[test]
fn a_composite_font_and_the_state_after_q_read_on_the_next_page() {
    let pages = read_glyphs(&fixture()).expect("the fixture reads");
    let noto = "NotoSansCJKkr-Regular";
    // Origin (100 + 10, 100 + 20); each step w * 18 + Tc 1.5 with Tz 100:
    // 가 0.55 -> 11.4, 나 0.65 -> 13.2, 다 0.75 -> 15.
    // Td 30 -25.5 from the line start (10, 20) puts line two at (140, 94.5).
    assert_glyphs(
        &pages[1].glyphs,
        &[
            Expected {
                text: "가",
                x_pt: 110.0,
                y_pt: 120.0,
                font: noto,
                size_pt: 18.0,
            },
            Expected {
                text: "나",
                x_pt: 121.4,
                y_pt: 120.0,
                font: noto,
                size_pt: 18.0,
            },
            Expected {
                text: "다",
                x_pt: 134.6,
                y_pt: 120.0,
                font: noto,
                size_pt: 18.0,
            },
            Expected {
                text: "다",
                x_pt: 140.0,
                y_pt: 94.5,
                font: noto,
                size_pt: 18.0,
            },
            Expected {
                text: "가",
                x_pt: 155.0,
                y_pt: 94.5,
                font: noto,
                size_pt: 18.0,
            },
            Expected {
                text: "나",
                x_pt: 166.4,
                y_pt: 94.5,
                font: noto,
                size_pt: 18.0,
            },
            // After `Q` the CTM is the identity again, and Tc 1.5, set
            // inside the `q`, is gone: the second D is 0.4 * 10 on.
            Expected {
                text: "D",
                x_pt: 300.0,
                y_pt: 400.0,
                font: "Calibri-Bold",
                size_pt: 10.0,
            },
            Expected {
                text: "D",
                x_pt: 304.0,
                y_pt: 400.0,
                font: "Calibri-Bold",
                size_pt: 10.0,
            },
        ],
    );
    assert_eq!(pages[1].glyphs[6].object, 1, "the second text object");
}

#[test]
fn a_truncated_file_is_an_error_not_a_panic() {
    let whole = fixture();
    let cut = &whole[..whole.len() / 3];
    match read_glyphs(cut) {
        Err(GlyphError::Syntax { .. } | GlyphError::NoPageTree | GlyphError::MissingObject(_)) => {}
        other => panic!("a third of a file read as {other:?}"),
    }
    assert!(matches!(
        read_glyphs(b"not a pdf"),
        Err(GlyphError::Syntax { offset: 0, .. })
    ));
}
