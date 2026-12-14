use super::*;
use crate::drawn_fonts::{DrawingFonts, Walk};
use crate::font_report::FontReport;
use crate::font_resolver::{BufferFontResolver, FontResolver, FontVariantResolver};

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
fn every_file_the_apps_fetch_is_published_as_itself() {
    for file in app_font_files().expect("the lock reads") {
        assert!(file.url.starts_with("https://"), "{}", file.file);
        assert!(
            file.essential || file.url.ends_with(&format!("/{}", file.file)),
            "{}: {}",
            file.file,
            file.url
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
    let dir = std::env::temp_dir().join("typecore-no-such-font-folder");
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
    let dir = crate::env::FONTS.get().map_or_else(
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
    let dir = std::env::temp_dir().join("typecore-no-such-font-folder");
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
    let dir = crate::env::FONTS.get().map_or_else(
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

/// A file asked for while it had not arrived leaves the pending list when it arrives, though
/// nothing asks for it again: the text that waited for it may no longer need it.
#[test]
fn a_file_that_arrived_is_not_pending_though_nothing_asks_for_it_again() {
    let files = app_font_files().expect("the lock reads");
    let carlito = files
        .iter()
        .find(|f| f.family == "Carlito" && f.style == AppStyle::Regular)
        .expect("Carlito is pinned");
    let source = ArrivingSource::new();
    let set = AppFonts::new(source.clone()).expect("the lock reads");
    assert!(set.face("Carlito", FontStyle::default()).is_none());
    assert_eq!(set.pending(), vec![carlito.file.clone()]);

    let bytes = crate::test_fonts::read(&carlito.file).expect("run scripts/fetch-fonts.py");
    source.insert(carlito.file.clone(), Arc::new(bytes));
    assert!(set.pending().is_empty(), "{:?}", set.pending());
}

#[test]
fn every_font_file_has_a_group_and_the_essential_set_is_the_one_the_apps_ship() {
    let files = app_font_files().expect("the lock reads");
    let cjk =
        |family: &str| family.starts_with("Noto Sans CJK") || family.starts_with("Noto Serif CJK");
    for file in &files {
        // D11: every face that is not CJK, and the Korean sans regular and bold.
        let essential = !cjk(&file.family) || file.family == "Noto Sans CJK KR";
        assert_eq!(file.essential, essential, "{}", file.file);
        assert!(file.bytes > 0, "{}", file.file);
    }
    let groups = app_font_groups().expect("the lock reads");
    let ids: Vec<&str> = groups.iter().map(|g| g.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "base", "sans-kr", "sans-jp", "sans-sc", "sans-tc", "serif-kr", "serif-jp", "serif-sc",
            "serif-tc"
        ]
    );
    for group in &groups {
        assert!(
            files
                .iter()
                .filter(|f| f.group == group.id)
                .all(|f| f.essential == group.essential),
            "the files of {} disagree on whether it ships",
            group.id
        );
    }
    // A group's size is the sum of the sizes the lock states for its files.
    for group in &groups {
        let sum: u64 = files
            .iter()
            .filter(|f| f.group == group.id)
            .map(|f| f.bytes)
            .sum();
        assert_eq!(group.bytes, sum, "{}", group.id);
    }
    let essential: u64 = groups.iter().filter(|g| g.essential).map(|g| g.bytes).sum();
    let fetched: u64 = groups
        .iter()
        .filter(|g| !g.essential)
        .map(|g| g.bytes)
        .sum();
    // The sizes the viewer design states: 45.0 MB shipped, 301 MB more fetched.
    assert_eq!(essential.div_ceil(100_000), 450, "{essential}");
    assert_eq!((fetched + 500_000) / 1_000_000, 301, "{fetched}");
    let size = |id: &str| groups.iter().find(|g| g.id == id).map(|g| g.bytes);
    assert_eq!(size("sans-jp").map(|b| (b + 50_000) / 100_000), Some(335));
}

#[test]
fn the_sizes_the_lock_states_are_the_fetched_files_sizes() {
    let dir = crate::env::FONTS.get().map_or_else(
        || std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
        std::path::PathBuf::from,
    );
    for file in app_font_files().expect("the lock reads") {
        let meta = std::fs::metadata(dir.join(&file.file))
            .unwrap_or_else(|e| panic!("run scripts/fetch-fonts.py: {}: {e}", file.file));
        assert_eq!(meta.len(), file.bytes, "{}", file.file);
    }
}

#[test]
fn a_face_whose_file_has_not_arrived_answers_waiting_with_its_group() {
    let set = AppFonts::new(ArrivingSource::new()).expect("the lock reads");
    match set.lookup("Noto Sans JP", FontStyle::default()) {
        AppLookup::Waiting(w) => {
            assert_eq!(w.file, "NotoSansCJKjp-Regular.otf");
            assert_eq!(w.group, "sans-jp");
        }
        other => panic!("expected a wait, got {other:?}"),
    }
    assert!(matches!(
        set.lookup("No Such Family", FontStyle::default()),
        AppLookup::Absent
    ));
    let failed = AppFonts::new(MemorySource::new()).expect("the lock reads");
    assert!(
        matches!(
            failed.lookup("Noto Sans JP", FontStyle::default()),
            AppLookup::Absent
        ),
        "a file the source does not hold is a failure, not a wait"
    );
}

#[test]
fn a_reporting_deck_resolver_records_the_first_face_each_candidate_waits_for() {
    let app = Arc::new(AppFonts::new(ArrivingSource::new()).expect("the lock reads"));
    let report = Arc::new(FontReport::new());
    let resolver =
        DocumentFontResolver::new(BufferFontResolver::new(), Arc::clone(&app)).with_report(&report);
    let bold = FontStyle {
        bold: true,
        italic: false,
    };
    let ((), drawn) = DrawingFonts::recording(|| {
        {
            // One candidate: the Japanese serif is missing, so the lookup goes on to the
            // Chinese one. The run would have been drawn in the first.
            let _walk = Walk::start();
            assert!(resolver.resolve("Noto Serif CJK JP").is_none());
            assert!(resolver.resolve("Noto Serif CJK SC").is_none());
        }
        {
            let _walk = Walk::start();
            assert!(
                resolver
                    .resolve_variant("Noto Serif CJK JP", bold)
                    .is_none()
            );
        }
        // A face asked for outside a candidate's lookup, as a fallback list gathered ahead
        // of need asks, is not waited for.
        assert!(resolver.resolve("Noto Sans CJK TC").is_none());
    });
    let files: Vec<String> = drawn.waiting.into_iter().map(|w| w.file).collect();
    assert_eq!(
        files,
        ["NotoSerifCJKjp-Regular.otf", "NotoSerifCJKjp-Bold.otf"]
    );
    // Every ask is kept for the layout memo, waits or not.
    assert_eq!(report.take_asked().len(), 4);
    let silent = DocumentFontResolver::new(BufferFontResolver::new(), app);
    let ((), unreported) = DrawingFonts::recording(|| {
        let _walk = Walk::start();
        assert!(silent.resolve("Noto Sans CJK SC").is_none());
    });
    assert!(!unreported.waits());
    assert!(report.take_asked().is_empty());
}

/// Every lookup that reaches the deck's own faces is named in the drawing under way and in the
/// report's record, whether a face answers or not, and a lookup of the declared faces for a
/// glyph is named apart: a font that arrives in the deck's folder changes only the parts that
/// named one of its families, or looked for a glyph.
#[test]
fn a_reporting_deck_resolver_names_every_family_it_is_asked_and_the_glyph_lookups() {
    let app = Arc::new(AppFonts::new(ArrivingSource::new()).expect("the lock reads"));
    let report = Arc::new(FontReport::new());
    let resolver =
        DocumentFontResolver::new(BufferFontResolver::new(), Arc::clone(&app)).with_report(&report);
    let ((), drawn) = DrawingFonts::recording(|| {
        assert!(resolver.resolve("Brand Sans").is_none());
        assert!(resolver.resolve_added("Brand Serif").is_none());
        assert!(
            resolver
                .resolve_variant(
                    "Brand Mono",
                    FontStyle {
                        bold: true,
                        italic: false
                    }
                )
                .is_none()
        );
    });
    let named: Vec<&str> = drawn.installed.named.iter().map(String::as_str).collect();
    assert_eq!(named, ["brandmono", "brandsans", "brandserif"]);
    assert_eq!(report.take_installed().named, drawn.installed.named);
    let ((), looked) = DrawingFonts::recording(|| {
        let _ = resolver.declared_faces();
    });
    let named: Vec<&str> = looked.installed.named.iter().map(String::as_str).collect();
    assert_eq!(named, [crate::DECK_GLYPH_LOOKUP]);
    let silent = DocumentFontResolver::new(BufferFontResolver::new(), app);
    let ((), unreported) = DrawingFonts::recording(|| {
        assert!(silent.resolve("Brand Sans").is_none());
    });
    assert!(unreported.installed.named.is_empty());
}
