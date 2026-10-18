use super::*;

#[test]
fn the_lock_reads_and_every_family_has_a_regular_face() {
    let files = app_font_files().expect("the lock reads");
    assert!(files.len() > 40, "{}", files.len());
    let mut families: Vec<&str> = files.iter().map(|f| f.family.as_str()).collect();
    families.dedup();
    for family in families {
        assert!(
            files
                .iter()
                .any(|f| f.family == family
                    && matches!(f.style, AppStyle::Regular | AppStyle::Variable)),
            "{family} has no face for the plain style"
        );
    }
    for family in LAST_RESORT_FAMILIES {
        assert!(
            files.iter().any(|f| f.family == *family),
            "{family} is in the last-resort list and not in the lock"
        );
    }
}

#[test]
fn a_malformed_lock_is_refused_with_its_line() {
    let text = "[[file]]\nfile = \"A.ttf\"\nfamily = \"A\"\nstyle = \"heavy\"\nsha256 = \"00\"\n";
    match parse_lock(text) {
        Err(AppFontError::Lock { line, message }) => {
            assert_eq!(line, 1);
            assert!(message.contains("heavy"), "{message}");
        }
        other => panic!("expected a lock error, got {other:?}"),
    }
    assert!(matches!(
        parse_lock("file = \"A.ttf\"\n"),
        Err(AppFontError::Lock { line: 1, .. })
    ));
}

#[test]
fn bytes_that_are_not_the_pinned_file_are_refused() {
    let files = app_font_files().expect("the lock reads");
    let carlito = files
        .iter()
        .find(|f| f.family == "Carlito" && f.style == AppStyle::Regular)
        .expect("Carlito is pinned");
    let mut source = MemorySource::new();
    let wrong = crate::test_fonts::read("DejaVuSans.ttf").expect("fixture");
    source.insert(carlito.file.clone(), Arc::new(wrong));
    let set = AppFonts::new(source).expect("the lock reads");
    assert!(set.face("Carlito", FontStyle::default()).is_none());
    let failures = set.failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(
        failures[0].contains("not the file fonts.lock pins"),
        "{}",
        failures[0]
    );
    assert_eq!(set.held_bytes(), 0);
}

#[test]
fn a_family_the_source_lacks_answers_absent_and_says_why() {
    let set = AppFonts::new(MemorySource::new()).expect("the lock reads");
    assert!(set.face("Liberation Sans", FontStyle::default()).is_none());
    assert!(set.failures()[0].contains("was not supplied"));
    assert!(set.face("No Such Family", FontStyle::default()).is_none());
    assert_eq!(
        set.failures().len(),
        1,
        "an unknown family is not a failed file"
    );
}

#[test]
fn a_failure_names_the_folder_a_directory_source_reads() {
    let dir = std::env::temp_dir().join("slideglance-no-such-font-folder");
    assert!(!dir.exists(), "{} exists", dir.display());
    let set = AppFonts::new(DirectorySource::new(dir.clone())).expect("the lock reads");
    assert!(!set.reads_a_face());
    assert!(set.last_resort_faces().is_empty());
    let failures = set.failures();
    assert_eq!(failures.len(), LAST_RESORT_FAMILIES.len(), "{failures:?}");
    assert!(
        failures.iter().all(|f| f.contains(&*dir.to_string_lossy())),
        "{failures:?}"
    );
}

#[test]
fn a_set_over_the_fetched_folder_reads_a_face() {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS").map_or_else(
        || std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
        std::path::PathBuf::from,
    );
    let set = AppFonts::new(DirectorySource::new(dir)).expect("the lock reads");
    assert!(
        set.reads_a_face(),
        "run scripts/fetch-fonts.py: {:?}",
        set.failures()
    );
}

#[test]
fn an_empty_source_reads_no_face() {
    let set = AppFonts::new(MemorySource::new()).expect("the lock reads");
    assert!(!set.reads_a_face());
}

#[test]
fn a_checked_set_over_a_missing_folder_is_refused_with_the_first_file() {
    let dir = std::env::temp_dir().join("slideglance-no-such-font-folder");
    assert!(!dir.exists(), "{} exists", dir.display());
    let Err(error) = AppFonts::checked(DirectorySource::new(dir.clone())) else {
        panic!("a set that reads no face is refused");
    };
    assert!(matches!(error, AppFontError::NoFace { .. }), "{error:?}");
    let text = error.to_string();
    assert!(
        text.starts_with("the app font set reads no face: "),
        "{text}"
    );
    let first = dir.join("LiberationSans-Regular.ttf");
    assert!(text.contains(&*first.to_string_lossy()), "{text}");
}

#[test]
fn a_checked_set_over_an_empty_source_is_refused() {
    let Err(error) = AppFonts::checked(MemorySource::new()) else {
        panic!("a set that reads no face is refused");
    };
    assert!(error.to_string().contains("was not supplied"), "{error}");
    let set = AppFonts::new(MemorySource::new()).expect("the lock reads");
    assert!(matches!(
        set.require_a_face(),
        Err(AppFontError::NoFace { .. })
    ));
}

#[test]
fn a_checked_set_over_the_fetched_folder_is_kept() {
    let dir = std::env::var_os("SLIDEGLANCE_FONTS").map_or_else(
        || std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
        std::path::PathBuf::from,
    );
    let set = AppFonts::checked(DirectorySource::new(dir))
        .unwrap_or_else(|e| panic!("run scripts/fetch-fonts.py: {e}"));
    assert!(set.require_a_face().is_ok());
}

#[test]
fn a_file_not_arrived_yet_is_pending_and_read_once_it_arrives() {
    let files = app_font_files().expect("the lock reads");
    let carlito = files
        .iter()
        .find(|f| f.family == "Carlito" && f.style == AppStyle::Regular)
        .expect("Carlito is pinned");
    let source = ArrivingSource::new();
    let set = AppFonts::new(source.clone()).expect("the lock reads");
    assert!(set.face("Carlito", FontStyle::default()).is_none());
    assert_eq!(set.pending(), vec![carlito.file.clone()]);
    assert!(set.failures().is_empty(), "{:?}", set.failures());
    assert_eq!(set.generation(), 0);

    let bytes = crate::test_fonts::read(&carlito.file).expect("run scripts/fetch-fonts.py");
    source.insert(carlito.file.clone(), Arc::new(bytes.clone()));
    assert_eq!(set.generation(), 1);
    let face = set
        .face("Carlito", FontStyle::default())
        .expect("the face that arrived is read");
    assert_eq!(face.data(), bytes.as_slice());
    assert!(set.pending().is_empty(), "{:?}", set.pending());
    assert!(set.failures().is_empty(), "{:?}", set.failures());
}
