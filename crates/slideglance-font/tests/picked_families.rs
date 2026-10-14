//! The family names a person picks a face by: a file's own
//! ([`display_family_names`]) and those of every face a machine has
//! ([`SystemFontIndex::families`]).

use std::path::PathBuf;

use slideglance_font::{display_family_names, face_fs_types, face_is_symbol, file_family_names};

fn fixtures() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../testing/fixtures/fonts"
    ))
}

fn read(name: &str) -> Vec<u8> {
    std::fs::read(fixtures().join(name)).expect("font fixture")
}

#[test]
fn a_weight_file_answers_its_typographic_family_not_the_legacy_one() {
    // `name` id 1 of this file is `Slideglance Test SemiBold`; a person
    // picks the family, which id 16 names.
    assert_eq!(
        display_family_names(&read("SlideglanceTest-SemiBold.ttf")),
        vec!["Slideglance Test".to_owned()]
    );
}

#[test]
fn a_collection_answers_each_family_once_and_a_face_with_no_id_16_its_id_1() {
    assert_eq!(
        display_family_names(&read("SlideglanceTest.ttc")),
        vec!["Slideglance Test".to_owned()]
    );
    assert_eq!(
        display_family_names(&read("SlideglanceTest-FallbackC.otf")),
        vec!["Slideglance Test Fallback C".to_owned()]
    );
}

#[test]
fn bytes_that_are_no_font_answer_nothing() {
    assert!(display_family_names(b"not a font").is_empty());
    assert!(face_fs_types(b"not a font").is_empty());
}

#[test]
fn each_face_of_a_file_answers_its_licence_bits() {
    // Preview-and-print (4) on every face of the test family, installable
    // (0) on the fallback faces.
    assert_eq!(face_fs_types(&read("SlideglanceTest-Regular.ttf")), vec![4]);
    assert_eq!(
        face_fs_types(&read("SlideglanceTest.ttc")),
        vec![4, 4, 4, 4]
    );
    assert_eq!(
        face_fs_types(&read("SlideglanceTest-FallbackC.otf")),
        vec![0]
    );
}

/// The localized fixture's family names: Korean, Japanese, Simplified
/// Chinese and Traditional Chinese, every script treated alike (CJK
/// equality).
const LOCALIZED: [&str; 4] = [
    "슬라이드글랜스 시험체",
    "スライドグランス試験体",
    "幻灯片测试体",
    "投影片測試體",
];

#[test]
fn a_family_carries_its_names_in_every_cjk_language() {
    let families = file_family_names(&read("SlideglanceTest-Localized.ttf"));
    assert_eq!(families.len(), 1);
    let family = &families[0];
    assert_eq!(family.name, "Slideglance Test Localized");
    for name in LOCALIZED {
        assert!(family.aliases.iter().any(|alias| alias == name), "{name}");
        assert!(family.answers_to(name), "{name}");
    }
    assert!(!family.aliases.contains(&family.name));
    assert!(!family.symbol);
}

#[test]
fn a_legacy_name_is_an_alias_of_the_typographic_family() {
    let families = file_family_names(&read("SlideglanceTest-SemiBold.ttf"));
    assert_eq!(families.len(), 1);
    assert_eq!(families[0].name, "Slideglance Test");
    assert_eq!(
        families[0].aliases,
        vec!["Slideglance Test SemiBold".to_owned()]
    );
}

#[test]
fn a_symbol_face_is_told_by_its_code_page_and_cmap_not_its_name() {
    let symbol = read("SlideglanceTest-Symbol.ttf");
    assert!(face_is_symbol(&symbol));
    assert!(file_family_names(&symbol)[0].symbol);
    assert!(!face_is_symbol(&read("SlideglanceTest-Regular.ttf")));
    assert!(!face_is_symbol(b"not a font"));
}
