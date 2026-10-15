//! Embedded font parts unwrapped to the sfnt a face parses from: a bare face, an EOT
//! container plain and XOR'd, a compressed payload that does not decode refused, and a part obfuscated with
//! the GUID it is named for.

mod common;

use slideglance_font::FontFace;
use slideglance_font::embedded::{EmbeddedFaceError, embedded_face_bytes};

const XOR_FLAG: u32 = 0x1000_0000;
const COMPRESSED_FLAG: u32 = 0x0000_0004;

fn face() -> Vec<u8> {
    common::font("SlideglanceTest-Regular.ttf")
}

/// `payload` in an EOT container: the fixed header, a name block, then the payload.
fn eot(payload: &[u8], flags: u32) -> Vec<u8> {
    let names = [0_u8; 12];
    let header = 36 + names.len();
    let total = (header + payload.len()) as u32;
    let mut out = Vec::new();
    out.extend_from_slice(&total.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x0002_0002_u32.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&[0_u8; 18]);
    out.extend_from_slice(&0x504C_u16.to_le_bytes());
    out.extend_from_slice(&names);
    out.extend_from_slice(payload);
    out
}

#[test]
fn a_bare_face_passes_through() {
    let face = face();
    assert_eq!(
        embedded_face_bytes(&face, "ppt/fonts/font1.fntdata"),
        Ok(face)
    );
}

#[test]
fn an_eot_container_gives_its_payload_plain_or_xored() {
    let face = face();
    assert_eq!(
        embedded_face_bytes(&eot(&face, 0), "ppt/fonts/font1.fntdata"),
        Ok(face.clone())
    );
    let xored: Vec<u8> = face.iter().map(|b| b ^ 0x50).collect();
    assert_eq!(
        embedded_face_bytes(&eot(&xored, XOR_FLAG), "ppt/fonts/font1.fntdata"),
        Ok(face.clone())
    );
    // The compressed flag over a plain payload: the payload's own tag decides.
    assert_eq!(
        embedded_face_bytes(&eot(&face, COMPRESSED_FLAG), "ppt/fonts/font1.fntdata"),
        Ok(face)
    );
}

#[test]
fn a_compressed_payload_that_does_not_decode_is_refused_and_a_part_holding_no_face_is_malformed() {
    let packed = [0x5A_u8; 64];
    assert!(matches!(
        embedded_face_bytes(&eot(&packed, COMPRESSED_FLAG), "font1.fntdata"),
        Err(EmbeddedFaceError::Compressed(_))
    ));
    assert_eq!(
        embedded_face_bytes(&eot(&packed, 0), "font1.fntdata"),
        Err(EmbeddedFaceError::Malformed)
    );
    assert_eq!(
        embedded_face_bytes(&packed, "font1.fntdata"),
        Err(EmbeddedFaceError::Malformed)
    );
    // Sizes that run past the part.
    let mut short = eot(&face(), 0);
    short.truncate(short.len() - 1);
    assert_eq!(
        embedded_face_bytes(&short, "font1.fntdata"),
        Err(EmbeddedFaceError::Malformed)
    );
}

#[test]
fn a_part_named_for_a_guid_is_unscrambled_with_it() {
    let part = common::font("embed-font-guid.fntdata");
    assert!(
        FontFace::from_bytes(part.clone(), 0).is_err(),
        "the premise: the fixture is obfuscated"
    );
    let bytes = embedded_face_bytes(
        &part,
        "ppt/fonts/{12345678-1234-1234-1234-1234567890AB}.fntdata",
    )
    .expect("the GUID unscrambles it");
    FontFace::from_bytes(bytes, 0).expect("a face parses from it");
    assert_eq!(
        embedded_face_bytes(&part, "ppt/fonts/font1.fntdata"),
        Err(EmbeddedFaceError::Malformed)
    );
}
