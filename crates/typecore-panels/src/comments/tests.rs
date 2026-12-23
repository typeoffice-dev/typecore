//! The threads the pane keeps over a document's builds: they are the document's own after every
//! kind of edit, an edit of one page reads that page alone however many there are, and the thread
//! last shown stays that thread.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typecore_registry::part::{PartChanges, PartKind};

use super::{CommentSource, CommentsPane, CommentsWork, Note, Thread, threads};

const PAGE: PartKind = PartKind("page");

/// A document whose pages carry comments, as a product hands it to the pane: the list of its
/// pages by their keys, which its builds share until the list changes, and the words of the
/// comments on the page of each key.
struct Document {
    keys: Arc<Vec<String>>,
    words: BTreeMap<String, Vec<String>>,
}

impl Document {
    /// A document of `count` pages, `p0` and on, with two comments on every page.
    fn of(count: usize) -> Self {
        let keys: Vec<String> = (0..count).map(|i| format!("p{i}")).collect();
        let words = keys
            .iter()
            .map(|key| (key.clone(), vec![format!("{key} a"), format!("{key} b")]))
            .collect();
        Document {
            keys: Arc::new(keys),
            words,
        }
    }

    /// Sets the words of the comments on the page keyed `key`.
    fn write(&mut self, key: &str, words: &[&str]) {
        let words = words.iter().map(|w| (*w).to_owned()).collect();
        self.words.insert(key.to_owned(), words);
    }

    /// Changes the list of pages by `edit`: a list of its own from now on.
    fn list(&mut self, edit: impl FnOnce(&mut Vec<String>)) {
        let mut keys = (*self.keys).clone();
        edit(&mut keys);
        self.keys = Arc::new(keys);
    }
}

impl CommentSource for Document {
    fn kind(&self) -> PartKind {
        PAGE
    }

    fn pages(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        let mut seen = BTreeSet::new();
        let told_by_key = self.keys.iter().all(|key| seen.insert(key));
        told_by_key.then(|| Arc::clone(&self.keys) as Arc<dyn Any + Send + Sync>)
    }

    fn page_of(&self, key: &str) -> Option<usize> {
        self.keys.iter().position(|k| k == key)
    }

    fn keys(&self) -> Vec<&str> {
        self.keys.iter().map(String::as_str).collect()
    }

    fn threads_of(&self, page: usize) -> Vec<Thread> {
        let key = &self.keys[page];
        self.words
            .get(key)
            .into_iter()
            .flatten()
            .map(|text| Thread {
                page,
                key: key.clone(),
                comment: Note {
                    author: None,
                    initials: None,
                    date: None,
                    text: text.clone(),
                },
                replies: Vec::new(),
                resolved: false,
                element: None,
            })
            .collect()
    }
}

/// The pane after the first build of `document`.
fn opened(document: &Document) -> CommentsPane {
    let mut pane = CommentsPane::default();
    pane.rebuilt(Some(document), &PartChanges::everything());
    pane
}

/// The words of the thread last shown.
fn shown(pane: &CommentsPane) -> Option<&str> {
    let i = pane.current?;
    Some(pane.threads.get(i)?.comment.text.as_str())
}

/// What `after` counts beyond `before`.
fn beyond(before: CommentsWork, after: CommentsWork) -> CommentsWork {
    CommentsWork {
        pages_read: after.pages_read - before.pages_read,
        pages_walked: after.pages_walked - before.pages_walked,
    }
}

#[test]
fn an_edit_of_one_page_reads_that_page_alone_at_20_pages_and_at_2000() {
    for count in [20, 2000] {
        let mut document = Document::of(count);
        let mut pane = opened(&document);
        let before = pane.work();
        assert_eq!(before.pages_read, count as u64, "{count}: every page once");
        let key = format!("p{}", count / 2);
        document.write(&key, &["one", "two", "three"]);
        pane.rebuilt(Some(&document), &PartChanges::of(PAGE, [key.as_str()]));
        assert_eq!(pane.threads, threads(&document), "{count}");
        assert_eq!(
            beyond(before, pane.work()),
            CommentsWork {
                pages_read: 1,
                pages_walked: 0
            },
            "{count} pages"
        );
        // A build that changed no page, and one that changed parts of another kind alone.
        let before = pane.work();
        pane.rebuilt(Some(&document), &PartChanges::default());
        pane.rebuilt(
            Some(&document),
            &PartChanges::of(PartKind("master"), ["p1"]),
        );
        assert_eq!(pane.work(), before, "{count}: no page read");
        assert_eq!(pane.threads, threads(&document), "{count}");
    }
}

#[test]
fn the_threads_are_the_documents_after_every_kind_of_edit() {
    let mut document = Document::of(6);
    let mut pane = opened(&document);
    let mut edit = |what: &str, changed: &[&str], change: &dyn Fn(&mut Document)| {
        change(&mut document);
        let changes = PartChanges::of(PAGE, changed.iter().copied());
        pane.rebuilt(Some(&document), &changes);
        assert_eq!(pane.threads, threads(&document), "{what}");
    };
    edit("a comment added", &["p2"], &|d| {
        d.write("p2", &["p2 a", "p2 b", "new"]);
    });
    edit("a page's last comment gone", &["p3"], &|d| {
        d.write("p3", &[])
    });
    edit("a page's first comment", &["p3"], &|d| {
        d.write("p3", &["again"]);
    });
    edit("two pages at once", &["p0", "p5"], &|d| {
        d.write("p0", &["first"]);
        d.write("p5", &["last", "last of all"]);
    });
    // A build names the pages it built anew, so a page taken out or moved names none.
    edit("a page in front taken out", &[], &|d| {
        d.list(|keys| {
            keys.remove(0);
        });
    });
    edit("two pages swapped", &[], &|d| {
        d.list(|keys| keys.swap(0, 3))
    });
    edit("a page added in front", &["n"], &|d| {
        d.write("n", &["n a"]);
        d.list(|keys| keys.insert(0, "n".to_owned()));
    });
    edit("a page moved and another edited", &["p2"], &|d| {
        d.write("p2", &["moved with"]);
        d.list(|keys| keys.swap(1, 2));
    });
    edit("a page with another key", &["other"], &|d| {
        d.write("other", &["keyed anew"]);
        d.list(|keys| keys[1] = "other".to_owned());
    });
    edit("a key given to two pages", &[], &|d| {
        d.list(|keys| keys[4] = keys[1].clone());
    });
    edit(
        "a comment on the page of a key two have",
        &["other"],
        &|d| {
            d.write("other", &["on both", "of them"]);
        },
    );
    edit("the key told apart again", &["p9"], &|d| {
        d.write("p9", &["apart"]);
        d.list(|keys| keys[4] = "p9".to_owned());
    });
    edit("a comment on the page told apart", &["p9"], &|d| {
        d.write("p9", &["its own"]);
    });
}

#[test]
fn the_thread_last_shown_stays_that_thread_while_its_page_holds_it() {
    let mut document = Document::of(5);
    let mut pane = opened(&document);
    let rebuilt = |pane: &mut CommentsPane, document: &Document, changed: &[&str]| {
        let changes = PartChanges::of(PAGE, changed.iter().copied());
        pane.rebuilt(Some(document), &changes);
    };
    pane.current = Some(5);
    assert_eq!(shown(&pane), Some("p2 b"));
    document.write("p1", &["p1 a", "p1 b", "p1 c"]);
    rebuilt(&mut pane, &document, &["p1"]);
    assert_eq!(shown(&pane), Some("p2 b"), "a comment added before it");
    document.write("p3", &[]);
    rebuilt(&mut pane, &document, &["p3"]);
    assert_eq!(shown(&pane), Some("p2 b"), "the comments after it gone");
    document.list(|keys| {
        keys.remove(0);
    });
    rebuilt(&mut pane, &document, &[]);
    assert_eq!(shown(&pane), Some("p2 b"), "a page in front taken out");
    document.list(|keys| keys.reverse());
    rebuilt(&mut pane, &document, &[]);
    assert_eq!(shown(&pane), Some("p2 b"), "its page moved");
    pane.rebuilt(Some(&document), &PartChanges::everything());
    assert_eq!(shown(&pane), Some("p2 b"), "every page read again");
    document.write("p2", &["p2 a"]);
    rebuilt(&mut pane, &document, &["p2"]);
    assert_eq!(pane.current, None, "the thread itself gone");
    pane.current = Some(1);
    let gone = pane.threads[1].key.clone();
    document.list(|keys| keys.retain(|key| *key != gone));
    rebuilt(&mut pane, &document, &[]);
    assert_eq!(pane.current, None, "its page gone");
}
