use std::fs;
use std::path::PathBuf;

use super::*;
use crate::installed::InstalledFonts;
use crate::test_fonts;

const BOLD: FontStyle = FontStyle {
    bold: true,
    italic: false,
};

/// A folder of its own for one test, emptied first and removed after.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("typeslides-hosted-{}-{name}", std::process::id()));
        // A folder left by an earlier run of this test holds nothing this one reads.
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the test folder is made");
        Self(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn bytes(fixture: &str) -> Arc<Vec<u8>> {
    Arc::new(test_fonts::read(fixture).expect("the fixture reads"))
}

/// The entries of every face of `fixtures`, in the order given, each file named by its
/// fixture name.
fn entries(fixtures: &[&str]) -> Vec<HostedFace> {
    fixtures
        .iter()
        .flat_map(|fixture| {
            HostedFace::from_font_bytes(&bytes(fixture), *fixture).expect("the fixture parses")
        })
        .collect()
}

/// Hosted faces over `fixtures` with every file already supplied.
fn supplied(fixtures: &[&str]) -> HostedFonts {
    let hosted = HostedFonts::new(entries(fixtures));
    for fixture in fixtures {
        hosted.supply(*fixture, bytes(fixture));
    }
    hosted
}

#[test]
fn a_face_answers_nothing_until_its_file_arrives_and_is_pending_meanwhile() {
    let hosted = HostedFonts::new(entries(&["TypecoreTest-Regular.ttf"]));
    let index = hosted.index();
    assert!(index.face("Typecore Test").is_none());
    assert_eq!(hosted.pending(), vec!["TypecoreTest-Regular.ttf"]);
    match index.lookup("Typecore Test") {
        HostedLookup::Waiting(waiting) => {
            assert_eq!(waiting.file, "TypecoreTest-Regular.ttf");
            assert_eq!(waiting.group, HOSTED_GROUP);
        }
        other => panic!("expected a waiting face, got {other:?}"),
    }
    assert!(!hosted.has_arrived("TypecoreTest-Regular.ttf"));
    let before = hosted.generation();
    hosted.supply(
        "TypecoreTest-Regular.ttf",
        bytes("TypecoreTest-Regular.ttf"),
    );
    assert!(hosted.generation() > before);
    assert!(hosted.has_arrived("TypecoreTest-Regular.ttf"));
    // The reading taken before the arrival answers the face now.
    let face = index.face("Typecore Test").expect("the face arrived");
    assert_eq!(face.family_name().as_deref(), Some("Typecore Test"));
    assert!(hosted.pending().is_empty());
    // The same face every time.
    assert!(Arc::ptr_eq(
        &face,
        &index.face("Typecore Test").expect("held")
    ));
}

#[test]
fn a_family_the_index_lacks_answers_nothing_and_asks_for_no_file() {
    let hosted = supplied(&["TypecoreTest-Regular.ttf"]);
    let index = hosted.index();
    assert!(matches!(
        index.lookup("Nonesuch Display"),
        HostedLookup::Absent
    ));
    assert!(index.styled_face("Nonesuch Display", BOLD).is_none());
    assert!(hosted.pending().is_empty());
}

#[test]
fn a_name_spelled_with_other_case_or_spacing_finds_the_same_face() {
    let hosted = supplied(&["TypecoreTest-Regular.ttf"]);
    let index = hosted.index();
    let face = index.face("Typecore Test").expect("the family");
    for spelling in [
        "typecore test",
        "TypecoreTest",
        "typecore-test",
        "Typecore_Test",
        "TYPECORE  TEST",
    ] {
        let other = index.face(spelling).expect(spelling);
        assert!(Arc::ptr_eq(&face, &other), "{spelling}");
    }
    // An entry a host spelled by hand is normalized the same way.
    let by_hand = HostedFonts::new(vec![HostedFace::new(
        ["Typecore  Test"],
        false,
        false,
        "TypecoreTest-Regular.ttf",
        0,
    )]);
    by_hand.supply(
        "TypecoreTest-Regular.ttf",
        bytes("TypecoreTest-Regular.ttf"),
    );
    assert!(by_hand.index().face("typecore-test").is_some());
}

#[test]
fn the_bold_slot_is_the_bold_face_and_a_family_without_one_answers_none() {
    let hosted = supplied(&[
        "TypecoreTest-PairBold.otf",
        "TypecoreTest-PairRegular.otf",
        "TypecoreTest-Regular.ttf",
    ]);
    let index = hosted.index();
    let regular = index.face("Typecore Test Pair").expect("regular");
    let bold = index.styled_face("Typecore Test Pair", BOLD).expect("bold");
    assert!(regular.weight() < 600, "{}", regular.weight());
    assert!(bold.weight() >= 600, "{}", bold.weight());
    // A style the index holds no face for: the regular face is drawn in it.
    assert!(index.styled_face("Typecore Test", BOLD).is_none());
    let plain = FontStyle::default();
    assert!(index.styled_face("Typecore Test Pair", plain).is_none());
}

/// `TypecoreTest.ttc` holds Regular (400), Bold (700), Light (300) and Black (900), every
/// one of them registered under `Typecore Test`.
#[test]
fn an_entry_of_a_collection_selects_its_own_face() {
    let collection = bytes("TypecoreTest.ttc");
    let entries = HostedFace::from_font_bytes(&collection, "TypecoreTest.ttc")
        .expect("the collection parses");
    assert_eq!(
        entries
            .iter()
            .map(|e| (e.face_index(), e.weight()))
            .collect::<Vec<_>>(),
        vec![(0, 400), (1, 700), (2, 300), (3, 900)]
    );
    let hosted = HostedFonts::new(entries);
    hosted.supply("TypecoreTest.ttc", collection);
    let index = hosted.index();
    // The regular slot is the weight nearest 400 and the bold slot the weight nearest 700.
    let at = |face: Option<Arc<FontFace>>| face.expect("a face answers").face_index();
    assert_eq!(at(index.face("Typecore Test")), 0);
    assert_eq!(at(index.styled_face("Typecore Test", BOLD)), 1);
    // A suffixed name is its own face's.
    assert_eq!(at(index.face("Typecore Test Light")), 2);
    assert_eq!(at(index.face("Typecore Test Black")), 3);
    assert_eq!(at(index.styled_face("Typecore Test Black", BOLD)), 3);
    // One file, read once: the faces share its bytes.
    assert!(hosted.pending().is_empty());
}

#[test]
fn a_file_that_does_not_parse_answers_nothing_and_is_reported() {
    let hosted = HostedFonts::new(vec![HostedFace::new(
        ["Broken"],
        false,
        false,
        "broken.ttf",
        0,
    )]);
    hosted.supply("broken.ttf", Arc::new(b"not a font".to_vec()));
    assert!(hosted.index().face("Broken").is_none());
    assert!(hosted.pending().is_empty());
    assert_eq!(hosted.failures().len(), 1, "{:?}", hosted.failures());
}

#[test]
fn a_file_given_up_answers_as_absent_and_counts_as_an_arrival() {
    let hosted = HostedFonts::new(entries(&["TypecoreTest-Regular.ttf"]));
    assert!(hosted.index().face("Typecore Test").is_none());
    let before = hosted.generation();
    hosted.fail("TypecoreTest-Regular.ttf", "404");
    assert!(hosted.generation() > before);
    assert!(hosted.has_arrived("TypecoreTest-Regular.ttf"));
    assert!(hosted.pending().is_empty());
    assert!(matches!(
        hosted.index().lookup("Typecore Test"),
        HostedLookup::Absent
    ));
    assert!(hosted.failures()[0].contains("404"));
}

#[test]
fn a_new_index_keeps_what_was_supplied_and_names_exactly_the_families_that_changed() {
    let hosted = supplied(&["TypecoreTest-Regular.ttf"]);
    let old = hosted.index();
    assert!(old.face("Typecore Test").is_some());
    // The same faces again: no new index.
    assert!(!hosted.set_faces(entries(&["TypecoreTest-Regular.ttf"])));
    assert!(Arc::ptr_eq(&old, &hosted.index()));

    assert!(hosted.set_faces(entries(&[
        "TypecoreTest-PairRegular.otf",
        "TypecoreTest-Regular.ttf",
    ])));
    let new = hosted.index();
    assert_eq!(new.generation(), old.generation() + 1);
    assert_eq!(
        old.changed_families(&new),
        BTreeSet::from([
            "typecoretestpair".to_owned(),
            "typecoretestpairregular".to_owned()
        ])
    );
    assert_eq!(new.changed_families(&old), old.changed_families(&new));
    // The file supplied before answers without being fetched again.
    assert!(new.face("Typecore Test").is_some());
    // The new family waits for its file; a later index that drops it no longer asks for it.
    assert!(new.face("Typecore Test Pair").is_none());
    assert_eq!(hosted.pending(), vec!["TypecoreTest-PairRegular.otf"]);
    assert!(hosted.set_faces(entries(&["TypecoreTest-Regular.ttf"])));
    assert!(hosted.pending().is_empty());
}

#[test]
fn a_face_added_in_another_weight_changes_only_the_slot_it_takes() {
    let before = HostedFonts::new(entries(&["TypecoreTest-PairRegular.otf"])).index();
    let after = HostedFonts::new(entries(&[
        "TypecoreTest-PairBold.otf",
        "TypecoreTest-PairRegular.otf",
    ]))
    .index();
    // The bold face answers the family's bold slot and its own suffixed name.
    assert_eq!(
        before.changed_families(&after),
        BTreeSet::from([
            "typecoretestpair".to_owned(),
            "typecoretestpairbold".to_owned()
        ])
    );
    let same = HostedFonts::new(entries(&["TypecoreTest-PairRegular.otf"])).index();
    assert!(before.changed_families(&same).is_empty());
    assert_eq!(before.listing_digest(), same.listing_digest());
    assert_ne!(before.listing_digest(), after.listing_digest());
}

/// The families a deck of this kind names, spelled as a deck spells them.
const FAMILIES: [&str; 16] = [
    "Calibri",
    "calibri light",
    "Malgun Gothic",
    "Malgun Gothic Semilight",
    "Microsoft YaHei",
    "Microsoft YaHei Light",
    "Yu Gothic",
    "Arial",
    "Typecore Test",
    "Typecore Test SemiBold",
    "Typecore Test Pair",
    "Typecore Test Localized",
    "typecore-test-pair",
    "Nonesuch Display",
    "Microsoft JhengHei",
    "Microsoft JhengHei Light",
];

/// The fixture files a machine of these families holds, in the order its folder lists them.
const MACHINE: [&str; 24] = [
    "TypecoreTest-Localized.ttf",
    "TypecoreTest-LocalizedSemilight.ttf",
    "TypecoreTest-PairBold.otf",
    "TypecoreTest-PairRegular.otf",
    "TypecoreTest-Regular.ttf",
    "TypecoreTest-SemiBold.ttf",
    "TypecoreTest-Shape-Arial-Regular.ttf",
    "TypecoreTest-Shape-Calibri-Bold.ttf",
    "TypecoreTest-Shape-Calibri-Light.ttf",
    "TypecoreTest-Shape-Calibri-LightItalic.ttf",
    "TypecoreTest-Shape-Calibri-Regular.ttf",
    "TypecoreTest-Shape-MalgunGothic-Bold.ttf",
    "TypecoreTest-Shape-MalgunGothic-Regular.ttf",
    "TypecoreTest-Shape-MalgunGothic-Semilight.ttf",
    "TypecoreTest-Shape-MicrosoftJhengHei-Bold.ttf",
    "TypecoreTest-Shape-MicrosoftJhengHei-Light.ttf",
    "TypecoreTest-Shape-MicrosoftJhengHei-Regular.ttf",
    "TypecoreTest-Shape-MicrosoftYaHei-Bold.ttf",
    "TypecoreTest-Shape-MicrosoftYaHei-Light.ttf",
    "TypecoreTest-Shape-MicrosoftYaHei-Regular.ttf",
    "TypecoreTest-Shape-YuGothic-Bold.ttf",
    "TypecoreTest-Shape-YuGothic-Light.ttf",
    "TypecoreTest-Shape-YuGothic-Regular.ttf",
    "TypecoreTest.ttc",
];

/// The faces the installed index and the hosted index built from the same files answer for
/// every family and style are the same faces: one file, one place in it, one weight.
#[test]
fn hosted_faces_answer_every_family_as_the_installed_faces_of_the_same_files() {
    let folder = Folder::new("differential");
    for file in MACHINE {
        fs::write(folder.0.join(file), &*bytes(file)).expect("the face is copied");
    }
    let installed = InstalledFonts::in_directories(vec![folder.0.clone()]).index();
    let hosted = supplied(&MACHINE);
    let hosted = hosted.index();
    for family in FAMILIES {
        for style in [
            FontStyle::default(),
            BOLD,
            FontStyle {
                bold: false,
                italic: true,
            },
        ] {
            let (native, host) = (
                installed.styled_face(family, style),
                hosted.styled_face(family, style),
            );
            assert_eq!(native.is_some(), host.is_some(), "{family} {style:?}");
            if let (Some(a), Some(b)) = (native, host) {
                assert_same_face(family, &a, &b);
            }
        }
        let (native, host) = (installed.face(family), hosted.face(family));
        assert_eq!(native.is_some(), host.is_some(), "{family}");
        if let (Some(a), Some(b)) = (native, host) {
            assert_same_face(family, &a, &b);
        }
    }
    assert!(
        FAMILIES
            .iter()
            .filter(|family| hosted.face(family).is_some())
            .count()
            >= 12
    );
}

fn assert_same_face(family: &str, installed: &FontFace, hosted: &FontFace) {
    assert_eq!(installed.face_index(), hosted.face_index(), "{family}");
    assert_eq!(installed.weight(), hosted.weight(), "{family}");
    assert_eq!(installed.family_name(), hosted.family_name(), "{family}");
    assert_eq!(installed.draws_italic(), hosted.draws_italic(), "{family}");
    assert_eq!(installed.data(), hosted.data(), "{family}");
}

/// The last-resort faces come from the hosted faces that arrived, in the order asked.
#[test]
fn the_last_resort_faces_are_the_hosted_faces_of_those_families_that_arrived() {
    let hosted = HostedFonts::new(entries(&[
        "TypecoreTest-PairRegular.otf",
        "TypecoreTest-Regular.ttf",
    ]));
    hosted.supply(
        "TypecoreTest-Regular.ttf",
        bytes("TypecoreTest-Regular.ttf"),
    );
    let faces = hosted.last_resort_faces(&["Typecore Test Pair", "Typecore Test"]);
    assert_eq!(faces.len(), 1);
    assert_eq!(faces[0].family_name().as_deref(), Some("Typecore Test"));
    assert_eq!(hosted.pending(), vec!["TypecoreTest-PairRegular.otf"]);
}
