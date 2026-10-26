//! The embedded font parts the writer makes: what a subset holds, which licences refuse a
//! face, and that the reader reads back what was written.

mod common;

use std::collections::BTreeSet;

use slideglance_font::embedded::{embedded_face_bytes, is_embedded_open_type};
use slideglance_font::embedding::{
    EmbedRefusal, Permission, REQUIRED_CHARACTERS, WholeReason, embed_face, font_attributes,
    licence,
};
use ttf_parser::{Face, GlyphId, Tag};

const PART: &str = "ppt/fonts/font1.fntdata";

/// `face` with its OS/2 `fsType` set to `fs_type` (the checksums are left stale, which no
/// reader of the part checks).
fn with_fs_type(face: &[u8], fs_type: u16) -> Vec<u8> {
    let mut out = face.to_vec();
    let count = usize::from(u16::from_be_bytes([face[4], face[5]]));
    for i in 0..count {
        let record = &face[12 + 16 * i..28 + 16 * i];
        if &record[..4] == b"OS/2" {
            let at = u32::from_be_bytes(record[8..12].try_into().unwrap()) as usize + 8;
            out[at..at + 2].copy_from_slice(&fs_type.to_be_bytes());
        }
    }
    out
}

fn chars(text: &str) -> BTreeSet<char> {
    text.chars().collect()
}

/// Whether glyph `gid` of `face` draws anything.
fn has_outline(face: &Face<'_>, gid: u16) -> bool {
    face.glyph_bounding_box(GlyphId(gid)).is_some()
}

#[test]
fn a_subset_maps_exactly_the_used_and_required_characters() {
    let source = common::font("DejaVuSans.ttf");
    let used = chars("Žluťoučký kůň ﬁ ∑");
    let part = embed_face(&source, 0, Some(&used)).expect("DejaVu Sans embeds");
    assert!(part.subset);
    let sfnt = embedded_face_bytes(&part.bytes, PART).expect("the part reads back");
    let subset = Face::parse(&sfnt, 0).expect("the subset parses");
    let original = Face::parse(&source, 0).unwrap();

    let mut wanted = used.clone();
    wanted.extend(REQUIRED_CHARACTERS.chars());
    wanted.extend("DejaVu Sans".chars());
    let expected: BTreeSet<char> = wanted
        .iter()
        .copied()
        .filter(|c| original.glyph_index(*c).is_some())
        .collect();
    let mapped: BTreeSet<char> = (0..=0x10FFFFu32)
        .filter_map(char::from_u32)
        .filter(|c| subset.glyph_index(*c).is_some_and(|g| g.0 != 0))
        .collect();
    assert_eq!(mapped, expected);
    // Glyph IDs are kept: every mapped character reaches the glyph it reached before.
    for c in &expected {
        assert_eq!(subset.glyph_index(*c), original.glyph_index(*c), "{c}");
    }
    assert_eq!(subset.number_of_glyphs(), original.number_of_glyphs());
    // The outlines left go: the tables kept whole (post, GPOS, hmtx, kern, name) hold the rest.
    assert!(
        sfnt.len() < source.len() / 3,
        "{} of {}",
        sfnt.len(),
        source.len()
    );
}

#[test]
fn a_subset_keeps_outlines_only_for_reached_glyphs() {
    let source = common::font("DejaVuSans.ttf");
    let original = Face::parse(&source, 0).unwrap();
    // `Ž` is a composite of `Z` and the caron in DejaVu Sans; `f` `i` forms the `fi` ligature.
    let part = embed_face(&source, 0, Some(&chars("Žfi"))).unwrap();
    let sfnt = embedded_face_bytes(&part.bytes, PART).unwrap();
    let subset = Face::parse(&sfnt, 0).unwrap();
    let gid = |c: char| original.glyph_index(c).unwrap().0;
    assert!(has_outline(&subset, gid('Ž')));
    assert!(has_outline(&subset, gid('Z')));
    // The ligature `ﬁ` is no character of the set but a substitution reaches it.
    let fi = gid('ﬁ');
    assert!(has_outline(&subset, fi), "the fi ligature is kept");
    // A character outside the set and the required ones loses its outline.
    let sigma = gid('∑');
    assert!(has_outline(&original, sigma));
    assert!(!has_outline(&subset, sigma));
    assert!(subset.glyph_index('∑').is_none());
}

#[test]
fn a_face_embedded_whole_reads_back_to_its_own_glyphs() {
    let source = common::font("DejaVuSans.ttf");
    let part = embed_face(&source, 0, None).unwrap();
    assert!(!part.subset);
    assert_eq!(part.whole_because, None);
    assert!(is_embedded_open_type(&part.bytes));
    // Version 0x00020002, no compression and no XOR.
    assert_eq!(&part.bytes[8..12], &0x0002_0002u32.to_le_bytes());
    assert_eq!(&part.bytes[12..16], &0u32.to_le_bytes());
    let sfnt = embedded_face_bytes(&part.bytes, PART).unwrap();
    let face = Face::parse(&sfnt, 0).unwrap();
    let original = Face::parse(&source, 0).unwrap();
    for c in ['A', '∑', 'Ж'] {
        let g = original.glyph_index(c).unwrap();
        assert_eq!(face.glyph_index(c), Some(g));
        assert_eq!(face.glyph_bounding_box(g), original.glyph_bounding_box(g));
    }
}

/// PowerPoint 16.114 refuses a face whose fsType sets a bit of 0x00FE and neither 0x0008 nor
/// 0x0004, and masks the subsetting and bitmap flags out of that test (fsType 2, 0x0108 and
/// 0x0208 measured on the `SG Embed` faces, `testing/powerpoint-probes/embedded-fonts`).
#[test]
fn only_a_restricted_licence_refuses_the_face() {
    let source = common::font("DejaVuSans.ttf");
    for fs_type in [0x0002, 0x0010, 0x0102, 0x0202] {
        let face = with_fs_type(&source, fs_type);
        assert!(
            matches!(embed_face(&face, 0, None), Err(EmbedRefusal::Licence(_))),
            "fsType {fs_type:#06x}"
        );
    }
    for fs_type in [0x0000, 0x0004, 0x0006, 0x0008, 0x000C, 0x0200, 0x0208] {
        let face = with_fs_type(&source, fs_type);
        assert!(embed_face(&face, 0, None).is_ok(), "fsType {fs_type:#06x}");
    }
    assert_eq!(
        licence(&with_fs_type(&source, 0x0006), 0).map(|l| l.permission),
        Some(Permission::PreviewPrint)
    );
}

/// The tables of the sfnt `face`, with `extra` added, written again.
fn with_table(face: &[u8], tag: &[u8; 4], extra: &[u8]) -> Vec<u8> {
    let count = usize::from(u16::from_be_bytes([face[4], face[5]]));
    let mut tables: Vec<([u8; 4], Vec<u8>)> = (0..count)
        .map(|i| {
            let r = &face[12 + 16 * i..28 + 16 * i];
            let at = u32::from_be_bytes(r[8..12].try_into().unwrap()) as usize;
            let len = u32::from_be_bytes(r[12..16].try_into().unwrap()) as usize;
            (r[..4].try_into().unwrap(), face[at..at + len].to_vec())
        })
        .collect();
    tables.push((*tag, extra.to_vec()));
    tables.sort();
    let mut out = face[..4].to_vec();
    out.extend_from_slice(&(tables.len() as u16).to_be_bytes());
    out.extend_from_slice(&[0; 6]);
    let mut offset = 12 + 16 * tables.len();
    for (tag, data) in &tables {
        out.extend_from_slice(tag);
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&(offset as u32).to_be_bytes());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        offset += data.len().div_ceil(4) * 4;
    }
    for (_, data) in &tables {
        out.extend_from_slice(data);
        out.resize(out.len().div_ceil(4) * 4, 0);
    }
    out
}

/// PowerPoint 16.114 left Futura and Apple Chancery out for their `morx` tables
/// (`testing/powerpoint-probes/embedded-fonts`).
#[test]
fn a_face_with_apple_layout_tables_is_refused() {
    let source = common::font("DejaVuSans.ttf");
    for tag in [b"morx", b"mort"] {
        let face = with_table(&source, tag, &[0, 2, 0, 0]);
        assert_eq!(embed_face(&face, 0, None), Err(EmbedRefusal::AppleLayout));
    }
    // An empty table is no layout.
    assert!(embed_face(&with_table(&source, b"morx", &[]), 0, None).is_ok());
}

/// PowerPoint 16.114 left PT Sans out: its character map holds only a Unicode-platform
/// record and a Macintosh format 6 one (`testing/powerpoint-probes/embedded-fonts`).
#[test]
fn a_face_with_no_windows_character_map_is_refused() {
    let mut face = common::font("DejaVuSans.ttf");
    let start = {
        let parsed = Face::parse(&face, 0).unwrap();
        let cmap = parsed.raw_face().table(Tag::from_bytes(b"cmap")).unwrap();
        cmap.as_ptr() as usize - face.as_ptr() as usize
    };
    let records = usize::from(u16::from_be_bytes([face[start + 2], face[start + 3]]));
    for i in 0..records {
        let at = start + 4 + 8 * i;
        // Every record moves to the Unicode platform, which PowerPoint does not count.
        face[at..at + 2].copy_from_slice(&0u16.to_be_bytes());
        face[at + 2..at + 4].copy_from_slice(&3u16.to_be_bytes());
    }
    assert_eq!(embed_face(&face, 0, None), Err(EmbedRefusal::NoWindowsMap));
}

#[test]
fn a_face_forbidding_subsets_is_embedded_whole() {
    let face = with_fs_type(&common::font("DejaVuSans.ttf"), 0x0108);
    let part = embed_face(&face, 0, Some(&chars("abc"))).unwrap();
    assert!(!part.subset);
    assert_eq!(part.whole_because, Some(WholeReason::NoSubsetting));
    let sfnt = embedded_face_bytes(&part.bytes, PART).unwrap();
    assert!(Face::parse(&sfnt, 0).unwrap().glyph_index('∑').is_some());
}

#[test]
fn a_cff_face_is_embedded_whole() {
    let source = common::font("SlideglanceTest-FallbackC.otf");
    let part = embed_face(&source, 0, Some(&chars("abc"))).unwrap();
    assert_eq!(part.whole_because, Some(WholeReason::Cff));
    let sfnt = embedded_face_bytes(&part.bytes, PART).unwrap();
    assert_eq!(&sfnt[..4], b"OTTO");
}

#[test]
fn a_collection_member_is_embedded_alone() {
    let source = common::font("SlideglanceTest-MacNames.ttc");
    let count = ttf_parser::fonts_in_collection(&source).unwrap();
    assert!(count >= 2);
    for index in 0..count {
        let part = embed_face(&source, index, None).unwrap();
        let sfnt = embedded_face_bytes(&part.bytes, PART).unwrap();
        assert_ne!(&sfnt[..4], b"ttcf");
        let face = Face::parse(&sfnt, 0).unwrap();
        let member = Face::parse(&source, index).unwrap();
        assert_eq!(face.number_of_glyphs(), member.number_of_glyphs());
    }
    assert_eq!(
        embed_face(&source, count, None),
        Err(EmbedRefusal::Malformed)
    );
}

#[test]
fn the_list_entry_states_the_panose_pitch_and_character_set() {
    let source = common::font("DejaVuSans.ttf");
    let attributes = font_attributes(&source, 0).expect("DejaVu Sans parses");
    let face = Face::parse(&source, 0).unwrap();
    let os2 = face.raw_face().table(Tag::from_bytes(b"OS/2")).unwrap();
    let panose: String = os2[32..42].iter().map(|b| format!("{b:02X}")).collect();
    assert_eq!(attributes.panose, panose);
    // A sans text face (PANOSE family 2, serif style 11) of variable pitch, as Verdana's
    // `pitchFamily="34"` in PowerPoint's save.
    assert_eq!(&panose[..4], "020B");
    assert_eq!(attributes.pitch_family, 34);
    assert_eq!(attributes.charset, 0);
}
