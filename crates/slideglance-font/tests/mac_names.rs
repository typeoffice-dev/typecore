//! T11 of plan 14: a name record written for the Macintosh platform is
//! read, at the font crate's reading points.
//!
//! `SlideglanceTest-MacNames.ttc` names its Regular, Bold and Black
//! faces through Macintosh Roman records alone and its Light face
//! through both platforms, which is the shape of Apple's bundled
//! collections. A reader that decodes only Unicode records meets one
//! face of the four.

use slideglance_font::{FontFace, all_face_family_names, family_of};

fn fixture() -> Vec<u8> {
    std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts/SlideglanceTest-MacNames.ttc"
    ))
    .expect("the Mac-names fixture")
}

/// `FontFace::family_name` and `FontFace::all_family_names` read the
/// Regular face, whose records are Macintosh only.
#[test]
fn the_face_readers_name_a_face_written_in_mac_roman_alone() {
    let bytes = fixture();
    let regular = FontFace::from_bytes(bytes.clone(), 0).expect("face 0 parses");
    assert_eq!(regular.weight(), 400, "face 0 is the Regular face");
    assert_eq!(
        regular.family_name().as_deref(),
        Some("Slideglance Test"),
        "the family name comes from a Macintosh record"
    );
    let names = regular.all_family_names();
    for expected in ["Slideglance Test", "Slideglance Test Regular"] {
        assert!(
            names.iter().any(|n| n == expected),
            "`{expected}` is among the aliases read: {names:?}"
        );
    }
}

/// `all_face_family_names` walks every face of the collection and
/// reads the three Macintosh-only faces as well as the one carrying
/// both platforms.
#[test]
fn the_collection_walk_reads_every_face_of_a_mac_named_collection() {
    let names = all_face_family_names(&fixture());
    for expected in [
        "Slideglance Test",
        "Slideglance Test Regular",
        "Slideglance Test Bold",
        "Slideglance Test Light",
        "Slideglance Test Black",
    ] {
        assert!(
            names.iter().any(|n| n == expected),
            "`{expected}` is among the collection's aliases: {names:?}"
        );
    }
}

/// The metric-match catalogue's family read, `family_of`, which the
/// host scan behind the `metric-match` feature catalogues a face
/// under, reads the Bold face, whose records are Macintosh only.
#[test]
fn the_metric_catalogue_family_read_takes_a_mac_roman_record() {
    let bytes = fixture();
    let bold = ttf_parser::Face::parse(&bytes, 1).expect("face 1 parses");
    assert_eq!(bold.weight().to_number(), 700, "face 1 is the Bold face");
    assert_eq!(family_of(&bold).as_deref(), Some("Slideglance Test"));
}
