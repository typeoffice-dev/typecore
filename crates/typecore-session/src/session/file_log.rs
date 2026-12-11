//! The files a session changed, as a reader that keeps its own copy of them asks for
//! ([`Session::files_mark`], [`Session::files_changed_since`]): a reader takes a mark, and later
//! the paths changed since it, so it copies again only those files.
//!
//! **One edit.** An edit records the paths it touched once; a reader's question walks the
//! changes since its mark, not the document.
//!
//! Bound: the last [`FILE_LOG_CAPACITY`] changes; a mark older than them is answered with
//! `None`, and the reader copies every file again.

use std::collections::{BTreeSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};

use super::Session;

/// How many changes the log keeps.
pub const FILE_LOG_CAPACITY: usize = 64;

/// The next session's identity in this process.
static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

/// Where a reader of a session's files stands: the session, and the number of changes of its
/// files the reader has read. The default is a mark of no session: nothing is known of the
/// files changed since it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FilesMark {
    session: u64,
    changes: u64,
}

/// The changes of a session's files, each the paths it touched, newest last.
pub(super) struct FileLog {
    session: u64,
    changes: u64,
    recent: VecDeque<(u64, BTreeSet<String>)>,
}

impl FileLog {
    pub(super) fn new() -> Self {
        FileLog {
            session: NEXT_SESSION.fetch_add(1, Ordering::Relaxed),
            changes: 0,
            recent: VecDeque::new(),
        }
    }

    /// Records a change of the files at `touched`.
    pub(super) fn record(&mut self, touched: &BTreeSet<String>) {
        if touched.is_empty() {
            return;
        }
        self.changes += 1;
        if self.recent.len() == FILE_LOG_CAPACITY {
            self.recent.pop_front();
        }
        self.recent.push_back((self.changes, touched.clone()));
    }

    fn mark(&self) -> FilesMark {
        FilesMark {
            session: self.session,
            changes: self.changes,
        }
    }

    /// The paths changed after `mark`; `None` for a mark of another session or one older than
    /// the changes kept.
    fn since(&self, mark: FilesMark) -> Option<BTreeSet<&str>> {
        if mark.session != self.session || mark.changes > self.changes {
            return None;
        }
        let kept_from = self
            .recent
            .front()
            .map_or(self.changes + 1, |(change, _)| *change);
        if mark.changes + 1 < kept_from {
            return None;
        }
        Some(
            self.recent
                .iter()
                .filter(|(change, _)| *change > mark.changes)
                .flat_map(|(_, paths)| paths.iter().map(String::as_str))
                .collect(),
        )
    }
}

impl Session {
    /// The mark of the session's files as they stand now.
    #[must_use]
    pub fn files_mark(&self) -> FilesMark {
        self.file_log.mark()
    }

    /// The paths of the files changed (written, created or removed) since `mark`; `None` when
    /// they are not known: a mark of another session, or one older than the changes kept.
    #[must_use]
    pub fn files_changed_since(&self, mark: FilesMark) -> Option<BTreeSet<&str>> {
        self.file_log.since(mark)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|n| (*n).to_string()).collect()
    }

    #[test]
    fn a_mark_is_answered_with_the_paths_changed_after_it() {
        let mut log = FileLog::new();
        let start = log.mark();
        log.record(&paths(&["a.tsx"]));
        let middle = log.mark();
        log.record(&paths(&["b.tsx", "a.tsx"]));
        log.record(&BTreeSet::new());
        assert_eq!(log.since(start), Some(BTreeSet::from(["a.tsx", "b.tsx"])));
        assert_eq!(log.since(middle), Some(BTreeSet::from(["a.tsx", "b.tsx"])));
        assert_eq!(log.since(log.mark()), Some(BTreeSet::new()));
    }

    #[test]
    fn a_mark_older_than_the_log_or_of_another_session_is_not_answered() {
        let mut log = FileLog::new();
        let start = log.mark();
        for _ in 0..FILE_LOG_CAPACITY {
            log.record(&paths(&["a.tsx"]));
        }
        assert!(log.since(start).is_some(), "every change since it is kept");
        log.record(&paths(&["a.tsx"]));
        assert_eq!(log.since(start), None);
        assert_eq!(FileLog::new().since(log.mark()), None);
    }
}
