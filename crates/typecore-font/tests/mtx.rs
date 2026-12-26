//! MicroType Express decoded against the font it was encoded from: the sample face of
//! `testing/fixtures/fonts/make-mtx-sample.py`, compressed by sfntly's encoder, decodes
//! to its tables byte for byte, every glyph's outline point for point, and every glyph's
//! instructions pushing the same values before the same code.

use crate::common;

use std::collections::BTreeMap;

use ttf_parser::{Face, GlyphId, OutlineBuilder};
use typecore_font::FontFace;
use typecore_font::embedded::{embedded_face_bytes, embedded_face_bytes_counted};
use typecore_font::mtx;

fn sample() -> Vec<u8> {
    common::font("TypecoreTest-MtxSample.ttf")
}

fn compressed_part() -> Vec<u8> {
    common::font("TypecoreTest-MtxSample.eot")
}

/// The MicroType Express payload of an Embedded OpenType file.
fn payload(eot: &[u8]) -> &[u8] {
    let le32 = |at: usize| u32::from_le_bytes(eot[at..at + 4].try_into().unwrap()) as usize;
    let (size, data) = (le32(0), le32(4));
    &eot[size - data..size]
}

/// An sfnt's tables by tag.
fn tables(font: &[u8]) -> BTreeMap<[u8; 4], &[u8]> {
    let be = |at: usize, n: usize| {
        font[at..at + n]
            .iter()
            .fold(0usize, |v, b| (v << 8) | usize::from(*b))
    };
    (0..be(4, 2))
        .map(|i| {
            let rec = 12 + 16 * i;
            let tag: [u8; 4] = font[rec..rec + 4].try_into().unwrap();
            let (offset, length) = (be(rec + 8, 4), be(rec + 12, 4));
            (tag, &font[offset..offset + length])
        })
        .collect()
}

#[derive(Default)]
struct Path(Vec<String>);

impl OutlineBuilder for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(format!("M{x},{y}"));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(format!("L{x},{y}"));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.push(format!("Q{x1},{y1},{x},{y}"));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.push(format!("C{x1},{y1},{x2},{y2},{x},{y}"));
    }
    fn close(&mut self) {
        self.0.push("Z".into());
    }
}

/// A glyph's instructions as the values its leading push instructions push and the code
/// after them.
fn split_pushes(code: &[u8]) -> (Vec<i32>, Vec<u8>) {
    let mut values = Vec::new();
    let mut i = 0;
    while i < code.len() {
        let op = code[i];
        let (n, word, header) = match op {
            0x40 | 0x41 => (usize::from(code[i + 1]), op == 0x41, 2),
            0xB0..=0xBF => (usize::from(op & 7) + 1, op & 8 != 0, 1),
            _ => break,
        };
        i += header;
        for _ in 0..n {
            if word {
                values.push(i32::from(i16::from_be_bytes([code[i], code[i + 1]])));
                i += 2;
            } else {
                values.push(i32::from(code[i]));
                i += 1;
            }
        }
    }
    (values, code[i..].to_vec())
}

/// Each glyph's instruction bytes, read from `glyf` through `loca`.
fn glyph_instructions(font: &[u8]) -> Vec<Vec<u8>> {
    let t = tables(font);
    let head = t[b"head"];
    let long = i16::from_be_bytes([head[50], head[51]]) == 1;
    let loca = t[b"loca"];
    let glyf = t[b"glyf"];
    let offset = |i: usize| {
        if long {
            u32::from_be_bytes(loca[4 * i..4 * i + 4].try_into().unwrap()) as usize
        } else {
            usize::from(u16::from_be_bytes([loca[2 * i], loca[2 * i + 1]])) * 2
        }
    };
    let count = loca.len() / if long { 4 } else { 2 } - 1;
    let be16 = |g: &[u8], at: usize| u16::from_be_bytes([g[at], g[at + 1]]);
    (0..count)
        .map(|i| {
            let g = &glyf[offset(i)..offset(i + 1)];
            if g.is_empty() {
                return Vec::new();
            }
            let contours = be16(g, 0) as i16;
            let at = if contours >= 0 {
                10 + 2 * contours as usize
            } else {
                let mut at = 10;
                loop {
                    let flags = be16(g, at);
                    at += 4 + if flags & 1 != 0 { 4 } else { 2 };
                    at += if flags & 0x08 != 0 {
                        2
                    } else if flags & 0x40 != 0 {
                        4
                    } else if flags & 0x80 != 0 {
                        8
                    } else {
                        0
                    };
                    if flags & 0x20 == 0 {
                        if flags & 0x100 == 0 {
                            return Vec::new();
                        }
                        break at;
                    }
                }
            };
            let len = usize::from(be16(g, at));
            g[at + 2..at + 2 + len].to_vec()
        })
        .collect()
}

/// The samples: the font, its compressed form, and whether its stored bounding boxes
/// are its points' extents. sfntly writes no bounding box, so a decoded glyph's is its
/// points' extent; DejaVu Sans states some that are not.
fn samples() -> [(Vec<u8>, Vec<u8>, bool); 2] {
    [
        (sample(), compressed_part(), true),
        (
            common::font("DejaVuSans.ttf"),
            common::font("DejaVuSans.mtx.eot"),
            false,
        ),
    ]
}

#[test]
fn the_samples_decode_to_their_tables_byte_for_byte() {
    for tag in [
        b"hdmx", b"cvt ", b"hmtx", b"cmap", b"maxp", b"fpgm", b"prep",
    ] {
        assert!(
            tables(&sample()).contains_key(tag),
            "the premise: the sample has {:?}",
            tag
        );
    }
    for (original, part, _) in samples() {
        let decoded = mtx::decode(payload(&part)).expect("the sample decodes");
        let (a, b) = (tables(&original), tables(&decoded));
        assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>());
        for (tag, data) in &a {
            match tag {
                b"glyf" | b"loca" => {}
                // The checksum adjustment and the loca format are the rebuild's own.
                b"head" => {
                    let mut x = data.to_vec();
                    let mut y = b[tag].to_vec();
                    for v in [&mut x, &mut y] {
                        v[8..12].fill(0);
                        v[50..52].fill(0);
                    }
                    assert_eq!(x, y, "head");
                }
                _ => assert_eq!(*data, b[tag], "{}", String::from_utf8_lossy(tag)),
            }
        }
    }
}

#[test]
fn every_glyph_decodes_to_its_outline_and_its_pushes() {
    for (original, part, boxes_are_extents) in samples() {
        let decoded = mtx::decode(payload(&part)).expect("the sample decodes");
        let (fa, fb) = (
            Face::parse(&original, 0).unwrap(),
            Face::parse(&decoded, 0).unwrap(),
        );
        assert_eq!(fa.number_of_glyphs(), fb.number_of_glyphs());
        let (ia, ib) = (glyph_instructions(&original), glyph_instructions(&decoded));
        assert!(
            ia.iter().filter(|i| !i.is_empty()).count() > 10,
            "the premise: the sample's glyphs carry instructions"
        );
        for id in 0..fa.number_of_glyphs() {
            let (mut pa, mut pb) = (Path::default(), Path::default());
            let ba = fa.outline_glyph(GlyphId(id), &mut pa);
            let bb = fb.outline_glyph(GlyphId(id), &mut pb);
            assert_eq!(pa.0, pb.0, "glyph {id} outline");
            if boxes_are_extents {
                assert_eq!(ba, bb, "glyph {id} bounding box");
            }
            assert_eq!(
                fa.glyph_hor_advance(GlyphId(id)),
                fb.glyph_hor_advance(GlyphId(id))
            );
            let i = usize::from(id);
            assert_eq!(
                split_pushes(&ia[i]),
                split_pushes(&ib[i]),
                "glyph {id} instructions"
            );
        }
    }
}

#[test]
fn a_compressed_embedded_part_reads_as_its_face() {
    let bytes = embedded_face_bytes(&compressed_part(), "ppt/fonts/font1.fntdata")
        .expect("the compressed part decodes");
    let face = FontFace::from_bytes(bytes, 0).expect("a face parses from it");
    let original = FontFace::from_bytes(sample(), 0).unwrap();
    assert_eq!(face.units_per_em(), original.units_per_em());
}

#[test]
fn a_container_that_is_not_microtype_express_is_refused() {
    assert!(mtx::decode(&[]).is_err());
    assert!(mtx::decode(&[4, 0, 0, 0, 0, 0, 10, 0, 0, 10]).is_err());
    // Offsets out of order.
    assert!(mtx::decode(&[3, 0, 0, 0, 0, 0, 20, 0, 0, 10]).is_err());
    // A truncated stream.
    let part = compressed_part();
    let p = payload(&part);
    assert!(mtx::decode(&p[..p.len() / 2]).is_err());
}

/// The last block of the part is broken: what the blocks before it decoded to was done.
#[test]
fn a_part_that_does_not_decode_counts_what_was_done_for_it() {
    let read = |part: &[u8]| {
        let mut work = 0;
        let font = embedded_face_bytes_counted(part, "ppt/fonts/font1.fntdata", &mut work);
        (font.map(|font| font.len() as u64).ok(), work)
    };
    let mut part = compressed_part();
    let (length, whole) = read(&part);
    let length = length.expect("the part decodes");
    // The part, the font written and at least as much decoded for it.
    assert!(whole > part.len() as u64 + length);
    let end = part.len();
    part[end - 4..].fill(0xFF);
    let (font, broken) = read(&part);
    assert_eq!(font, None);
    assert!(broken > part.len() as u64 && broken < whole);
}
