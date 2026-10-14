//! Font files as the web ships them.
//!
//! A page loads faces as WOFF or WOFF2 as often as it loads them as
//! TrueType or OpenType, and the measurer reads only the latter
//! (`ttf-parser` parses an sfnt). A host that hands over the faces it
//! paints with hands over whatever it fetched, so the container is
//! unwrapped here, once, before the bytes reach a parser.

use std::fmt;

/// The four bytes a WOFF 1.0 file starts with.
const WOFF1_SIGNATURE: &[u8; 4] = b"wOFF";
/// The four bytes a WOFF 2.0 file starts with.
const WOFF2_SIGNATURE: &[u8; 4] = b"wOF2";

/// A WOFF or WOFF2 file that does not decode.
#[derive(Debug)]
pub struct WebFontError(wuff::WuffErr);

impl fmt::Display for WebFontError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "failed to decode a WOFF font: {:?}", self.0)
    }
}

impl std::error::Error for WebFontError {}

/// The sfnt (TrueType, OpenType or collection) bytes of a font file:
/// a WOFF or WOFF2 file decoded, any other file returned as it is.
///
/// # Errors
///
/// [`WebFontError`] when the file carries a WOFF or WOFF2 signature and
/// does not decode.
pub fn sfnt_bytes(bytes: Vec<u8>) -> Result<Vec<u8>, WebFontError> {
    match bytes.get(..4) {
        Some(sig) if sig == WOFF1_SIGNATURE => wuff::decompress_woff1(&bytes).map_err(WebFontError),
        Some(sig) if sig == WOFF2_SIGNATURE => wuff::decompress_woff2(&bytes).map_err(WebFontError),
        _ => Ok(bytes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FontFace;

    const DEJAVU: &[u8] = include_bytes!("../../../testing/fixtures/fonts/DejaVuSans.ttf");

    #[test]
    fn an_sfnt_is_returned_as_it_is() {
        let out = sfnt_bytes(DEJAVU.to_vec()).expect("an sfnt passes through");
        assert_eq!(out, DEJAVU);
    }

    /// `sfnt` wrapped as a WOFF 1.0 file with every table stored
    /// uncompressed, which the format allows (compLength == origLength).
    fn woff1_of(sfnt: &[u8]) -> Vec<u8> {
        let be16 = |at: usize| u16::from_be_bytes([sfnt[at], sfnt[at + 1]]);
        let be32 =
            |at: usize| u32::from_be_bytes([sfnt[at], sfnt[at + 1], sfnt[at + 2], sfnt[at + 3]]);
        let num_tables = usize::from(be16(4));
        let header_len = 44 + 20 * num_tables;
        let mut dir = Vec::new();
        let mut data = Vec::new();
        for i in 0..num_tables {
            let rec = 12 + 16 * i;
            let (tag, checksum, offset, length) = (
                &sfnt[rec..rec + 4],
                be32(rec + 4),
                be32(rec + 8) as usize,
                be32(rec + 12) as usize,
            );
            let at = u32::try_from(header_len + data.len()).expect("fits");
            let len = u32::try_from(length).expect("fits");
            dir.extend_from_slice(tag);
            dir.extend_from_slice(&at.to_be_bytes());
            dir.extend_from_slice(&len.to_be_bytes());
            dir.extend_from_slice(&len.to_be_bytes());
            dir.extend_from_slice(&checksum.to_be_bytes());
            data.extend_from_slice(&sfnt[offset..offset + length]);
            while data.len() % 4 != 0 {
                data.push(0);
            }
        }
        let total = u32::try_from(header_len + data.len()).expect("fits");
        let mut out = Vec::new();
        out.extend_from_slice(WOFF1_SIGNATURE);
        out.extend_from_slice(&sfnt[0..4]);
        out.extend_from_slice(&total.to_be_bytes());
        out.extend_from_slice(&be16(4).to_be_bytes());
        out.extend_from_slice(&[0, 0]);
        let sfnt_size = u32::try_from(sfnt.len()).expect("fits");
        out.extend_from_slice(&sfnt_size.to_be_bytes());
        out.extend_from_slice(&[0; 24]);
        out.extend_from_slice(&dir);
        out.extend_from_slice(&data);
        out
    }

    #[test]
    fn a_woff_decodes_to_a_face_with_the_same_names_and_advances() {
        let woff = woff1_of(DEJAVU);
        let sfnt = sfnt_bytes(woff).expect("the WOFF decodes");
        let decoded = FontFace::from_bytes(sfnt, 0).expect("the decoded bytes parse");
        let original = FontFace::from_bytes(DEJAVU.to_vec(), 0).expect("DejaVu parses");
        assert_eq!(decoded.family_name(), original.family_name());
        assert_eq!(decoded.weight(), original.weight());
        for ch in ['A', 'W', 'i', '\u{0628}'] {
            assert_eq!(
                decoded.char_hor_advance(ch),
                original.char_hor_advance(ch),
                "advance of {ch:?}"
            );
        }
    }

    #[test]
    fn a_woff2_decodes_to_the_face_its_ttf_is() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testing/fixtures/fonts/");
        let read = |name: &str| std::fs::read(format!("{dir}{name}")).expect("the fixture");
        let woff2 = read("SlideglanceTest-Regular.woff2");
        assert_eq!(&woff2[..4], WOFF2_SIGNATURE, "the fixture is a WOFF2");
        let decoded = FontFace::from_bytes(sfnt_bytes(woff2).expect("decodes"), 0).expect("parses");
        let original =
            FontFace::from_bytes(read("SlideglanceTest-Regular.ttf"), 0).expect("the TTF parses");
        assert_eq!(decoded.family_name(), original.family_name());
        assert_eq!(decoded.units_per_em(), original.units_per_em());
        for ch in ['a', 'b', 'c', ' '] {
            assert_eq!(
                decoded.char_hor_advance(ch),
                original.char_hor_advance(ch),
                "{ch:?}"
            );
        }
    }

    #[test]
    fn a_broken_woff2_is_refused() {
        let mut bytes = WOFF2_SIGNATURE.to_vec();
        bytes.extend_from_slice(&[0; 40]);
        assert!(sfnt_bytes(bytes).is_err());
    }
}
