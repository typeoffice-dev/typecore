//! Undo and redo: the history of source changes.
//!
//! Edits from the screen, from agents and changes made to the files from outside go into the
//! same history. Every entry holds the changes that undo it, so undoing an entry applies them
//! and pushes their own inverses as the entry redo applies.
//!
//! One operation is one step (interactions.md 「원칙」, 「한 번의 조작은 실행 취소 한 단계다」): a
//! typed run, the letters typed one after another into the same text, extends its open entry
//! instead of recording one per letter, a run of deletions is a step of its own, and an agent
//! edit that changes several elements is one entry whose parts can each be reverted on their
//! own (agents-ui.md 「요소별 되돌리기」). Text an input method composed is one step for each
//! text the composition showed ([`History::record_composed`]): an undo takes one jamo of a
//! Hangul syllable back, as PowerPoint does.
//!
//! Bound: the history holds at most [`History::limit`] bytes, counting each entry's change
//! text and the memory the entry itself takes ([`Entry::size`]), so a step that changes one
//! letter is counted too. When an entry would pass the limit, the oldest undo entries are
//! dropped first; the redo entries are dropped by every new entry, as they no longer follow
//! from the sources.

use std::collections::BTreeSet;
use std::fmt;
use std::mem;
use std::ops::Range;
use std::time::Duration;

use typecore_doc::Sources;

use crate::patch::{PatchError, SourcePatch};

mod composed;

pub use composed::{ComposedStep, ComposedText, ComposedWords, Mark, Taken};

/// The bytes a history holds by default.
pub const HISTORY_LIMIT: usize = 32 << 20;

/// One change to the document's files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// A range of a text source replaced.
    Patch(SourcePatch),
    /// A file set to these bytes, or removed (`None`): a file that is not text, or one that
    /// was added or removed.
    Write {
        file: String,
        bytes: Option<Vec<u8>>,
    },
}

impl Change {
    /// The change between a file's bytes before and after: the smallest patch when both are
    /// text, the new bytes otherwise. `None` when nothing changed.
    pub fn between(file: &str, old: Option<&[u8]>, new: Option<&[u8]>) -> Option<Change> {
        if old == new {
            return None;
        }
        if let (Some(old), Some(new)) = (old, new)
            && let (Ok(old), Ok(new)) = (std::str::from_utf8(old), std::str::from_utf8(new))
        {
            return SourcePatch::between(file, old, new).map(Change::Patch);
        }
        Some(Change::Write {
            file: file.to_string(),
            bytes: new.map(<[u8]>::to_vec),
        })
    }

    /// The file the change is to.
    pub fn file(&self) -> &str {
        match self {
            Change::Patch(p) => &p.file,
            Change::Write { file, .. } => file,
        }
    }

    /// Applies the change and returns the change that undoes it.
    pub fn apply(&self, files: &mut Sources) -> Result<Change, PatchError> {
        match self {
            Change::Patch(p) => p.apply(files).map(Change::Patch),
            Change::Write { file, bytes } => {
                let before = match bytes {
                    Some(b) => files.insert(file, b.clone()),
                    None => files.remove(file),
                }
                .map_err(PatchError::Unreadable)?;
                Ok(Change::Write {
                    file: file.clone(),
                    bytes: before,
                })
            }
        }
    }

    /// The bytes the change holds, which the history's bound counts.
    fn size(&self) -> usize {
        match self {
            Change::Patch(p) => p.text.len() + p.file.len(),
            Change::Write { file, bytes } => file.len() + bytes.as_ref().map_or(0, Vec::len),
        }
    }
}

/// The pause between two typed letters that ends a typed run: a shorter one keeps them in it.
/// PowerPoint 16.114 keeps a pause of 1.5 s and ends the run at 2.0 s.
pub const TYPING_PAUSE: Duration = Duration::from_secs(2);

/// Where an entry of the history came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// An edit made through the session.
    Edit,
    /// A change made to the files from outside, which the file watch reported.
    External,
    /// An edit an agent made, by the agent's name.
    Agent { name: String },
    /// The part of an agent's edit that changed one element, reverted on its own.
    Revert { agent: String, element: String },
    /// An edit made through the session that the app tells by words of its own in the history:
    /// what was put back, and from where.
    Named { name: String },
}

/// The changes of an entry that belong to one element an agent edit changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// The element, by its identifier from provenance.
    pub element: String,
    /// Indices into the entry's changes.
    pub changes: Vec<usize>,
}

/// A step of the history: the changes that undo it, in the order they apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub origin: Origin,
    pub changes: Vec<Change>,
    /// The elements an agent edit changed, each with its changes; empty for other entries.
    pub parts: Vec<Part>,
    /// Where the step's text stands in the words it was composed into; none for a step that
    /// is no step of a composition.
    pub mark: Option<Mark>,
}

/// The patches of an agent edit that change one element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementPatches {
    /// The element, by its identifier from provenance.
    pub element: String,
    pub patches: Vec<SourcePatch>,
}

/// Why the part of an entry could not be reverted on its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PartError {
    /// No undo entry at this depth, or no part or change at this index.
    Missing,
    /// A change of another part, or a later step, touched the same text or wrote the file, so
    /// the part's text cannot be told apart from it.
    Overlap { file: String },
}

impl fmt::Display for PartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PartError::Missing => write!(f, "the history has no such part"),
            PartError::Overlap { file } => {
                write!(f, "another change in {file} touches the part's text")
            }
        }
    }
}

impl std::error::Error for PartError {}

/// What reverts a part of a step whose text later steps touched.
#[derive(Debug, Clone, PartialEq)]
pub struct OverLater {
    /// The patches on the files held now, in the order they apply.
    pub changes: Vec<Change>,
    /// The later steps that touched the part's text, which lose what they made of it: how many
    /// steps back each is, the earliest first.
    pub lost: Vec<usize>,
}

impl Entry {
    /// The files the entry changes.
    pub fn files(&self) -> BTreeSet<String> {
        self.changes.iter().map(|c| c.file().to_string()).collect()
    }

    /// The bytes the entry holds, which the history's bound counts: its change text and
    /// paths, and the memory of the entry, of each change and of its mark, so a step of one
    /// letter is not counted as that letter alone.
    pub fn size(&self) -> usize {
        let changes: usize = self.changes.iter().map(Change::size).sum();
        let mark = self.mark.as_ref().map_or(0, |m| m.key.len());
        size_of::<Entry>() + self.changes.len() * size_of::<Change>() + changes + mark
    }

    /// Applies the entry's changes and returns the entry that reverses it. When a change
    /// fails, the ones applied before it are reversed and the files are as they were.
    pub fn apply(&self, files: &mut Sources) -> Result<Entry, PatchError> {
        let mut inverse = Vec::with_capacity(self.changes.len());
        for change in &self.changes {
            match change.apply(files) {
                Ok(back) => inverse.push(back),
                Err(e) => {
                    // Put back what was applied so the files stay as they were.
                    for back in inverse.iter().rev() {
                        back.apply(files)?;
                    }
                    return Err(e);
                }
            }
        }
        inverse.reverse();
        // The inverse holds the same changes in reverse order.
        let last = self.changes.len().saturating_sub(1);
        let parts = self
            .parts
            .iter()
            .map(|p| Part {
                element: p.element.clone(),
                changes: p.changes.iter().map(|i| last - i).collect(),
            })
            .collect();
        Ok(Entry {
            origin: self.origin.clone(),
            changes: inverse,
            parts,
            mark: self.mark.clone(),
        })
    }

    /// The changes with their indices, in the order the edits they undo were made.
    fn edits(&self) -> impl DoubleEndedIterator<Item = (usize, &Change)> {
        self.changes.iter().enumerate().rev()
    }
}

/// One typed edit, as the history tells a typed run by it.
#[derive(Debug, Clone, Copy)]
pub struct Typing<'a> {
    /// The text the edit goes into, by its identifier from provenance.
    pub node: &'a str,
    /// The file its patches write.
    pub file: &'a str,
    /// Where the edit continues from, in the file before it: the start of the typed text, or
    /// the end of the letters a Backspace deleted. A typed run is extended when it is the
    /// run's caret.
    pub from: usize,
    /// Where the next letter goes, in the file the edit wrote.
    pub caret: usize,
    /// Whether the edit deletes letters and types none.
    pub deletes: bool,
    /// When it was typed.
    pub at: Duration,
}

/// The typed run an entry on top of the undo stack is open for.
#[derive(Debug, Clone)]
struct Run {
    /// The text the letters go into, by its identifier from provenance.
    node: String,
    file: String,
    /// Where the next letter goes: the end of the text the last letter inserted.
    caret: usize,
    /// When the last letter was typed.
    at: Duration,
    /// Whether the run deletes letters (Backspace, Delete) or types them: a run is of one
    /// kind, as PowerPoint's is.
    deletes: bool,
}

/// Names a step of one history for as long as the history holds it: undone and made again, it
/// keeps its name, and no later step is given it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StepId(u64);

/// The undo and redo stacks.
#[derive(Debug, Clone)]
pub struct History {
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    /// The names of the undo and of the redo entries, each at its entry's place.
    undo_ids: Vec<StepId>,
    redo_ids: Vec<StepId>,
    /// The name the next step gets.
    next: u64,
    /// The typed run the top undo entry is open for.
    run: Option<Run>,
    /// Whether the last change of the stacks was an undo (true) or a redo (false); none after
    /// anything else.
    taken: Option<bool>,
    /// What takes back the changes the next step is made over ([`History::take_in`]).
    under: Vec<Change>,
    /// The bytes the stacks may hold together.
    limit: usize,
}

impl Default for History {
    fn default() -> Self {
        History::new(HISTORY_LIMIT)
    }
}

impl History {
    pub fn new(limit: usize) -> Self {
        History {
            undo: Vec::new(),
            redo: Vec::new(),
            undo_ids: Vec::new(),
            redo_ids: Vec::new(),
            next: 0,
            run: None,
            taken: None,
            under: Vec::new(),
            limit,
        }
    }

    /// Records the changes that undo a step just taken.
    /// The entry is a step of its own: it ends the open typed run.
    pub fn record(&mut self, entry: Entry) {
        self.run = None;
        self.taken = None;
        if entry.changes.is_empty() && self.under.is_empty() {
            return;
        }
        self.redo.clear();
        self.redo_ids.clear();
        self.push(entry);
        self.trim();
    }

    /// The next step recorded is made over changes that are no step of their own: `back` takes
    /// them back, in the order it applies, after the step's own inverse, so one undo takes back
    /// the step and what it was made over.
    pub fn take_in(&mut self, back: Vec<Change>) {
        self.under = back;
    }

    /// Puts `entry` on the undo stack under a name of its own, with what takes back the changes it
    /// was made over.
    fn push(&mut self, mut entry: Entry) {
        entry.changes.append(&mut self.under);
        self.undo.push(entry);
        self.undo_ids.push(StepId(self.next));
        self.next += 1;
    }

    /// Records the change that undoes one typed letter (or a deleted one): `typed` is the
    /// patch just applied, into the text `node` at time `at`. It extends the open typed run
    /// when it goes into the same text, at the caret the run left, less than [`TYPING_PAUSE`]
    /// after the last letter, and is of the run's kind (typed letters extend a run of typed
    /// letters, letters deleted with Backspace a run of deletions); otherwise it opens a new run
    /// as an entry of its own. A letter deleted after the caret (Delete) is one step each.
    pub fn record_typed(
        &mut self,
        back: SourcePatch,
        typed: &SourcePatch,
        node: &str,
        at: Duration,
    ) {
        let deletes = typed.text.is_empty() && !typed.range.is_empty();
        let typing = Typing {
            node,
            file: &typed.file,
            // One character on from the run's caret: a letter typed at it, or the letter
            // before it deleted (Backspace). A letter deleted after it (Delete) leaves the
            // caret where it was and is a step of its own, as in PowerPoint.
            from: if deletes {
                typed.range.end
            } else {
                typed.range.start
            },
            caret: typed.range.start + typed.text.len(),
            deletes,
            at,
        };
        self.record_typing(vec![back], &typing);
    }

    /// Records the changes that undo one typed edit written as several patches of one file (a
    /// paragraph break, which writes the paragraph's tags around the caret): `backs` undo the
    /// patches in the order they were applied. The edit extends the open typed run as a typed
    /// letter does ([`History::record_typed`]) when it continues from the run's caret
    /// (`typing.from`), and leaves the run's caret at `typing.caret`, where the next letter
    /// goes in the file the patches wrote. PowerPoint keeps letters typed before and after a
    /// Return in one step (measured on 16.114: ab, Return, cd is one undo).
    pub fn record_typing(&mut self, backs: Vec<SourcePatch>, typing: &Typing<'_>) {
        let Typing {
            node,
            file,
            from,
            caret,
            deletes,
            at,
        } = *typing;
        let extends = self.run.as_ref().is_some_and(|run| {
            run.node == node
                && run.file == file
                && run.deletes == deletes
                && from == run.caret
                && at >= run.at
                && at - run.at < TYPING_PAUSE
        }) && self.redo.is_empty()
            && !self.undo.is_empty();
        // Undo applies the newest edit's inverse first, and an edit's patches back to front.
        let mut backs = backs;
        backs.reverse();
        if extends {
            self.taken = None;
            let top = self.undo.last_mut().expect("an open run has its entry");
            // A typed run that goes on from a composition's space is no step of the composition.
            top.mark = None;
            match (top.changes.first_mut(), backs.as_slice()) {
                (Some(Change::Patch(first)), [back])
                    if !deletes
                        && first.file == back.file
                        && back.range.start == first.range.end
                        && back.text.is_empty() =>
                {
                    first.range.end = back.range.end;
                }
                // The letter before the ones the run deleted (Backspace).
                (Some(Change::Patch(first)), [back])
                    if deletes
                        && first.file == back.file
                        && first.range.is_empty()
                        && back.range.start + back.text.len() == first.range.start =>
                {
                    first.range = back.range.clone();
                    first.text.insert_str(0, &back.text);
                }
                _ => {
                    top.changes
                        .splice(0..0, backs.into_iter().map(Change::Patch));
                }
            }
            self.trim();
        } else {
            self.record(Entry {
                origin: Origin::Edit,
                changes: backs.into_iter().map(Change::Patch).collect(),
                parts: Vec::new(),
                mark: None,
            });
        }
        if self.undo.is_empty() {
            return;
        }
        self.run = Some(Run {
            node: node.to_string(),
            file: file.to_string(),
            caret,
            at,
            deletes,
        });
    }

    /// Ends the open typed run, so the next letter starts a step of its own: the caret moved,
    /// or the text lost focus.
    pub fn break_run(&mut self) {
        self.run = None;
    }

    /// Whether a typed run is open: the text it goes into, while letters still extend it.
    pub fn typing(&self) -> Option<&str> {
        self.run.as_ref().map(|r| r.node.as_str())
    }

    /// Where the next letter of the typed run open at `now` goes: its file and the byte in it.
    /// None once no letter was typed for [`TYPING_PAUSE`].
    pub fn typing_at(&self, now: Duration) -> Option<(&str, usize)> {
        let run = self.run.as_ref()?;
        (now.saturating_sub(run.at) < TYPING_PAUSE).then_some((run.file.as_str(), run.caret))
    }

    /// The changes that revert one part of the undo entry `depth` steps back (0 is the
    /// latest), as patches on the files held now, in the order they apply: each part's text
    /// put back as it was before the entry, the other parts and every later step kept.
    ///
    /// # Errors
    ///
    /// What [`History::revert_change`] refuses of one of the part's changes.
    pub fn revert_part(&self, depth: usize, part: usize) -> Result<Vec<Change>, PartError> {
        let entry = &self.undo[self.stands_at(depth)?];
        let chosen = entry.parts.get(part).ok_or(PartError::Missing)?;
        let mut reverts = chosen
            .changes
            .iter()
            .map(|&change| self.revert_change(depth, change))
            .collect::<Result<Vec<_>, _>>()?;
        // From the end of each file backwards, so an applied patch moves no range after it.
        reverts.sort_by(|a, b| match (a, b) {
            (Change::Patch(a), Change::Patch(b)) => {
                a.file.cmp(&b.file).then(b.range.start.cmp(&a.range.start))
            }
            _ => a.file().cmp(b.file()),
        });
        Ok(reverts)
    }

    /// The change that reverts the change at `change` of the undo entry `depth` steps back (0
    /// is the latest) alone, on the files held now: a patch at the text the edit put there,
    /// wherever the edits made since moved it, with the text that stood before the edit.
    ///
    /// # Errors
    ///
    /// [`PartError::Missing`] for no such change, [`PartError::Overlap`] when an edit made
    /// since touched its text, or the file of one that wrote it whole.
    pub fn revert_change(&self, depth: usize, change: usize) -> Result<Change, PartError> {
        let index = self.stands_at(depth)?;
        let entry = &self.undo[index];
        let back = entry.changes.get(change).ok_or(PartError::Missing)?;
        // The edits made after it: the entry's own, then the later steps'.
        let later = self.undo[index + 1..].iter().flat_map(Entry::edits);
        let mut later = entry
            .edits()
            .filter(|(i, _)| *i < change)
            .chain(later)
            .map(|(_, edit)| edit);
        let touched = || PartError::Overlap {
            file: back.file().to_string(),
        };
        let Change::Patch(patch) = back else {
            // A written file is reverted whole, so nothing after it may touch the file.
            return match later.any(|edit| edit.file() == back.file()) {
                true => Err(touched()),
                false => Ok(back.clone()),
            };
        };
        // `patch.range` is the edit's text in the files right after it; follow it through
        // every edit made since.
        let range = later
            .try_fold(patch.range.clone(), |range, edit| {
                follow(&patch.file, range, edit)
            })
            .ok_or_else(touched)?;
        Ok(Change::Patch(SourcePatch {
            range,
            ..patch.clone()
        }))
    }

    /// The changes that revert one part of the undo entry `depth` steps back as
    /// [`History::revert_part`] does, and what the later steps made of its text with it: the
    /// text those touched is as it was before the entry too.
    ///
    /// # Errors
    ///
    /// [`PartError::Missing`] for no such part, [`PartError::Overlap`] when another part of the
    /// entry touches its text, or a change that wrote a whole file touches the part's.
    pub fn revert_part_over(&self, depth: usize, part: usize) -> Result<OverLater, PartError> {
        let index = self.stands_at(depth)?;
        let entry = &self.undo[index];
        let chosen = entry.parts.get(part).ok_or(PartError::Missing)?;
        let mut spans = Vec::new();
        let mut whole = Vec::new();
        for &change in &chosen.changes {
            // The entry's edits made after this one, which move it as any edit does.
            let mut after = entry.edits().filter(|(i, _)| *i < change);
            match entry.changes.get(change).ok_or(PartError::Missing)? {
                Change::Patch(patch) => {
                    let range = after.try_fold(patch.range.clone(), |range, (_, edit)| {
                        follow(&patch.file, range, edit)
                    });
                    let range = range.ok_or_else(|| PartError::Overlap {
                        file: patch.file.clone(),
                    })?;
                    spans.push(SourcePatch {
                        range,
                        ..patch.clone()
                    });
                }
                write => {
                    let later = self.undo[index + 1..].iter().flat_map(Entry::edits);
                    if after
                        .chain(later)
                        .any(|(_, edit)| edit.file() == write.file())
                    {
                        return Err(PartError::Overlap {
                            file: write.file().to_string(),
                        });
                    }
                    whole.push(write.clone());
                }
            }
        }
        let mut lost = Vec::new();
        for (depth, later) in self.undo[index + 1..].iter().rev().enumerate().rev() {
            for (_, edit) in later.edits() {
                if widen(&mut spans, edit)? && lost.last() != Some(&depth) {
                    lost.push(depth);
                }
            }
        }
        // From the end of each file backwards, so an applied patch moves no range after it.
        spans.sort_by(|a, b| {
            let files = a.file.cmp(&b.file);
            files.then(b.range.start.cmp(&a.range.start))
        });
        let changes = spans.into_iter().map(Change::Patch).chain(whole);
        Ok(OverLater {
            changes: changes.collect(),
            lost,
        })
    }

    /// Where the undo entry `depth` steps back stands.
    fn stands_at(&self, depth: usize) -> Result<usize, PartError> {
        let index = self.undo.len().checked_sub(depth + 1);
        index.ok_or(PartError::Missing)
    }

    /// Undoes the latest step on `files` and returns the files it changed, or `None` when
    /// there is no step to undo.
    pub fn undo(&mut self, files: &mut Sources) -> Result<Option<BTreeSet<String>>, PatchError> {
        Ok(self.undo_step(files, false)?.map(|(step, _)| step.files()))
    }

    /// [`History::undo`], returning the entry applied, whose changes took the step back, and
    /// when it is `told` to a recorder the changes that reverse them, none otherwise.
    pub(crate) fn undo_step(
        &mut self,
        files: &mut Sources,
        told: bool,
    ) -> Result<Option<(Entry, Vec<Change>)>, PatchError> {
        self.run = None;
        let Some(entry) = self.undo.pop() else {
            return Ok(None);
        };
        match entry.apply(files) {
            Ok(back) => {
                let reverse = if told {
                    back.changes.clone()
                } else {
                    Vec::new()
                };
                self.redo.push(back);
                self.redo_ids.extend(self.undo_ids.pop());
                self.taken = Some(true);
                Ok(Some((entry, reverse)))
            }
            Err(e) => {
                self.undo.push(entry);
                Err(e)
            }
        }
    }

    /// Redoes the latest undone step on `files` and returns the files it changed, or `None`
    /// when there is no step to redo.
    pub fn redo(&mut self, files: &mut Sources) -> Result<Option<BTreeSet<String>>, PatchError> {
        Ok(self.redo_step(files, false)?.map(|(step, _)| step.files()))
    }

    /// [`History::redo`], returning the entry applied, whose changes made the step again, and
    /// when it is `told` to a recorder the changes that reverse them, none otherwise.
    pub(crate) fn redo_step(
        &mut self,
        files: &mut Sources,
        told: bool,
    ) -> Result<Option<(Entry, Vec<Change>)>, PatchError> {
        self.run = None;
        let Some(entry) = self.redo.pop() else {
            return Ok(None);
        };
        match entry.apply(files) {
            Ok(back) => {
                let reverse = if told {
                    back.changes.clone()
                } else {
                    Vec::new()
                };
                self.undo.push(back);
                self.undo_ids.extend(self.redo_ids.pop());
                self.taken = Some(false);
                self.trim();
                Ok(Some((entry, reverse)))
            }
            Err(e) => {
                self.redo.push(entry);
                Err(e)
            }
        }
    }

    /// Drops every step: what came before a change that cannot be undone no longer follows
    /// from the sources.
    pub fn clear(&mut self) {
        self.run = None;
        self.taken = None;
        self.under.clear();
        self.undo.clear();
        self.redo.clear();
        self.undo_ids.clear();
        self.redo_ids.clear();
    }

    /// Sets the bytes the stacks may hold, dropping the oldest undo steps past it.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
        self.trim();
    }

    /// The bytes the stacks may hold.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// The undo entries, the latest last.
    pub fn entries(&self) -> &[Entry] {
        &self.undo
    }

    /// The names of the undo entries, the latest last: each at the place of its entry in
    /// [`History::entries`].
    pub fn steps(&self) -> &[StepId] {
        &self.undo_ids
    }

    /// The steps undo and redo can take.
    pub fn depth(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }

    /// The bytes held, as [`Entry::size`] counts them.
    pub fn size(&self) -> usize {
        self.undo.iter().chain(&self.redo).map(Entry::size).sum()
    }

    fn trim(&mut self) {
        let mut size = self.size();
        let mut drop = 0;
        while size > self.limit && drop < self.undo.len() {
            size -= self.undo[drop].size();
            drop += 1;
        }
        self.undo.drain(..drop);
        self.undo_ids.drain(..drop);
        if self.undo.is_empty() {
            self.run = None;
        }
    }
}

/// Where `range`, text of `file` before `edit`, lies after it; `None` when the edit touches it or
/// writes the file whole. An edit to another file leaves it where it is. `edit` is the change that
/// undoes an edit, so its range is the edit's new text and its text the replaced one.
fn follow(file: &str, range: Range<usize>, edit: &Change) -> Option<Range<usize>> {
    if edit.file() != file {
        return Some(range);
    }
    let Change::Patch(back) = edit else {
        return None;
    };
    // The edit in the files before it: `start..start + back.text.len()` became `back.range`.
    let start = back.range.start;
    let old_end = start + back.text.len();
    if range.end <= start {
        return Some(range);
    }
    if range.start >= old_end {
        let grown = back.range.len();
        let shrunk = back.text.len();
        return Some(range.start + grown - shrunk..range.end + grown - shrunk);
    }
    None
}

/// Follows `spans`, texts of the files before `edit` and what is to stand there, to where they are
/// after it. Those the edit touched become one span over them and the edit, whose text is theirs
/// and, between them, what stood there before the edit. Answers whether it touched any. `edit` is
/// the change that undoes an edit, as for [`follow`].
fn widen(spans: &mut Vec<SourcePatch>, edit: &Change) -> Result<bool, PartError> {
    let Change::Patch(back) = edit else {
        return match spans.iter().any(|span| span.file == edit.file()) {
            true => Err(PartError::Overlap {
                file: edit.file().to_string(),
            }),
            false => Ok(false),
        };
    };
    let mut touched = Vec::new();
    for span in mem::take(spans) {
        match follow(&span.file, span.range.clone(), edit) {
            Some(range) => spans.push(SourcePatch { range, ..span }),
            None => touched.push(span),
        }
    }
    if touched.is_empty() {
        return Ok(false);
    }
    touched.sort_by_key(|span| span.range.start);
    // The edit in the files before it: `start..end` held `back.text`.
    let (start, end) = (back.range.start, back.range.start + back.text.len());
    let from = touched[0].range.start.min(start);
    let mut text = String::new();
    let mut at = from;
    let between = |range: Range<usize>| {
        let there = range.start.saturating_sub(start)..range.end.saturating_sub(start);
        back.text.get(there).unwrap_or_default()
    };
    for span in &touched {
        if at < span.range.start {
            text.push_str(between(at..span.range.start));
        }
        text.push_str(&span.text);
        at = at.max(span.range.end);
    }
    if at < end {
        text.push_str(between(at..end));
        at = end;
    }
    spans.push(SourcePatch {
        file: back.file.clone(),
        range: from..at + back.range.len() - back.text.len(),
        text,
    });
    Ok(true)
}

#[cfg(test)]
mod tests {
    use typecore_doc::Files;

    use super::*;

    fn step(files: &mut Sources, history: &mut History, change: Change) {
        let back = change.apply(files).unwrap();
        history.record(Entry {
            origin: Origin::Edit,
            changes: vec![back],
            parts: Vec::new(),
            mark: None,
        });
    }

    #[test]
    fn a_typed_run_tells_its_place_until_the_pause_that_ends_it() {
        let mut files = Sources::from_files([("a.tsx".to_string(), b"<P>ab</P>".to_vec())].into());
        let mut history = History::default();
        assert_eq!(history.typing_at(Duration::ZERO), None);
        let typed = SourcePatch {
            file: "a.tsx".into(),
            range: 5..5,
            text: "c".into(),
        };
        let back = typed.apply(&mut files).unwrap();
        let at = Duration::from_secs(10);
        history.record_typed(back, &typed, "words", at);
        assert_eq!(history.typing_at(at), Some(("a.tsx", 6)));
        let last = at + TYPING_PAUSE - Duration::from_millis(1);
        assert_eq!(history.typing_at(last), Some(("a.tsx", 6)));
        assert_eq!(history.typing_at(at + TYPING_PAUSE), None);
        history.break_run();
        assert_eq!(history.typing_at(at), None);
    }

    #[test]
    fn a_file_added_and_removed_comes_back_by_undo() {
        let original = Files::from([("a.tsx".to_string(), b"a".to_vec())]);
        let mut files = Sources::from_files(original.clone());
        let mut history = History::default();
        step(
            &mut files,
            &mut history,
            Change::Write {
                file: "b.png".into(),
                bytes: Some(vec![0, 159, 146]),
            },
        );
        step(
            &mut files,
            &mut history,
            Change::Write {
                file: "a.tsx".into(),
                bytes: None,
            },
        );
        assert_eq!(files.paths().collect::<Vec<_>>(), ["b.png"]);
        while history.undo(&mut files).unwrap().is_some() {}
        assert_eq!(files.to_files().unwrap(), original);
        assert_eq!(history.depth(), (0, 2));
    }

    #[test]
    fn the_oldest_steps_go_first_past_the_limit() {
        let mut files = Sources::from_files(Files::from([("a.tsx".to_string(), Vec::new())]));
        // Each undo entry removes one letter: the entry, its one change, the empty text and
        // the 5-byte path. The limit holds eight of them.
        let one = size_of::<Entry>() + size_of::<Change>() + "a.tsx".len();
        let mut history = History::new(8 * one);
        for i in 0..10 {
            let len = files.read("a.tsx").unwrap().len();
            step(
                &mut files,
                &mut history,
                Change::Patch(SourcePatch {
                    file: "a.tsx".into(),
                    range: len..len,
                    text: format!("{i}"),
                }),
            );
        }
        assert_eq!(history.size(), 8 * one);
        assert_eq!(history.depth(), (8, 0));
        while history.undo(&mut files).unwrap().is_some() {}
        assert_eq!(
            &*files.read("a.tsx").unwrap(),
            b"01",
            "the two oldest steps were dropped"
        );
    }

    #[test]
    fn a_change_of_a_step_is_reverted_where_it_stands_now() {
        let text = "one two three";
        let mut files = Sources::from_files(Files::from([("a.tsx".to_string(), text.into())]));
        let mut history = History::default();
        let patch = |range: Range<usize>, text: &str| SourcePatch {
            file: "a.tsx".into(),
            range,
            text: text.into(),
        };
        // From the end of the file, as an agent's edits are made.
        let edit = Entry {
            origin: Origin::Agent { name: "A".into() },
            changes: [patch(8..13, "3"), patch(4..7, "zwei"), patch(0..0, "0 ")]
                .map(Change::Patch)
                .to_vec(),
            parts: Vec::new(),
            mark: None,
        };
        history.record(edit.apply(&mut files).unwrap());
        assert_eq!(&*files.read("a.tsx").unwrap(), b"0 one zwei 3");
        let back = |history: &History, depth, change| history.revert_change(depth, change);
        // The changes that undo a step stand in the order they apply: the last one made first.
        let stood = [patch(0..2, ""), patch(6..10, "two"), patch(11..12, "three")];
        for (change, patch) in stood.into_iter().enumerate() {
            assert_eq!(back(&history, 0, change), Ok(Change::Patch(patch)));
        }
        assert_eq!(back(&history, 0, 3), Err(PartError::Missing));
        assert_eq!(back(&history, 1, 0), Err(PartError::Missing));
        // A later step moves what stands after it and hides what it wrote over.
        step(&mut files, &mut history, Change::Patch(patch(6..11, "II ")));
        assert_eq!(
            back(&history, 1, 2),
            Ok(Change::Patch(patch(9..10, "three")))
        );
        let file = "a.tsx".into();
        assert_eq!(back(&history, 1, 1), Err(PartError::Overlap { file }));
    }

    #[test]
    fn a_step_keeps_its_name_while_the_history_holds_it() {
        let mut files = Sources::from_files(Files::from([("a.tsx".to_string(), "abc".into())]));
        let mut history = History::default();
        let letter = |at: usize, text: &str| {
            Change::Patch(SourcePatch {
                file: "a.tsx".into(),
                range: at..at + 1,
                text: text.into(),
            })
        };
        step(&mut files, &mut history, letter(0, "A"));
        step(&mut files, &mut history, letter(1, "B"));
        let names = history.steps().to_vec();
        assert_eq!(names.len(), 2);
        assert_ne!(names[0], names[1]);
        history.undo(&mut files).unwrap();
        assert_eq!(history.steps(), &names[..1]);
        history.redo(&mut files).unwrap();
        assert_eq!(history.steps(), names);
        // A step taken in the place of an undone one is another step.
        history.undo(&mut files).unwrap();
        step(&mut files, &mut history, letter(2, "C"));
        assert_eq!(history.steps()[0], names[0]);
        assert!(!names.contains(&history.steps()[1]));
        // The oldest step goes with its name.
        let latest = history.steps()[1];
        history.set_limit(history.size() - 1);
        assert_eq!(history.steps(), [latest]);
        assert_eq!(history.entries().len(), 1);
    }

    #[test]
    fn a_part_is_reverted_over_what_later_steps_made_of_it() {
        let text = "one two three four";
        let mut files = Sources::from_files(Files::from([("a.tsx".to_string(), text.into())]));
        let mut history = History::default();
        let patch = |range: Range<usize>, text: &str| {
            Change::Patch(SourcePatch {
                file: "a.tsx".into(),
                range,
                text: text.into(),
            })
        };
        let part = |element: &str, changes: &[usize]| Part {
            element: element.into(),
            changes: changes.to_vec(),
        };
        let edit = Entry {
            origin: Origin::Agent { name: "A".into() },
            changes: vec![
                patch(14..18, "4"),
                patch(8..13, "drei"),
                patch(0..3, "eins"),
            ],
            parts: vec![part("a", &[0, 1]), part("b", &[2])],
            mark: None,
        };
        history.record(edit.apply(&mut files).unwrap());
        assert_eq!(&*files.read("a.tsx").unwrap(), b"eins two drei 4");
        // One step inside the first of the part's texts, one over the end of it and the second
        // of them, and one elsewhere.
        step(&mut files, &mut history, patch(10..11, "R"));
        step(&mut files, &mut history, patch(12..15, "x y"));
        step(&mut files, &mut history, patch(0..4, "I"));
        assert_eq!(&*files.read("a.tsx").unwrap(), b"I two dRex y");
        let part_of = |entry: &Entry| {
            let named = |name| entry.parts.iter().position(|part| part.element == name);
            (named("a").unwrap(), named("b").unwrap())
        };
        let (a, b) = part_of(&history.entries()[0]);
        assert!(history.revert_part(3, a).is_err());
        let over = history.revert_part_over(3, a).unwrap();
        assert_eq!(over.lost, [2, 1]);
        let mut reverted = files.clone();
        for change in &over.changes {
            change.apply(&mut reverted).unwrap();
        }
        assert_eq!(&*reverted.read("a.tsx").unwrap(), b"I two three four");
        let over = history.revert_part_over(3, b).unwrap();
        assert_eq!(over.lost, [0]);
        for change in &over.changes {
            change.apply(&mut files).unwrap();
        }
        assert_eq!(&*files.read("a.tsx").unwrap(), b"one two dRex y");
    }

    #[test]
    fn a_new_step_drops_the_redo_steps() {
        let mut files = Sources::from_files(Files::from([("a.tsx".to_string(), b"x".to_vec())]));
        let mut history = History::default();
        let set = |text: &str| Change::between("a.tsx", Some(b"x"), Some(text.as_bytes()));
        step(&mut files, &mut history, set("y").unwrap());
        history.undo(&mut files).unwrap();
        assert_eq!(history.depth(), (0, 1));
        step(&mut files, &mut history, set("z").unwrap());
        assert_eq!(history.depth(), (1, 0));
        assert_eq!(history.redo(&mut files).unwrap(), None);
    }
}
