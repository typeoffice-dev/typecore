use super::*;
use ttf_parser::cmap::{Subtable12, Subtable13};

/// A format 12 or 13 subtable of `groups`, as its bytes.
fn segmented(format: u16, groups: &[(u32, u32, u32)]) -> Vec<u8> {
    let mut data = format.to_be_bytes().to_vec();
    data.extend([0, 0]);
    data.extend((16 + 12 * groups.len() as u32).to_be_bytes());
    data.extend(0_u32.to_be_bytes());
    data.extend((groups.len() as u32).to_be_bytes());
    for (start, end, glyph) in groups {
        data.extend(start.to_be_bytes());
        data.extend(end.to_be_bytes());
        data.extend(glyph.to_be_bytes());
    }
    data
}

/// A cmap group stating every code point to `u32::MAX`, and groups
/// overlapping it, are walked as the U+10FFFF code points Unicode
/// has, each once, not as four billion; a third group past the first
/// two is walked as stated.
#[test]
fn a_cmap_walk_stops_at_unicode_and_visits_each_code_point_once() {
    let groups = [(0, u32::MAX, 1), (10, 20, 1), (5, 7, 1)];
    let mut count = 0_u64;
    Subtable12::parse(&segmented(12, &groups))
        .expect("parses")
        .codepoints(|_| count += 1);
    assert_eq!(count, 0x11_0000);
    let mut count = 0_u64;
    Subtable13::parse(&segmented(13, &groups))
        .expect("parses")
        .codepoints(|_| count += 1);
    assert_eq!(count, 0x11_0000);
    let mut codes = Vec::new();
    Subtable12::parse(&segmented(12, &[(5, 7, 1), (6, 9, 1), (20, 21, 1)]))
        .expect("parses")
        .codepoints(|c| codes.push(c));
    assert_eq!(codes, [5, 6, 7, 8, 9, 20, 21]);
}

/// The bundled face's bytes.
fn face_bytes() -> Vec<u8> {
    STIX_TWO_MATH.to_vec()
}

#[test]
fn the_bundled_face_parses_and_probes() {
    assert!(
        MathFace::probe(STIX_TWO_MATH, 0),
        "the bundled face carries a MATH table"
    );
    let face = MathFace::new(STIX_TWO_MATH, 0).expect("the bundled face parses");
    assert!((face.units_per_em() - 1000.0).abs() < f64::EPSILON);
}

#[test]
fn the_bundled_face_is_stix_two_math() {
    let source = MathFontSource::bundled();
    assert_eq!(source.family, BUNDLED_FAMILY);
    assert_eq!(family_of(&source.data, 0).as_deref(), Some(BUNDLED_FAMILY));
    // Built once: two calls share the buffer.
    assert!(Arc::ptr_eq(&source.data, &MathFontSource::bundled().data));
}

#[test]
fn a_face_without_a_math_table_is_refused() {
    // A file that is not a font at all, and one that is a font with
    // no MATH table, are both refused rather than typeset with.
    assert!(!MathFace::probe(b"not a font", 0));
    assert!(MathFace::new(b"not a font", 0).is_err());
    assert!(MathFontSource::probe(Arc::new(b"not a font".to_vec()), 0).is_none());
}

#[test]
fn a_source_names_its_family_and_is_chosen_by_it() {
    let bytes = face_bytes();
    let source = MathFontSource::probe(Arc::new(bytes), 0).expect("a MATH face");
    assert!(!source.family.is_empty(), "the face names a family");
    let chosen = choose_math_font(std::slice::from_ref(&source)).expect("one candidate is chosen");
    assert_eq!(chosen, source);
    assert!(choose_math_font(&[]).is_none());
}

#[test]
fn a_preferred_family_is_chosen_over_an_earlier_candidate() {
    let bytes = face_bytes();
    let data = Arc::new(bytes);
    let real = MathFontSource::probe(Arc::clone(&data), 0).expect("a MATH face");
    // A candidate listed first under a family nobody prefers loses
    // to a preferred family listed after it.
    let other = MathFontSource {
        data: Arc::clone(&data),
        index: 0,
        family: "Some Other Math".to_owned(),
    };
    let preferred = MathFontSource {
        family: PREFERRED_FAMILIES[3].to_owned(),
        ..real.clone()
    };
    let chosen = choose_math_font(&[other.clone(), preferred.clone()]).expect("chosen");
    assert_eq!(chosen.family, PREFERRED_FAMILIES[3]);
    // With no preferred family among them, the first stands.
    assert_eq!(choose_math_font(std::slice::from_ref(&other)), Some(other));
}

#[test]
fn a_glyph_outlines_to_the_same_bytes_twice() {
    let bytes = face_bytes();
    let face = MathFace::new(&bytes, 0).expect("the test face parses");
    let glyph = face
        .outlines
        .glyph_index('x')
        .expect("the face covers the Latin alphabet");
    let first = face.outline(glyph.0).expect("x has an outline");
    let second = face.outline(glyph.0).expect("x has an outline");
    assert_eq!(first, second);
    assert!(first.starts_with('M'), "{first}");
}
