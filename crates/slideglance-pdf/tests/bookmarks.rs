//! The document's bookmarks, read back out of the exported file by
//! walking the outline the way a reader walks it: from the catalog to the
//! root, then down `/First` and along `/Next`, reading each entry's
//! `/Title` and following its `/Dest` to a page object.
//!
//! Nothing here reads the tree the builder made. What is asserted is the
//! tree the file states, including the `/Prev` and `/Parent` links that a
//! reader needs and that a builder can omit without any other test
//! noticing.

mod common;

use std::sync::LazyLock;

use slideglance_draw::DisplayList;
use slideglance_pdf::{Handout, HandoutSlots, Paper, PdfOptions, PdfPage, export};
use slideglance_pdf_inspect::{
    Object, Token, names, numbers_after, objects, ref_after, text_after, tokens,
};

use common::{filled, rect, slide};

/// A 960 x 540 slide.
static SLIDE: LazyLock<DisplayList> =
    LazyLock::new(|| slide(vec![filled(rect(0.0, 0.0, 960.0, 540.0), "336699")]));

fn titled<'a>(title: &'a str, section: Option<&'a str>) -> PdfPage<'a> {
    PdfPage {
        title: Some(title),
        section,
        ..PdfPage::new(&SLIDE, &[])
    }
}

fn find(objects: &[Object], number: i32) -> &Object {
    objects
        .iter()
        .find(|object| object.number == number)
        .unwrap_or_else(|| panic!("no object {number}"))
}

/// One entry as the file states it.
#[derive(Debug, PartialEq, Eq)]
struct Entry {
    title: String,
    /// The page object the entry points at.
    dest: i32,
    /// The entries under it, in order.
    children: Vec<Entry>,
}

/// Walk one level from its first entry, following `/Next`, and check the
/// links a reader relies on as it goes.
fn level(objects: &[Object], first: i32, parent: i32, last: i32) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut at = Some(first);
    let mut previous: Option<i32> = None;
    while let Some(number) = at {
        let object = find(objects, number);
        assert_eq!(
            ref_after(&object.dict, "Parent"),
            Some(parent),
            "entry {number} names its parent"
        );
        assert_eq!(
            ref_after(&object.dict, "Prev"),
            previous,
            "entry {number} names the one before it"
        );
        let children = match (
            ref_after(&object.dict, "First"),
            ref_after(&object.dict, "Last"),
        ) {
            (Some(child_first), Some(child_last)) => {
                let children = level(objects, child_first, number, child_last);
                let count = numbers_after(&object.dict, "Count");
                assert!(
                    count.first().copied().unwrap_or(0.0) > 0.0,
                    "entry {number} is open"
                );
                children
            }
            _ => Vec::new(),
        };
        out.push(Entry {
            title: text_after(&object.dict, "Title").expect("every entry is named"),
            dest: dest_page(&object.dict),
            children,
        });
        previous = Some(number);
        at = ref_after(&object.dict, "Next");
    }
    assert_eq!(previous, Some(last), "the level ends where /Last says");
    out
}

/// The page object an entry's `/Dest` names, and that the destination
/// fits the page rather than landing at a coordinate: `[N 0 R /Fit]`.
fn dest_page(dict: &str) -> i32 {
    let tokens = tokens(dict.as_bytes());
    let at = tokens
        .iter()
        .position(|token| *token == Token::Name("Dest".to_string()))
        .expect("every entry has a destination");
    let rest = &tokens[at + 1..];
    match rest {
        [
            Token::ArrayStart,
            Token::Num(number),
            Token::Num(generation),
            Token::Op(reference),
            Token::Name(kind),
            Token::ArrayEnd,
            ..,
        ] if reference == "R" && *generation == 0.0 => {
            assert_eq!(kind, "Fit", "a bookmark fits its page");
            *number as i32
        }
        other => panic!("a destination this reader does not know: {other:?}"),
    }
}

/// The whole outline of a file, or `None` when it has none.
fn outline(objects: &[Object]) -> Option<Vec<Entry>> {
    let catalog = objects
        .iter()
        .find(|object| names(&object.dict, "Type", "Catalog"))
        .expect("a catalog");
    let root = ref_after(&catalog.dict, "Outlines")?;
    assert!(
        names(&catalog.dict, "PageMode", "UseOutlines"),
        "a file with bookmarks opens with the panel: {}",
        catalog.dict
    );
    let object = find(objects, root);
    assert!(names(&object.dict, "Type", "Outlines"), "{}", object.dict);
    let first = ref_after(&object.dict, "First").expect("a root with entries");
    let last = ref_after(&object.dict, "Last").expect("a root with entries");
    Some(level(objects, first, root, last))
}

fn leaf(title: &str, dest: i32) -> Entry {
    Entry {
        title: title.to_string(),
        dest,
        children: Vec::new(),
    }
}

#[test]
fn a_deck_naming_nothing_carries_no_outline() {
    let deck = [PdfPage::new(&SLIDE, &[]), PdfPage::new(&SLIDE, &[])];
    let out = export(&deck, &PdfOptions::default()).expect("export");
    let objects = objects(&out.pdf);
    assert!(outline(&objects).is_none());
    let catalog = objects
        .iter()
        .find(|object| names(&object.dict, "Type", "Catalog"))
        .expect("a catalog");
    assert!(
        !catalog.dict.contains("PageMode"),
        "and it does not ask for a panel: {}",
        catalog.dict
    );
}

#[test]
fn sections_become_the_entries_their_pages_sit_under() {
    let deck = [
        titled("Cover", None),
        titled("One", Some("Body")),
        titled("Two", Some("Body")),
        titled("Three", Some("Close")),
    ];
    let out = export(&deck, &PdfOptions::default()).expect("export");
    let objects = objects(&out.pdf);
    let tree = outline(&objects).expect("an outline");

    let titles: Vec<&str> = tree.iter().map(|entry| entry.title.as_str()).collect();
    assert_eq!(titles, ["Cover", "Body", "Close"]);
    let under: Vec<Vec<&str>> = tree
        .iter()
        .map(|entry| {
            entry
                .children
                .iter()
                .map(|child| child.title.as_str())
                .collect()
        })
        .collect();
    assert_eq!(under, vec![vec![], vec!["One", "Two"], vec!["Three"]]);

    // A section points at the page that starts it, and each page at its
    // own, in the order the pages were given.
    let page_of = |entry: &Entry| entry.dest;
    assert_eq!(page_of(&tree[0]), tree[0].dest);
    assert_eq!(
        tree[1].dest, tree[1].children[0].dest,
        "the section starts at its first page"
    );
    assert_ne!(tree[1].children[0].dest, tree[1].children[1].dest);
    assert_eq!(tree[2].dest, tree[2].children[0].dest);
}

#[test]
fn a_section_naming_itself_again_is_a_second_entry() {
    let deck = [
        titled("One", Some("Body")),
        titled("Two", Some("Break")),
        titled("Three", Some("Body")),
    ];
    let out = export(&deck, &PdfOptions::default()).expect("export");
    let tree = outline(&objects(&out.pdf)).expect("an outline");
    let titles: Vec<&str> = tree.iter().map(|entry| entry.title.as_str()).collect();
    assert_eq!(titles, ["Body", "Break", "Body"]);
    assert_ne!(tree[0].dest, tree[2].dest, "each opens at its own page");
}

#[test]
fn a_notes_page_nests_under_the_slide_before_it() {
    let notes = PdfPage {
        title: Some("Notes"),
        section: Some("Body"),
        notes: true,
        ..PdfPage::new(&SLIDE, &[])
    };
    let deck = [
        titled("One", Some("Body")),
        notes,
        titled("Two", Some("Body")),
    ];
    let out = export(&deck, &PdfOptions::default()).expect("export");
    let tree = outline(&objects(&out.pdf)).expect("an outline");
    assert_eq!(tree.len(), 1);
    assert_eq!(tree[0].title, "Body");
    assert_eq!(
        tree[0]
            .children
            .iter()
            .map(|child| child.title.as_str())
            .collect::<Vec<_>>(),
        ["One", "Two"]
    );
    assert_eq!(
        tree[0].children[0].children,
        vec![leaf("Notes", tree[0].children[0].children[0].dest)]
    );
    assert_ne!(
        tree[0].children[0].children[0].dest, tree[0].children[0].dest,
        "the notes page is its own page"
    );
    assert!(tree[0].children[1].children.is_empty());
}

#[test]
fn a_korean_name_comes_back_as_it_went_in() {
    let deck = [titled("표지", Some("본문")), titled("맺음말", Some("본문"))];
    let out = export(&deck, &PdfOptions::default()).expect("export");
    let tree = outline(&objects(&out.pdf)).expect("an outline");
    assert_eq!(tree[0].title, "본문");
    assert_eq!(
        tree[0]
            .children
            .iter()
            .map(|child| child.title.as_str())
            .collect::<Vec<_>>(),
        ["표지", "맺음말"]
    );
}

#[test]
fn every_slide_of_one_sheet_points_at_that_sheet() {
    let deck = [
        titled("One", Some("Body")),
        titled("Two", Some("Body")),
        titled("Three", Some("Body")),
    ];
    let out = export(
        &deck,
        &PdfOptions {
            handout: Some(Handout {
                per_page: HandoutSlots::Two,
                paper: Paper::A4,
            }),
            ..PdfOptions::default()
        },
    )
    .expect("export");
    let tree = outline(&objects(&out.pdf)).expect("an outline");
    let under = &tree[0].children;
    assert_eq!(under.len(), 3);
    assert_eq!(
        under[0].dest, under[1].dest,
        "the first two share their sheet"
    );
    assert_ne!(under[1].dest, under[2].dest, "the third is on the next one");
    assert_eq!(
        tree[0].dest, under[0].dest,
        "the section opens at the sheet"
    );
}

#[test]
fn a_notes_page_nests_under_its_own_slide_on_a_handout_too() {
    // A handout writes the notes pages after every sheet, so a tree
    // built in writing order would nest these under the last slide of
    // the deck rather than under the one they belong to.
    let notes = |name: &'static str| PdfPage {
        title: Some(name),
        notes: true,
        ..PdfPage::new(&SLIDE, &[])
    };
    let deck = [
        titled("One", None),
        notes("First notes"),
        titled("Two", None),
        notes("Second notes"),
    ];
    let out = export(
        &deck,
        &PdfOptions {
            handout: Some(Handout {
                per_page: HandoutSlots::Two,
                paper: Paper::A4,
            }),
            ..PdfOptions::default()
        },
    )
    .expect("export");
    let tree = outline(&objects(&out.pdf)).expect("an outline");
    let shape: Vec<(&str, Vec<&str>)> = tree
        .iter()
        .map(|entry| {
            (
                entry.title.as_str(),
                entry
                    .children
                    .iter()
                    .map(|child| child.title.as_str())
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        shape,
        vec![("One", vec!["First notes"]), ("Two", vec!["Second notes"])]
    );
    assert_eq!(
        tree[0].dest, tree[1].dest,
        "both slides share the one sheet"
    );
    assert_ne!(
        tree[0].children[0].dest, tree[1].children[0].dest,
        "each notes page is its own"
    );
}

#[test]
fn the_same_deck_twice_is_byte_identical_with_bookmarks() {
    let deck = [titled("One", Some("Body")), titled("Two", None)];
    let options = PdfOptions::default();
    let first = export(&deck, &options).expect("export");
    let second = export(&deck, &options).expect("export");
    assert_eq!(first.pdf, second.pdf);
}
