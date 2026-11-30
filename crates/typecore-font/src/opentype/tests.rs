use super::*;
use std::sync::Arc;

// Smoke / error-path tests only here. Real-font integration tests
// live in `tests/opentype_integration.rs` once the embedded-font
// fixture extraction path lands.

fn fixture(name: &str) -> Vec<u8> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testing/fixtures/fonts/");
    std::fs::read(format!("{path}{name}")).expect("font fixture")
}

/// A cloned face must point at the same buffer, never a copy.
///
/// Callers register one face under every family-name alias it
/// exposes, so a deep clone multiplies a font file by its alias
/// count. On a host walk that reaches `NotoSerifCJK.ttc` (162 MB,
/// 35 faces, several aliases each) the copies reach tens of
/// gigabytes and the process is killed before it draws a slide.
#[test]
fn clone_shares_the_buffer() {
    let face = FontFace::from_bytes(fixture("SlideglanceTest-Regular.ttf"), 0).unwrap();
    let twin = face.clone();
    assert_eq!(
        face.data().as_ptr(),
        twin.data().as_ptr(),
        "clone copied the font bytes instead of sharing them"
    );
}

/// Every face of one collection must share the collection's bytes.
///
/// `ttf-parser` indexes a TTC natively, so all faces read from the
/// same buffer; handing each one its own copy multiplies the file
/// by its face count.
#[test]
fn collection_faces_share_one_buffer() {
    let shared = Arc::new(fixture("SlideglanceTest.ttc"));
    let first = FontFace::from_shared(Arc::clone(&shared), 0).unwrap();
    let last = FontFace::from_shared(Arc::clone(&shared), 3).unwrap();
    assert_eq!(
        first.data().as_ptr(),
        last.data().as_ptr(),
        "two faces of one collection hold separate copies"
    );
    assert_ne!(
        first.face_index(),
        last.face_index(),
        "fixture should expose distinct faces"
    );
}

#[test]
fn invalid_bytes_fail_to_parse() {
    let result = FontFace::from_bytes(b"not a font".to_vec(), 0);
    assert!(matches!(result, Err(FontError::Parse(_))));
}

#[test]
fn empty_bytes_fail_to_parse() {
    let result = FontFace::from_bytes(Vec::new(), 0);
    assert!(matches!(result, Err(FontError::Parse(_))));
}

#[test]
fn font_error_display() {
    let err = FontFace::from_bytes(b"not a font".to_vec(), 0).unwrap_err();
    let s = format!("{err}");
    assert!(s.contains("failed to parse font"), "{s}");
}

// T3 (KDD-13): variable font axis API surface tests.
// These tests use DejaVuSans.ttf (non-variable) to verify the API
// compiles and behaves correctly on static faces. Variable font
// axis application tests require a real variable font binary.

#[test]
fn set_variation_stores_tag_and_value() {
    let data = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf");
    let mut face = FontFace::from_bytes(data, 0).unwrap();
    let wght = Tag::from_bytes(b"wght");
    face.set_variation(wght, 700.0);
    // Variations stored: one entry.
    assert_eq!(face.variations.len(), 1);
    assert_eq!(face.variations[0].0, wght);
    assert!((face.variations[0].1 - 700.0).abs() < 1e-6);
}

#[test]
fn set_variation_replaces_existing_tag() {
    let data = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf");
    let mut face = FontFace::from_bytes(data, 0).unwrap();
    let wght = Tag::from_bytes(b"wght");
    face.set_variation(wght, 400.0);
    face.set_variation(wght, 700.0);
    // Still only one entry for the same tag.
    assert_eq!(face.variations.len(), 1);
    assert!((face.variations[0].1 - 700.0).abs() < 1e-6);
}

/// A face's clones share the shaper it made, and a face given an axis
/// holds another: the shaper kept for the axes before shapes a
/// different instance. No face in the repository is variable, so this
/// holds the reset rather than a shaped difference.
#[test]
fn an_axis_set_after_shaping_starts_another_shaper() {
    let data = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf");
    let mut face = FontFace::from_bytes(data, 0).unwrap();
    assert!(face.shaper().is_some());
    let clone = face.clone();
    assert!(
        Arc::ptr_eq(&face.shaper, &clone.shaper),
        "a clone shares it"
    );
    face.set_variation(Tag::from_bytes(b"wght"), 700.0);
    assert!(
        !Arc::ptr_eq(&face.shaper, &clone.shaper),
        "an axis starts another"
    );
    let bolder = clone.with_variation(Tag::from_bytes(b"wght"), 700.0);
    assert!(!Arc::ptr_eq(&bolder.shaper, &clone.shaper));
}

#[test]
fn set_variation_multiple_distinct_tags() {
    let data = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf");
    let mut face = FontFace::from_bytes(data, 0).unwrap();
    face.set_variation(Tag::from_bytes(b"wght"), 700.0);
    face.set_variation(Tag::from_bytes(b"wdth"), 75.0);
    assert_eq!(face.variations.len(), 2);
}

/// The em and the variable flag are read when the face is made and
/// answered from there: each is what the parsed face says, on a face
/// whose em is 2048 and one whose em is 1000.
#[test]
fn a_face_answers_its_em_as_parsed() {
    for (name, em) in [
        ("DejaVuSans.ttf", 2048),
        ("NotoSansCJKkr-Regular.otf", 1000),
    ] {
        let face = FontFace::from_bytes(crate::test_fonts::read(name).unwrap(), 0).unwrap();
        assert_eq!(face.units_per_em(), em, "{name}");
        assert_eq!(face.units_per_em(), face.face().units_per_em(), "{name}");
        assert_eq!(
            face.is_variable(),
            face.face()
                .raw_face()
                .table(Tag::from_bytes(b"fvar"))
                .is_some(),
            "{name}"
        );
    }
}

/// `data`, a TrueType face, with an `fvar` table added: one `wght`
/// axis from 100 to 900 and no named instance. The face is otherwise
/// the static one, which is enough for a question that reads whether
/// the table is there.
fn with_fvar(data: &[u8]) -> Vec<u8> {
    let read_u16 = |at: usize| u16::from_be_bytes([data[at], data[at + 1]]);
    let read_u32 =
        |at: usize| u32::from_be_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
    let tables = usize::from(read_u16(4));
    let mut records: Vec<([u8; 4], u32, u32, u32)> = (0..tables)
        .map(|i| {
            let at = 12 + 16 * i;
            let tag = [data[at], data[at + 1], data[at + 2], data[at + 3]];
            (tag, read_u32(at + 4), read_u32(at + 8), read_u32(at + 12))
        })
        .collect();
    // Every table moves down by the one record the directory gains.
    for record in &mut records {
        record.2 += 16;
    }
    let mut fvar = Vec::new();
    for field in [1u16, 0, 16, 2, 1, 20, 0, 8] {
        fvar.extend_from_slice(&field.to_be_bytes());
    }
    fvar.extend_from_slice(b"wght");
    for fixed in [100u32 << 16, 400 << 16, 900 << 16] {
        fvar.extend_from_slice(&fixed.to_be_bytes());
    }
    fvar.extend_from_slice(&[0, 0, 1, 0]);
    let mut body = data[12 + 16 * tables..].to_vec();
    while !body.len().is_multiple_of(4) {
        body.push(0);
    }
    let fvar_at = u32::try_from(12 + 16 * (tables + 1) + body.len()).unwrap();
    let fvar_len = u32::try_from(fvar.len()).unwrap();
    records.push((*b"fvar", 0, fvar_at, fvar_len));
    records.sort_by_key(|record| record.0);
    let mut out = data[..4].to_vec();
    let count = u16::try_from(tables + 1).unwrap();
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(&data[6..12]);
    for (tag, sum, offset, length) in records {
        out.extend_from_slice(&tag);
        out.extend_from_slice(&sum.to_be_bytes());
        out.extend_from_slice(&offset.to_be_bytes());
        out.extend_from_slice(&length.to_be_bytes());
    }
    out.extend_from_slice(&body);
    out.extend_from_slice(&fvar);
    out
}

/// Whether a face is variable is read when it is made and answered
/// from there: what the parsed face says, on a face with an `fvar`
/// table as on one without.
#[test]
fn a_face_answers_whether_it_is_variable_as_parsed() {
    let data = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf");
    let variable = FontFace::from_bytes(with_fvar(&data), 0).expect("the face parses");
    let fvar = Tag::from_bytes(b"fvar");
    assert!(
        variable.face().raw_face().table(fvar).is_some(),
        "the parsed face carries the table"
    );
    assert!(
        variable.is_variable(),
        "a face with an fvar table is variable"
    );
    let fixed = FontFace::from_bytes(data, 0).expect("the face parses");
    assert!(!fixed.is_variable(), "a face without one is not");
}

#[test]
fn is_variable_false_for_static_font() {
    let data = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf");
    let face = FontFace::from_bytes(data, 0).unwrap();
    assert!(!face.is_variable(), "DejaVuSans is a static font");
}

#[test]
fn face_applies_stored_variations() {
    let data = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf");
    let mut ff = FontFace::from_bytes(data, 0).unwrap();
    // set_variation on a non-variable face is a no-op in ttf-parser
    // but must not panic or corrupt the face.
    ff.set_variation(Tag::from_bytes(b"wght"), 700.0);
    let _face = ff.face(); // must not panic
}

// T10 (IP-1): kern_pair_adjustment API surface
#[test]
fn kern_pair_adjustment_av_is_negative_in_dejavu() {
    // DejaVuSans has a kern table - A-V should be a negative kern
    // (tighten spacing). The exact value is -131 font units (verified
    // empirically), but the test only asserts it is non-zero and negative
    // so it stays valid if the font is regenerated.
    let data = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf");
    let face = FontFace::from_bytes(data, 0).unwrap();
    let a = face.glyph_index('A');
    let v = face.glyph_index('V');
    if let (Some(ga), Some(gv)) = (a, v) {
        let adj = face.kern_pair_adjustment(ga, gv);
        assert!(adj < 0, "A-V kern should be negative (tighten), got {adj}");
    }
}

#[test]
fn kern_pair_adjustment_returns_zero_for_unknown_pair() {
    // Two glyphs that are unlikely to have a kern pair.
    let data = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/DejaVuSans.ttf"
    ))
    .expect("DejaVuSans.ttf");
    let face = FontFace::from_bytes(data, 0).unwrap();
    // GlyphId 0 is the .notdef glyph - it should have no kern pair.
    let adj = face.kern_pair_adjustment(GlyphId(0), GlyphId(0));
    assert_eq!(adj, 0, ".notdef/.notdef pair should have no kern");
}
