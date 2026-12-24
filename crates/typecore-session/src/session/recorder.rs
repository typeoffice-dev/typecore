//! Who is told of the changes a session makes to its files ([`Recorder`]): an owner that keeps a
//! record of the document's changes beside it.
//!
//! A recorder is told of a change once it stays: after its files are written and before the build
//! made from it. Every way the files of a writing session change tells it: an edit, a typed letter,
//! an agent's kept edit, a dragged value let go, an undo, a redo, a change from outside, and the
//! folder's files taken back where writes did not reach them ([`Session::refuse_writes`]). What
//! does not stay tells nothing: a change that does not apply, one its judge refuses, one whose
//! writes fail, the values a drag shows before it is let go ([`Session::draft`]) and changes that
//! are only supposed ([`Session::suppose`]), which are told with the edit that takes them in.
//!
//! **One edit.** The recorder is lent what the change applied and what takes it back, so telling
//! costs the size of the change; without a recorder nothing is made for it.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};

use typecore_doc::Sources;
use typecore_model::assets::AssetError;

use super::Session;
use super::supposed::MadeFiles;
use crate::{Change, Origin, SessionError, SourcePatch};

/// One change of a session's files, as its recorder is told of it.
#[derive(Debug)]
pub struct Applied<'a> {
    /// What made the change.
    pub step: Step<'a>,
    /// What was applied, in order.
    pub changes: &'a [Change],
    /// What takes it back, in the order it applies: the last change's first.
    pub back: &'a [Change],
    /// The files among those changed whose bytes before the change could not be read again:
    /// their changes come first in `changes`, and nothing in `back` takes them back.
    pub lost: &'a BTreeSet<String>,
}

impl<'a> Applied<'a> {
    /// Each change in the order applied, with what takes it back; none for a file lost.
    pub fn pairs(&self) -> impl Iterator<Item = (&'a Change, Option<&'a Change>)> {
        let lost = self.changes.len() - self.back.len().min(self.changes.len());
        let back = self.back;
        self.changes
            .iter()
            .enumerate()
            .map(move |(i, change)| match i.checked_sub(lost) {
                Some(i) => (change, back.get(back.len() - 1 - i)),
                None => (change, None),
            })
    }
}

/// What made a change of a session's files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step<'a> {
    /// A new step of the history, from where it came.
    Made(&'a Origin),
    /// Words typed into the text `node` (its identifier from provenance) or deleted from it:
    /// a letter that may continue the step before it.
    Typed { node: &'a str },
    /// A step of the history taken back, from where the step came.
    Undone(&'a Origin),
    /// A step taken back made again, from where the step came.
    Redone(&'a Origin),
    /// The files of the document's folder taken again where the session's writes did not reach
    /// them.
    Refused,
}

/// An owner that is told of each change a session makes to its files. It goes with the session
/// to the thread that runs its jobs.
pub trait Recorder: Any + Send {
    /// Takes note of one change; `files` hold it already.
    fn record(&mut self, applied: &Applied<'_>, files: &Sources);

    /// For the recorder of a copy shown in the document's place ([`Session::show_copy`]): the
    /// document's files are `document` after `changes`, in the order they were applied. Answers
    /// the files the copy holds then, those it does not change left out.
    fn follow(
        &mut self,
        document: &Sources,
        changes: &[Change],
    ) -> BTreeMap<String, Option<Vec<u8>>> {
        let _ = (document, changes);
        BTreeMap::new()
    }
}

impl Session {
    /// Has `recorder` told of every change of the files from now on, in place of the recorder
    /// before.
    ///
    /// # Errors
    ///
    /// [`SessionError::Viewing`] for a session that only views its document.
    pub fn set_recorder(&mut self, recorder: Box<dyn Recorder>) -> Result<(), SessionError> {
        self.writable()?;
        self.recorder = Some(recorder);
        Ok(())
    }

    /// The recorder told of the changes, when it is an `R`.
    #[must_use]
    pub fn recorder<R: Recorder>(&self) -> Option<&R> {
        let recorder: &dyn Any = &**self.recorder.as_ref()?;
        recorder.downcast_ref()
    }

    /// The recorder told of the changes, when it is an `R`, with the files of the document as it
    /// was made: it was told of no change that is only supposed.
    pub fn recorder_mut<R: Recorder>(&mut self) -> Option<(&mut R, MadeFiles<'_>)> {
        let recorder: &mut dyn Any = &mut **self.recorder.as_mut()?;
        let made = MadeFiles::of(&self.files, self.supposed.as_ref());
        Some((recorder.downcast_mut()?, made))
    }

    /// Whether a change made now is told to a recorder.
    pub(super) fn records(&self) -> bool {
        self.recorder.is_some() || self.trail.is_some()
    }

    /// Tells the recorder, when there is one, of a change that stays.
    pub(super) fn tell(&mut self, step: Step<'_>, changes: &[Change], back: &[Change]) {
        self.tell_losing(step, changes, back, &BTreeSet::new());
    }

    /// [`Session::tell`] of a change made here, which takes in the changes supposed when it was
    /// made: the two are told as one step, as one undo takes both back. Letters typed over supposed
    /// changes continue no step before them, so they are told as an edit.
    pub(super) fn keep(&mut self, step: Step<'_>, changes: &[Change], back: &[Change]) {
        let Some(under) = self.take_supposed_in() else {
            self.tell(step, changes, back);
            return;
        };
        if !self.records() {
            return;
        }
        let edit = Origin::Edit;
        let step = match step {
            Step::Typed { .. } => Step::Made(&edit),
            step => step,
        };
        self.tell(
            step,
            &[under.changes.as_slice(), changes].concat(),
            &[back, under.back.as_slice()].concat(),
        );
    }

    /// [`Session::keep`] of words typed into the text `node`: `patches` in the order they were
    /// applied, each with the patch of `backs` that undoes it.
    pub(super) fn keep_typed(
        &mut self,
        node: &str,
        patches: &[SourcePatch],
        backs: &[SourcePatch],
    ) {
        let (mut changes, mut back) = (Vec::new(), Vec::new());
        if self.records() {
            changes.extend(patches.iter().cloned().map(Change::Patch));
            back.extend(backs.iter().rev().cloned().map(Change::Patch));
        }
        self.keep(Step::Typed { node }, &changes, &back);
    }

    /// [`Session::tell`] of a change after which the bytes the files `lost` held are gone.
    pub(super) fn tell_losing(
        &mut self,
        step: Step<'_>,
        changes: &[Change],
        back: &[Change],
        lost: &BTreeSet<String>,
    ) {
        if let Some(trail) = &mut self.trail {
            trail.extend_from_slice(changes);
        }
        if let Some(recorder) = &mut self.recorder {
            recorder.record(
                &Applied {
                    step,
                    changes,
                    back,
                    lost,
                },
                &self.files,
            );
        }
    }
}

/// What a folder's files change in the files a session holds, as its recorder is told of them.
#[derive(Default)]
pub(super) struct TakenBack {
    /// The files whose bytes before could not be read again, as they were taken.
    gone: Vec<Change>,
    /// The other files' changes, and what takes each back.
    changes: Vec<Change>,
    back: Vec<Change>,
}

impl TakenBack {
    /// Adds the file at `path`, which `files` holds and is to hold `now`.
    pub(super) fn add(&mut self, files: &Sources, path: &str, now: Option<&[u8]>) {
        let held = match files.read(path) {
            Ok(held) => Some(held.to_vec()),
            Err(AssetError::Unknown(_)) => None,
            Err(_) => {
                self.gone.push(Change::Write {
                    file: path.to_string(),
                    bytes: now.map(<[u8]>::to_vec),
                });
                return;
            }
        };
        self.changes
            .extend(Change::between(path, held.as_deref(), now));
        self.back
            .extend(Change::between(path, now, held.as_deref()));
    }

    /// The changes, what takes them back and the files lost, as [`Applied`] orders them.
    pub(super) fn told(mut self) -> (Vec<Change>, Vec<Change>, BTreeSet<String>) {
        let lost = self.gone.iter().map(|c| c.file().to_string()).collect();
        self.gone.append(&mut self.changes);
        self.back.reverse();
        (self.gone, self.back, lost)
    }
}
