//! The comments pane (viewer.md 「메모 창」, D5, 「공용 패널」): a document's comment threads in
//! page order, with their authors, dates, anchored elements, text and replies, and the comment
//! being written in an app that writes comments. The product reads the threads of a page from its
//! document ([`CommentSource`]); a thread pressed shows its page and outlines the element it
//! points at for a moment.
//!
//! What one edit does through the pane: the build that carries it reads again only the threads of
//! the parts it changed, each found by its key, and leaves the others untouched
//! ([`CommentsPane::rebuilt`]). Only an edit of the list of pages itself (one added, taken out or
//! moved) goes through every page: the threads of the pages still there are kept and renumbered.
//! [`CommentsPane::work`] counts both.
//!
//! Bound: one thread for each comment of the build shown, read again when a build changes the
//! parts holding them; the outline is one box, released when its time passes.

use std::any::Any;
use std::collections::BTreeMap;
use std::mem;
use std::sync::Arc;
use std::time::Duration;

use egui::{Context, Ui};
use typecore_draw::Rect;
use typecore_l10n::{Args, DateTime, Localizer, ScreenText};
use typecore_registry::part::{PartChanges, PartKind};

use crate::PanelEnv;
use crate::keys::{
    PANELS_COMMENTS_AUTHOR_UNKNOWN, PANELS_COMMENTS_CANCEL, PANELS_COMMENTS_CLOSE,
    PANELS_COMMENTS_DELETE_REPLY, PANELS_COMMENTS_DELETE_THREAD, PANELS_COMMENTS_FIELD,
    PANELS_COMMENTS_NEW, PANELS_COMMENTS_NEXT, PANELS_COMMENTS_PANE_NAME, PANELS_COMMENTS_POST,
    PANELS_COMMENTS_POST_REPLY, PANELS_COMMENTS_PREVIOUS, PANELS_COMMENTS_REOPEN,
    PANELS_COMMENTS_REPLY_ACTIONS, PANELS_COMMENTS_REPLY_FIELD, PANELS_COMMENTS_RESOLVE,
    PANELS_COMMENTS_RESOLVED, PANELS_COMMENTS_THREAD_ACTIONS,
};
use crate::widgets::{
    CommentWriting, CommentsAnswer, CommentsList, DraftCard, ThreadCard, ThreadEdits,
};

/// How long the element a thread points at stays outlined after the thread is pressed, in
/// seconds of egui's input time.
pub const FLASH_SECONDS: f64 = 1.5;

/// One comment or reply as the pane shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    /// Its author's name, `None` when the document names no author for it.
    pub author: Option<String>,
    /// Its author's initials.
    pub initials: Option<String>,
    /// When it was written, as the document writes it.
    pub date: Option<DateTime>,
    /// Its text.
    pub text: String,
}

/// One comment thread of a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Thread {
    /// The page, from 0.
    pub page: usize,
    /// The key of the page's part, which a build keeps the thread by.
    pub key: String,
    /// The comment opening the thread.
    pub comment: Note,
    /// The replies, in the order written.
    pub replies: Vec<Note>,
    /// Whether the thread is resolved (or closed): folded and dimmed.
    pub resolved: bool,
    /// The document's id of the element the comment points at, if it points at one.
    pub element: Option<i64>,
}

/// Where the pane reads a document's comment threads: its pages, in order, by their parts' keys,
/// and the threads of each.
pub trait CommentSource {
    /// The kind of the parts the pages are built as.
    fn kind(&self) -> PartKind;

    /// The document's list of pages: the one value shared by every build that keeps each page
    /// where it stands, and another once a page was added, taken out, moved or keyed anew.
    /// `None` where a key names more than one page, so that no page can be told by its key.
    fn pages(&self) -> Option<Arc<dyn Any + Send + Sync>>;

    /// The first page whose part is keyed `key`; `None` for a key no page has.
    fn page_of(&self, key: &str) -> Option<usize>;

    /// The keys of the pages' parts, in page order.
    fn keys(&self) -> Vec<&str>;

    /// The comment threads of the page at `page`, in the order the document holds them.
    fn threads_of(&self, page: usize) -> Vec<Thread>;
}

/// The comment threads of every page of `source`, page by page.
#[must_use]
pub fn threads(source: &dyn CommentSource) -> Vec<Thread> {
    (0..source.keys().len())
        .flat_map(|page| source.threads_of(page))
        .collect()
}

/// What following the builds cost a comments pane, counted since it was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CommentsWork {
    /// Pages whose threads were read from the document.
    pub pages_read: u64,
    /// Pages gone through to find which threads stay, the list of pages having changed.
    pub pages_walked: u64,
}

/// What the comments pane keeps between frames.
#[derive(Debug, Default)]
pub struct CommentsPane {
    /// Whether the pane is open (the status bar's 「메모」 on).
    pub open: bool,
    /// The threads of the build shown.
    pub threads: Vec<Thread>,
    /// The thread last pressed or stepped to.
    pub current: Option<usize>,
    /// Whether the pane scrolls the current thread's card into view at the next frame it draws,
    /// as it does when the thread is chosen outside the pane (a marker on the page).
    pub reveal: bool,
    /// The element outlined on its page, and the input time it goes at.
    pub flash: Option<(usize, Rect, Option<f64>)>,
    /// The comment being written, in an app that writes comments.
    pub draft: Option<CommentDraft>,
    /// The reply being written to the thread selected, in an app that edits comments.
    pub reply: String,
    /// The list of pages the threads were read by ([`CommentSource::pages`]).
    pages: Option<Arc<dyn Any + Send + Sync>>,
    work: CommentsWork,
}

/// A comment being written: the page it goes on, its words so far, and whether its field takes
/// the keyboard at the next frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommentDraft {
    pub page: usize,
    pub text: String,
    pub focus: bool,
}

/// Who writes the comments of an app that writes them: the author a new comment's card names.
#[derive(Clone, Copy, Debug)]
pub struct CommentWriter<'a> {
    pub author: &'a str,
    pub initials: Option<&'a str>,
}

impl CommentsPane {
    /// The box outlined on the page at `page`, if any.
    #[must_use]
    pub fn flash_on(&self, page: usize) -> Option<Rect> {
        self.flash
            .as_ref()
            .filter(|(p, _, _)| *p == page)
            .map(|(_, r, _)| *r)
    }

    /// What following the builds cost so far.
    #[must_use]
    pub fn work(&self) -> CommentsWork {
        self.work
    }

    /// After a build that changed `changes`: the threads of the pages it changed are read again
    /// from `source`, the others kept, each at the page it stands on now. The thread last shown
    /// stays the one at its place on its page; it is none once its page holds no such thread.
    pub fn rebuilt(&mut self, source: Option<&dyn CommentSource>, changes: &PartChanges) {
        let Some(source) = source else {
            *self = CommentsPane {
                open: self.open,
                draft: self.draft.take(),
                work: self.work,
                ..CommentsPane::default()
            };
            return;
        };
        let pages = source.pages();
        let before = mem::replace(&mut self.pages, pages.clone());
        let stand = match (&before, &pages) {
            (Some(before), Some(pages)) => Arc::ptr_eq(before, pages),
            _ => false,
        };
        if stand && changes.is_empty() {
            return;
        }
        let shown = self.shown_at();
        if changes.all || before.is_none() || pages.is_none() {
            self.work.pages_read += source.keys().len() as u64;
            self.threads = threads(source);
        } else if stand {
            for key in changes.keys(source.kind()) {
                if let Some(page) = source.page_of(key) {
                    self.read_page(source, page);
                }
            }
        } else {
            self.follow_pages(source, changes);
        }
        self.current = shown.and_then(|(key, at)| self.place(source.page_of(&key)?, at));
        self.flash = None;
    }

    /// Reads the threads of the page at `page` again, every other page's left as they stand.
    fn read_page(&mut self, source: &dyn CommentSource, page: usize) {
        self.work.pages_read += 1;
        let from = self.first_on(page);
        let to = self.first_on(page + 1);
        self.threads.splice(from..to, source.threads_of(page));
    }

    /// Follows a change of the list of pages: the threads of a page still there are kept and
    /// renumbered to where it stands now, and those of a page `changes` names are read.
    fn follow_pages(&mut self, source: &dyn CommentSource, changes: &PartChanges) {
        let kind = source.kind();
        let mut kept: BTreeMap<String, Vec<Thread>> = BTreeMap::new();
        for thread in mem::take(&mut self.threads) {
            kept.entry(thread.key.clone()).or_default().push(thread);
        }
        for (page, key) in source.keys().into_iter().enumerate() {
            self.work.pages_walked += 1;
            if changes.contains(kind, key) {
                self.work.pages_read += 1;
                self.threads.extend(source.threads_of(page));
            } else if let Some(threads) = kept.remove(key) {
                self.threads
                    .extend(threads.into_iter().map(|t| Thread { page, ..t }));
            }
        }
    }

    /// The place in [`Self::threads`] of the first thread standing on `page` or after it.
    fn first_on(&self, page: usize) -> usize {
        self.threads.partition_point(|t| t.page < page)
    }

    /// Where the thread last shown stands: the key of its page and its place among the page's
    /// threads.
    fn shown_at(&self) -> Option<(String, usize)> {
        let at = self.current?;
        let thread = self.threads.get(at)?;
        Some((thread.key.clone(), at - self.first_on(thread.page)))
    }

    /// The place in [`Self::threads`] of the thread `at` of those on `page`, when it has one.
    fn place(&self, page: usize, at: usize) -> Option<usize> {
        let i = self.first_on(page) + at;
        (self.threads.get(i)?.page == page).then_some(i)
    }

    /// Starts writing a comment on the page at `page`: the pane opens with the new comment's
    /// card at its top, its field taking the keyboard. A comment already being written keeps its
    /// words and moves to `page`.
    pub fn start(&mut self, page: usize) {
        self.open = true;
        let draft = self.draft.get_or_insert_with(CommentDraft::default);
        draft.page = page;
        draft.focus = true;
    }

    /// The thread after the one last shown, or the one before it; `None` without threads.
    #[must_use]
    pub fn step(&self, forward: bool) -> Option<usize> {
        let n = self.threads.len();
        if n == 0 {
            return None;
        }
        Some(match (self.current, forward) {
            (None, _) => 0,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        })
    }

    /// Starts the outline's time on its first frame at `now` and lets it go when its time
    /// passes, asking `ctx` for the frame that does; whether it was let go.
    pub fn follow_flash(&mut self, now: f64, ctx: &Context) -> bool {
        let Some((_, _, until)) = &mut self.flash else {
            return false;
        };
        let until = *until.get_or_insert(now + FLASH_SECONDS);
        if now >= until {
            self.flash = None;
            true
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64(until - now));
            false
        }
    }
}

/// The name a note's author is shown by: as the document writes it, or the line for an author
/// the document does not name.
#[must_use]
pub fn author_name(l10n: &Localizer, note: &Note) -> String {
    match &note.author {
        Some(name) => name.clone(),
        None => l10n
            .text(PANELS_COMMENTS_AUTHOR_UNKNOWN)
            .as_str()
            .to_owned(),
    }
}

/// Where the product says a thread and a comment being written stand, in its words.
pub struct CommentPlaces<'p> {
    /// Where a thread stands: its page and the element it points at.
    pub thread: &'p dyn Fn(&Thread) -> ScreenText,
    /// Where the comment being written on a page goes.
    pub page: &'p dyn Fn(usize) -> ScreenText,
}

/// The pane's header (when `header`), its 「이전」 · 「다음」 and the threads' cards, for an app
/// that writes comments (`writer`) 「새 메모」 and the card of the comment being written, and for
/// one that edits them (`edits`) the edit commands of the thread selected ([`ThreadEdits`]);
/// what was pressed. A viewer, which reads comments only, draws none of them.
pub fn comments_list(
    ui: &mut Ui,
    pane: &mut CommentsPane,
    env: &PanelEnv<'_>,
    header: bool,
    writer: Option<CommentWriter<'_>>,
    edits: bool,
    places: &CommentPlaces<'_>,
) -> Option<CommentsAnswer> {
    let l10n = env.l10n;
    let cards: Vec<ThreadCard> = pane
        .threads
        .iter()
        .map(|t| {
            let date = |note: &Note| note.date.as_ref().map(|d| l10n.date_time(d));
            let mut when = date(&t.comment);
            if t.resolved {
                when = Some(l10n.text_with(
                    PANELS_COMMENTS_RESOLVED,
                    &Args::new().text(
                        "date",
                        when.map(|w| w.as_str().to_owned()).unwrap_or_default(),
                    ),
                ));
            }
            ThreadCard {
                author: author_name(l10n, &t.comment),
                initials: t.comment.initials.clone(),
                when,
                place: (places.thread)(t),
                text: t.comment.text.clone(),
                replies: t
                    .replies
                    .iter()
                    .map(|r| (author_name(l10n, r), date(r), r.text.clone()))
                    .collect(),
                resolved: t.resolved,
            }
        })
        .collect();
    let mut list = CommentsList::new(
        env.look,
        l10n.text(PANELS_COMMENTS_PANE_NAME),
        l10n.text(PANELS_COMMENTS_CLOSE),
        [
            l10n.text(PANELS_COMMENTS_PREVIOUS),
            l10n.text(PANELS_COMMENTS_NEXT),
        ],
        &cards,
        pane.current,
    )
    .reveal(mem::take(&mut pane.reveal));
    if let Some(writer) = writer {
        let draft = pane.draft.as_mut().map(|d| DraftCard {
            author: writer.author.to_owned(),
            initials: writer.initials.map(str::to_owned),
            place: (places.page)(d.page),
            text: &mut d.text,
            field: l10n.text(PANELS_COMMENTS_FIELD),
            post: l10n.text(PANELS_COMMENTS_POST),
            cancel: l10n.text(PANELS_COMMENTS_CANCEL),
            focus: mem::take(&mut d.focus),
        });
        list = list.writing(CommentWriting {
            new_comment: l10n.text(PANELS_COMMENTS_NEW),
            draft,
        });
    }
    if edits {
        list = list.edits(ThreadEdits {
            thread_actions: l10n.text(PANELS_COMMENTS_THREAD_ACTIONS),
            resolve: l10n.text(PANELS_COMMENTS_RESOLVE),
            delete_thread: l10n.text(PANELS_COMMENTS_DELETE_THREAD),
            reply_actions: l10n.text(PANELS_COMMENTS_REPLY_ACTIONS),
            delete_reply: l10n.text(PANELS_COMMENTS_DELETE_REPLY),
            reopen: l10n.text(PANELS_COMMENTS_REOPEN),
            reply_field: l10n.text(PANELS_COMMENTS_REPLY_FIELD),
            post_reply: l10n.text(PANELS_COMMENTS_POST_REPLY),
            reply: &mut pane.reply,
        });
    }
    let answer = match header {
        true => list.show(ui),
        false => list.headless().show(ui),
    };
    // The reply written belongs to the thread it was written to.
    if let Some(CommentsAnswer::Thread(i)) = answer
        && pane.current != Some(i)
    {
        pane.reply.clear();
    }
    answer
}

#[cfg(test)]
mod tests;
