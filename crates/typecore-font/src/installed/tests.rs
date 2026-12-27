use std::path::PathBuf;

use super::*;

/// A folder of its own for one test, emptied first.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "typeslides-installed-{}-{name}",
            std::process::id()
        ));
        // A folder left by an earlier run of this test holds nothing this one reads.
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("nested")).expect("the test folder is made");
        Self(dir)
    }

    /// Copies fixture `fixture` into the folder as `name`.
    fn put(&self, fixture: &str, name: &str) -> PathBuf {
        let bytes = crate::test_fonts::read(fixture).expect("the fixture reads");
        let path = self.0.join(name);
        fs::write(&path, bytes).expect("the fixture is copied");
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_face_in_a_folder_is_found_by_the_name_written_in_its_file() {
    let folder = Folder::new("found");
    folder.put("TypecoreTest-Regular.ttf", "nested/any-file-name.ttf");
    let fonts = InstalledFonts::in_directories(vec![folder.0.clone()]);
    let index = fonts.index();
    assert_eq!(index.files().count(), 1);
    let face = index
        .face("Typecore Test")
        .expect("the family is installed");
    assert_eq!(face.family_name().as_deref(), Some("Typecore Test"));
    // Spelled the way a deck may spell it, as the deck's own faces are found.
    assert!(index.face("typecore-test").is_some());
    // The file name is not a family name.
    assert!(index.face("any-file-name").is_none());
    // Indexing read the header tables only; the file is read for its first glyph.
    assert_eq!(index.held_bytes(), 0);
    assert!(face.glyph_index('A').is_some());
    assert!(index.held_bytes() > 0);
}

#[test]
fn a_family_with_a_bold_file_answers_its_bold_from_it() {
    let folder = Folder::new("bold");
    folder.put("TypecoreTest-PairRegular.otf", "pair-regular.otf");
    folder.put("TypecoreTest-PairBold.otf", "pair-bold.otf");
    let index = InstalledFonts::in_directories(vec![folder.0.clone()]).index();
    let regular = index.face("Typecore Test Pair").expect("regular");
    let bold = index
        .styled_face(
            "Typecore Test Pair",
            FontStyle {
                bold: true,
                italic: false,
            },
        )
        .expect("bold");
    assert!(regular.weight() < 600, "{}", regular.weight());
    assert!(bold.weight() >= 600, "{}", bold.weight());
}

#[test]
fn a_file_that_is_not_a_font_is_refused_with_its_reason() {
    let folder = Folder::new("refused");
    fs::write(folder.0.join("broken.ttf"), b"not a font").expect("written");
    fs::write(folder.0.join("notes.txt"), b"not listed").expect("written");
    let index = InstalledFonts::in_directories(vec![folder.0.clone()]).index();
    assert_eq!(index.files().count(), 0);
    assert_eq!(index.refused().len(), 1, "{:?}", index.refused());
    assert!(index.refused()[0].0.ends_with("broken.ttf"));
}

#[test]
fn a_missing_folder_holds_nothing() {
    let missing = std::env::temp_dir().join("typeslides-installed-no-such-folder");
    let index = InstalledFonts::in_directories(vec![missing]).index();
    assert_eq!(index.files().count(), 0);
    assert!(index.refused().is_empty());
}

#[test]
fn a_refresh_reads_only_a_changed_listing_and_names_the_families_it_touched() {
    let folder = Folder::new("refresh");
    folder.put("TypecoreTest-Regular.ttf", "regular.ttf");
    let fonts = InstalledFonts::in_directories(vec![folder.0.clone()]);
    let first = fonts.index();
    assert!(!fonts.refresh(), "nothing changed");
    assert!(Arc::ptr_eq(&first, &fonts.index()));

    let added = folder.put("TypecoreTest-PairRegular.otf", "pair.otf");
    assert!(fonts.refresh());
    let second = fonts.index();
    assert_eq!(second.generation(), first.generation() + 1);
    assert!(second.face("Typecore Test Pair").is_some());
    let changed = first.changed_families(&second);
    assert!(changed.contains("typecoretestpair"), "{changed:?}");
    // The file that stayed keeps its entry, so its family is not among the changed.
    assert!(!changed.contains("typecoretest"), "{changed:?}");

    fs::remove_file(added).expect("removed");
    assert!(fonts.refresh());
    let third = fonts.index();
    assert!(third.face("Typecore Test Pair").is_none());
    assert_eq!(
        second.changed_families(&third),
        changed,
        "removing the file touches the families adding it did"
    );
    assert!(third.face("Typecore Test").is_some());
}

#[test]
fn the_system_index_is_made_once_per_process() {
    assert!(Arc::ptr_eq(
        &InstalledFonts::system(),
        &InstalledFonts::system()
    ));
    assert_eq!(
        InstalledFonts::system().directories(),
        os_font_directories().as_slice()
    );
}

/// The font file `bytes` with every face's `OS/2` `fsType` set to `fs_type`.
fn licensed(mut bytes: Vec<u8>, fs_type: u16) -> Vec<u8> {
    let u32_at = |bytes: &[u8], at: usize| {
        u32::from_be_bytes(bytes[at..at + 4].try_into().expect("four bytes")) as usize
    };
    let tables = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    for record in (0..tables).map(|i| 12 + i * 16) {
        if &bytes[record..record + 4] == b"OS/2" {
            let table = u32_at(&bytes, record + 8);
            bytes[table + 8..table + 10].copy_from_slice(&fs_type.to_be_bytes());
        }
    }
    bytes
}

#[test]
fn a_familys_files_are_its_styles_files_once_each() {
    let folder = Folder::new("family-files");
    let regular = folder.put("TypecoreTest-PairRegular.otf", "pair-regular.otf");
    let bold = folder.put("TypecoreTest-PairBold.otf", "pair-bold.otf");
    let single = folder.put("TypecoreTest-Regular.ttf", "single.ttf");
    let index = InstalledFonts::in_directories(vec![folder.0.clone()]).index();
    let files = |family: &str| -> Vec<PathBuf> {
        index
            .family_files(family)
            .iter()
            .map(|f| f.path().to_path_buf())
            .collect()
    };
    assert_eq!(files("Typecore Test Pair"), [regular, bold]);
    assert_eq!(files("Typecore Test"), [single]);
    assert!(files("Nonesuch Display").is_empty());
    // Which files hold a family is read from the header tables alone.
    assert_eq!(index.held_bytes(), 0);
}

#[test]
fn a_file_goes_with_a_document_unless_its_licence_is_restricted() {
    let folder = Folder::new("licence");
    let fixture = crate::test_fonts::read("TypecoreTest-Regular.ttf").expect("the fixture reads");
    for (fs_type, allowed) in [(0, true), (0x0002, false), (0x0004, true), (0x0008, true)] {
        let path = folder.0.join(format!("licence-{fs_type}.ttf"));
        fs::write(&path, licensed(fixture.to_vec(), fs_type)).expect("the font is written");
        let file = FontFile::open(&path).expect("the font opens");
        assert_eq!(file.allows_embedding(), allowed, "fsType {fs_type}");
        assert_eq!(file.size(), fixture.len() as u64);
        assert!(
            !file.is_loaded(),
            "the licence is read from the header tables"
        );
    }
}
