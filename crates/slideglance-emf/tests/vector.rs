//! The vector interpreter against the generated fixture.
//!
//! `testing/fixtures/vector-metafile.emf` is written by
//! `scripts/create-metafile.py`, so the records under test
//! are known: a pen, three brushes, a rectangle, an ellipse and a
//! triangle. Regenerate the fixture with that script rather than editing
//! the bytes.

use std::path::PathBuf;

use slideglance_emf::{VectorError, to_svg};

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

#[test]
fn a_vector_metafile_draws_every_shape_its_records_name() {
    let svg = to_svg(&fixture("vector-metafile.emf")).expect("the fixture is readable");
    let svg = String::from_utf8(svg).expect("SVG is UTF-8");

    assert!(svg.starts_with("<svg "), "{svg}");
    assert_eq!(svg.matches("<rect").count(), 1, "{svg}");
    assert_eq!(svg.matches("<ellipse").count(), 1, "{svg}");
    assert_eq!(svg.matches("<polygon").count(), 1, "{svg}");

    // The brush colour of each shape, and the one pen every shape shares.
    for fill in ["#E8C860", "#50A070", "#C05050"] {
        assert!(svg.contains(fill), "no {fill} in {svg}");
    }
    assert_eq!(svg.matches("#1A3D7A").count(), 3, "one pen, three strokes");
}

#[test]
fn the_picture_is_the_box_its_frame_maps_to() {
    let svg = to_svg(&fixture("vector-metafile.emf")).expect("readable");
    let svg = String::from_utf8(svg).expect("UTF-8");
    // The frame of 52.92 x 31.75 mm at the header's 200 x 120 pixels over
    // 52 x 31 mm, one pixel past its edges, as PowerPoint lays it on the
    // picture's box (testing/powerpoint-probes/emf-pen); its size is the
    // frame at 96 dpi.
    assert!(
        svg.starts_with(
            "<svg width=\"200.01259842519684\" height=\"120\" viewBox=\"0 0 204.53846153846155 123.90322580645162\""
        ),
        "{svg}"
    );
}

#[test]
fn the_same_bytes_interpret_to_the_same_bytes() {
    // Deterministic rendering is the project's contract, and it holds
    // only as far as every step of it does.
    let bytes = fixture("vector-metafile.emf");
    assert_eq!(to_svg(&bytes), to_svg(&bytes));
}

#[test]
fn what_is_not_a_metafile_is_not_read() {
    for input in [b"".as_slice(), b"nonsense".as_slice(), &[0u8; 512]] {
        assert!(
            matches!(to_svg(input), Err(VectorError::Unreadable(_))),
            "{input:?} read as a metafile"
        );
    }
}

/// An EMF header naming `total` bytes and `count` records.
fn header(total: u32, count: u32) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&88u32.to_le_bytes());
    for value in [0i32, 0, 99, 99, 0, 0, 2645, 2645] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&0x464D_4520u32.to_le_bytes());
    out.extend_from_slice(&0x0001_0000u32.to_le_bytes());
    out.extend_from_slice(&total.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    for _ in 0..3 {
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    for value in [100i32, 100, 26, 26] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    assert_eq!(out.len(), 88);
    out
}

/// The end-of-file record every EMF closes with.
fn eof() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&14u32.to_le_bytes());
    out.extend_from_slice(&20u32.to_le_bytes());
    for value in [0u32, 0x10, 0x14] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

#[test]
fn an_emf_plus_only_metafile_is_reported_rather_than_drawn_empty() {
    // An `EMR_COMMENT` whose private data starts with `EMF+` carries
    // EMF+ records. The interpreter routes them to its EMF+ player,
    // which reads the control records and skips the drawing ones, so a
    // metafile with no down-level EMF records beside them plays to an
    // empty document. Reporting that is the point: drawing it would put
    // a blank rectangle on the slide and say nothing about why.
    let mut comment = Vec::new();
    // An EMF+ header record: type 0x4001, flags, size, data size, then
    // its version, its flags, and the two DPI fields.
    let mut plus = Vec::new();
    plus.extend_from_slice(&0x4001u16.to_le_bytes());
    plus.extend_from_slice(&0u16.to_le_bytes());
    plus.extend_from_slice(&28u32.to_le_bytes());
    plus.extend_from_slice(&16u32.to_le_bytes());
    plus.extend_from_slice(&0xdbc0_1002u32.to_le_bytes());
    plus.extend_from_slice(&1u32.to_le_bytes());
    plus.extend_from_slice(&96u32.to_le_bytes());
    plus.extend_from_slice(&96u32.to_le_bytes());

    let mut private = Vec::from(*b"EMF+");
    private.extend_from_slice(&plus);
    let data_size = u32::try_from(private.len()).expect("small");
    let size = 12 + data_size;
    comment.extend_from_slice(&70u32.to_le_bytes());
    comment.extend_from_slice(&size.to_le_bytes());
    comment.extend_from_slice(&data_size.to_le_bytes());
    comment.extend_from_slice(&private);

    let total = u32::try_from(88 + comment.len() + eof().len()).expect("small");
    let mut emf = header(total, 3);
    emf.extend_from_slice(&comment);
    emf.extend_from_slice(&eof());

    assert_eq!(to_svg(&emf), Err(VectorError::Empty));
}

#[test]
fn a_metafile_that_draws_nothing_is_told_apart_from_one_that_draws() {
    // A header and an end-of-file record and nothing between them: the
    // shape an EMF+-only metafile takes once its EMF+ records are
    // skipped. Drawing it would put an empty picture on the slide and
    // say nothing about why, so it is an error the caller can act on.
    let total = u32::try_from(88 + eof().len()).expect("small");
    let mut emf = header(total, 2);
    emf.extend_from_slice(&eof());

    assert_eq!(to_svg(&emf), Err(VectorError::Empty));
}
