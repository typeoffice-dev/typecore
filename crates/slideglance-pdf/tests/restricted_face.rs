//! A face whose `OS/2` `fsType` does not let it be embedded is drawn as its outlines alone:
//! the page carries no font program and no text layer for it, and says the text was left
//! out of the layer.

mod common;

use std::sync::Arc;

use slideglance_draw::{Item, Point};
use slideglance_font::FontFace;
use slideglance_pdf::{PdfOptions, PdfOutput, PdfPage, Undrawn, UndrawnKind, export};
use slideglance_pdf_inspect::{Token, objects, page_stream, text_objects, tokens};

use common::{run, slide};

/// The fixture face with its `OS/2` `fsType` set to `fs_type`. Its `OS/2` table is version 3,
/// which carries the bitmap-only bit.
fn face_with(fs_type: u16) -> Arc<FontFace> {
    let mut bytes =
        include_bytes!("../../../testing/fixtures/fonts/SlideglanceTest-Regular.ttf").to_vec();
    let tables = usize::from(u16::from_be_bytes([bytes[4], bytes[5]]));
    let record = (0..tables)
        .map(|i| 12 + 16 * i)
        .find(|at| &bytes[*at..*at + 4] == b"OS/2")
        .expect("the face has an OS/2 table");
    let offset = u32::from_be_bytes([
        bytes[record + 8],
        bytes[record + 9],
        bytes[record + 10],
        bytes[record + 11],
    ]) as usize;
    bytes[offset + 8..offset + 10].copy_from_slice(&fs_type.to_be_bytes());
    Arc::new(FontFace::from_bytes(bytes, 0).expect("the face parses"))
}

/// The tokens of a content stream outside its text objects, `BT` to `ET`: what it paints.
fn painted(stream: &[u8]) -> Vec<Token> {
    let mut out = Vec::new();
    let mut in_text = false;
    for token in tokens(stream) {
        match &token {
            Token::Op(op) if op == "BT" => in_text = true,
            Token::Op(op) if op == "ET" => in_text = false,
            _ if !in_text => out.push(token),
            _ => {}
        }
    }
    out
}

/// One page drawing a run of the characters the fixture carries in `face`.
fn exported(face: &Arc<FontFace>) -> (PdfOutput, String) {
    let mut list = slide(Vec::new());
    let words = run(
        &mut list,
        face,
        "Restricted",
        32.0,
        Point::new(100.0, 200.0),
    );
    list.items = vec![Item::Glyphs(words)];
    let out = export(
        &[PdfPage::new(&list, std::slice::from_ref(face))],
        &PdfOptions::default(),
    )
    .expect("export");
    let objects = objects(&out.pdf);
    let dicts: String = objects.iter().map(|o| o.dict.as_str()).collect();
    (out, dicts)
}

#[test]
fn a_face_that_forbids_embedding_is_drawn_as_its_outlines_alone() {
    // Installable: embedded, with a text layer.
    let (open, dicts) = exported(&face_with(0));
    assert!(open.undrawn.is_empty(), "{:?}", open.undrawn);
    assert!(dicts.contains("/FontFile2"), "the face is embedded");
    let open_stream = page_stream(&objects(&open.pdf));
    assert_eq!(text_objects(&open_stream).len(), 1);

    // Restricted-license embedding (bit 1) and bitmap embedding only (bit 9): not embedded.
    for fs_type in [0x0002, 0x0200] {
        let (out, dicts) = exported(&face_with(fs_type));
        assert!(
            !dicts.contains("/FontFile2"),
            "fsType {fs_type:#06x}: no font program"
        );
        let stream = page_stream(&objects(&out.pdf));
        assert!(text_objects(&stream).is_empty(), "fsType {fs_type:#06x}");
        assert_eq!(
            out.undrawn,
            vec![Undrawn {
                page: 1,
                kind: UndrawnKind::Text,
                count: 1,
            }],
            "fsType {fs_type:#06x}"
        );
        // The outlines are drawn all the same: the page paints what the open face's page
        // paints, and the open page adds only the state its text layer is shown in.
        let restricted = painted(&stream);
        let open = painted(&open_stream);
        assert!(!restricted.is_empty());
        assert!(
            open.starts_with(&restricted),
            "fsType {fs_type:#06x}: the page draws the run's outlines"
        );
        let paints = ["m", "l", "c", "h", "re", "f", "f*", "S", "B", "Do", "sh"];
        assert!(
            open[restricted.len()..]
                .iter()
                .all(|t| !matches!(t, Token::Op(op) if paints.contains(&op.as_str()))),
            "fsType {fs_type:#06x}: {:?}",
            &open[restricted.len()..]
        );
    }

    // Preview and print, or editable: embedded.
    for fs_type in [0x0004, 0x0008] {
        let (out, dicts) = exported(&face_with(fs_type));
        assert!(out.undrawn.is_empty(), "fsType {fs_type:#06x}");
        assert!(dicts.contains("/FontFile2"), "fsType {fs_type:#06x}");
    }
}
