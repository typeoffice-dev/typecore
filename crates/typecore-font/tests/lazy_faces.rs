//! The faces the chain ends in are read when a walk reaches them: the files a source is asked
//! for are those of the entries up to the first face that carries the text, and a file that has
//! not arrived ends the walk instead of being passed.

use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use typecore_font::app_fonts::coverage::{PAGE, file_pages};
use typecore_font::{
    AppFontSource, AppFonts, AppStyle, DirectorySource, FaceList, LAST_RESORT_FAMILIES, Probe,
};

/// A directory of the set's files that records every file asked for and answers `WouldBlock`
/// for those not yet fetched.
struct Recording {
    dir: DirectorySource,
    fetched: Mutex<BTreeSet<String>>,
    asked: Mutex<Vec<String>>,
}

impl Recording {
    fn new(fetched: &[&str]) -> Arc<Self> {
        let dir = typecore_font::env::FONTS.get().map_or_else(
            || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fonts"),
            PathBuf::from,
        );
        Arc::new(Self {
            dir: DirectorySource::new(dir),
            fetched: Mutex::new(fetched.iter().map(|f| (*f).to_owned()).collect()),
            asked: Mutex::new(Vec::new()),
        })
    }

    fn fetch(&self, file: &str) {
        self.fetched.lock().unwrap().insert(file.to_owned());
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

struct Through(Arc<Recording>);

impl AppFontSource for Through {
    fn read(&self, file: &str) -> io::Result<Arc<Vec<u8>>> {
        let mut asked = self.0.asked.lock().unwrap();
        if !asked.iter().any(|held| held == file) {
            asked.push(file.to_owned());
        }
        drop(asked);
        if !self.0.fetched.lock().unwrap().contains(file) {
            return Err(io::Error::new(io::ErrorKind::WouldBlock, "not fetched"));
        }
        self.0.dir.read(file)
    }

    fn has_arrived(&self, file: &str) -> bool {
        self.0.fetched.lock().unwrap().contains(file)
    }
}

const LIBERATION: &str = "LiberationSans-Regular.ttf";
const KOREAN: &str = "NotoSansCJKkr-Regular.otf";
const ARABIC: &str = "NotoSansArabic-Variable.ttf";
const HEBREW: &str = "NotoSansHebrew-Variable.ttf";
const DEVANAGARI: &str = "NotoSansDevanagari-Variable.ttf";
const THAI: &str = "NotoSansThai-Variable.ttf";
const MATH: &str = "STIXTwoMath-Regular.ttf";
const SYMBOLS: &str = "NotoSansSymbols2-Regular.ttf";

fn list(fetched: &[&str]) -> (Arc<Recording>, Arc<AppFonts>, FaceList) {
    let source = Recording::new(fetched);
    let app = Arc::new(AppFonts::new(Through(Arc::clone(&source))).expect("the lock reads"));
    let list = app.last_resort_list();
    (source, app, list)
}

#[test]
fn a_list_reads_nothing_until_a_walk_asks() {
    let (source, _, list) = list(&[LIBERATION]);
    assert_eq!(list.len(), LAST_RESORT_FAMILIES.len());
    assert!(source.asked().is_empty(), "{:?}", source.asked());
}

#[test]
fn latin_text_reads_the_first_face_only() {
    let (source, _, list) = list(&[LIBERATION]);
    let picked = list.face_for_text("Quarterly results");
    assert_eq!(
        picked.face.and_then(|f| f.family_name()).as_deref(),
        Some("Liberation Sans")
    );
    assert_eq!(source.asked(), [LIBERATION]);
}

#[test]
fn the_check_that_the_set_reads_a_face_asks_for_one_file() {
    let (source, app, _) = list(&[LIBERATION]);
    assert!(app.reads_a_face());
    assert_eq!(source.asked(), [LIBERATION]);
}

#[test]
fn a_set_none_of_whose_files_arrived_asks_for_its_first_file_and_reads_no_face_yet() {
    let (source, app, _) = list(&[]);
    assert!(!app.reads_a_face());
    assert_eq!(source.asked(), [LIBERATION]);
    assert_eq!(app.pending(), [LIBERATION]);
}

/// Which face answers for the script of each text, and that the Korean face, which cannot
/// carry the scripts before its own place in the list, is read for none of them.
#[test]
fn each_script_reads_its_own_face_and_not_the_faces_before_it_that_cannot_carry_it() {
    for (text, answer, read) in [
        ("עברית", "Liberation Sans", &[LIBERATION][..]),
        ("عربي", "Noto Sans Arabic", &[ARABIC][..]),
        ("हिन्दी", "Noto Sans Devanagari", &[DEVANAGARI][..]),
        ("ไทย", "Noto Sans Thai", &[THAI][..]),
        ("\u{1D465}", "STIX Two Math", &[MATH][..]),
        ("\u{1F5F9}", "Noto Sans Symbols 2", &[SYMBOLS][..]),
        ("한글", "Noto Sans CJK KR", &[KOREAN][..]),
    ] {
        let all = [
            LIBERATION, KOREAN, ARABIC, HEBREW, DEVANAGARI, THAI, MATH, SYMBOLS,
        ];
        let (source, _, list) = list(&all);
        let picked = list.face_for_text(text);
        assert_eq!(
            picked.face.and_then(|f| f.family_name()).as_deref(),
            Some(answer),
            "{text}"
        );
        let mut asked = source.asked();
        asked.sort();
        let mut want: Vec<String> = read.iter().map(|f| (*f).to_owned()).collect();
        want.sort();
        assert_eq!(asked, want, "{text}");
    }
}

#[test]
fn a_file_that_has_not_arrived_ends_the_walk_and_nothing_after_it_is_asked() {
    let (source, _, list) = list(&[LIBERATION]);
    let picked = list.face_for_text("عربي");
    let waiting = picked.waiting.expect("the Arabic file is on its way");
    assert_eq!(waiting.file, ARABIC);
    assert_eq!(
        picked.face.and_then(|f| f.family_name()).as_deref(),
        Some("Liberation Sans"),
        "the face for now"
    );
    let mut asked = source.asked();
    asked.sort();
    assert_eq!(asked, [LIBERATION, ARABIC]);
    source.fetch(ARABIC);
    let picked = list.face_for_text("عربي");
    assert!(picked.waiting.is_none());
    assert_eq!(
        picked.face.and_then(|f| f.family_name()).as_deref(),
        Some("Noto Sans Arabic")
    );
    let mut asked = source.asked();
    asked.sort();
    assert_eq!(asked, [LIBERATION, ARABIC]);
}

#[test]
fn probing_an_entry_says_whether_its_face_is_there_or_on_its_way() {
    let (_, _, list) = list(&[LIBERATION]);
    assert!(matches!(list.probe(0), Probe::Face(_)));
    assert!(matches!(list.probe(1), Probe::Waiting(_)));
    assert!(matches!(list.probe(99), Probe::Absent));
}

/// The table `fonts/coverage.lock` is the character maps of the files the lock pins: every
/// page with a code point a file maps has its bit set, and no other has.
#[test]
fn the_coverage_table_is_the_character_maps_of_the_fetched_files() {
    let source = Recording::new(&[]);
    let app = AppFonts::new(Through(Arc::clone(&source))).expect("the lock reads");
    let mut checked = 0;
    for file in app.files() {
        if !LAST_RESORT_FAMILIES.contains(&file.family.as_str())
            || !matches!(file.style, AppStyle::Regular | AppStyle::Variable)
        {
            continue;
        }
        let bytes = source.dir.read(&file.file).expect("the file is fetched");
        let real = file_pages(&bytes).expect("the file parses");
        let family = file.family.as_str();
        let page = |bits: &[u8], page: usize| bits[page / 8] & (1 << (page % 8)) != 0;
        for index in 0..real.len() * 8 {
            let ch = char::from_u32((index as u32) * PAGE).filter(|_| index * 128 < 0x11_0000);
            let Some(ch) = ch else { continue };
            // A page of code points that are not characters (the surrogates) has no `char`.
            if page(&real, index) {
                assert!(
                    app.may_carry(family, ch),
                    "{family} page {index:#x} is cleared"
                );
            } else {
                assert!(
                    !app.may_carry(family, ch),
                    "{family} page {index:#x} is claimed"
                );
            }
        }
        checked += 1;
    }
    assert_eq!(checked, LAST_RESORT_FAMILIES.len());
}

/// With every file present the lazy walk answers as the rule over the whole list does
/// ([`typecore_font::face_for_text`]): the first face carrying every character that any
/// face carries.
#[test]
fn the_lazy_pick_is_the_pick_of_the_whole_list() {
    let all = [
        LIBERATION, KOREAN, ARABIC, HEBREW, DEVANAGARI, THAI, MATH, SYMBOLS,
    ];
    let (_, _, lazy) = list(&all);
    let faces = lazy.resolved();
    assert_eq!(faces.len(), LAST_RESORT_FAMILIES.len());
    for text in [
        "Latin alphabet",
        "Ελληνικά",
        "עברית",
        "한글",
        "かな",
        "漢字",
        "简体",
        "繁體",
        "عربي",
        "हिन्दी",
        "ไทย",
        "\u{1D465}",
        "ሀ",
        "한글 ሀ",
        "Latin ไ",
        "Latin عربي",
        "x \u{2211} y",
        "\u{2713} done",
        "1 \u{2192} 2",
        "\u{1F5F9} \u{2B9A}",
        "عربي 123 (ok)",
        "עברית 한글",
        "",
    ] {
        let want = typecore_font::face_for_text(&faces, text);
        let got = lazy.face_for_text(text).face;
        assert_eq!(
            got.as_ref().map(|f| f.same_face(want.expect("a face"))),
            Some(true),
            "{text:?}: {:?} against {:?}",
            got.as_ref().and_then(|f| f.family_name()),
            want.and_then(|f| f.family_name())
        );
    }
}
