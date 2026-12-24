//! A copy of the document shown and edited in the document's place ([`Session::show_copy`]),
//! while the document stands behind it: what is edited then reaches the copy alone, until its
//! owner makes it hold in the document ([`Session::edit_behind`]) or lets the copy go
//! ([`Session::show_document`]).
//!
//! The owner of a session goes on with the same one: its builds, its history, its questions and
//! its drawn changes are the copy's, so a window draws the change of one for the other as it
//! draws an edit. The document keeps what follows its folder: the watch, the write lock and its
//! recorder. A change of the document from outside, taken by a drain as ever, goes on to the
//! copy as its recorder says ([`Recorder::follow`]).
//!
//! **One edit.** An edit of the copy is one edit of a document in memory: its build is that of
//! the parts it reaches. A change of the document is built once there, and once in the copy
//! where it changes the copy's files.
//!
//! Bound: a second memo and engine, and the parts and files the two do not share. They go with
//! the copy.

use std::collections::BTreeMap;
use std::mem::{replace, take};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

use super::{Recorder, Session};
use crate::{Change, Origin, SessionError};

/// The document a copy stands before.
pub(super) struct Behind {
    pub(super) session: Session,
}

impl Session {
    /// Puts a copy of the document in its place ([`Session::copy_apart`]), with each of `files`
    /// in the place of the one at its path; `recorder` is told of its changes and says what it
    /// takes of the document's. The first build of the copy is made, or put off, as the
    /// session's builds are.
    ///
    /// # Errors
    ///
    /// [`SessionError::Viewing`] for a session that only views its document, and for one that
    /// shows a copy already. A value dragged is let go first and changes supposed are forgotten
    /// ([`Session::forget_supposed`]), which can fail as they do there.
    pub fn show_copy(
        &mut self,
        files: BTreeMap<String, Option<Vec<u8>>>,
        recorder: Box<dyn Recorder>,
    ) -> Result<(), SessionError> {
        self.writable()?;
        if self.behind.is_some() {
            return Err(SessionError::Viewing);
        }
        // The copy is of the document as it was made, and so is the document kept behind it.
        self.forget_supposed()?;
        let mut copy = self.copy_apart(files);
        copy.recorder = Some(recorder);
        copy.builds_put_off = self.builds_put_off;
        #[cfg(not(target_arch = "wasm32"))]
        copy.take_bake_waker_of(self);
        let mut session = replace(self, copy);
        session.trail = Some(Vec::new());
        self.behind = Some(Box::new(Behind { session }));
        if !self.builds_put_off {
            self.build_at_once();
        }
        Ok(())
    }

    /// The document behind the copy shown; none while the document itself is.
    #[must_use]
    pub fn behind(&self) -> Option<&Session> {
        self.behind.as_ref().map(|behind| &behind.session)
    }

    /// The document behind the copy shown, for what its recorder waits for after a job.
    pub fn behind_mut(&mut self) -> Option<&mut Session> {
        self.behind.as_mut().map(|behind| &mut behind.session)
    }

    /// Makes `changes` one step of the document behind the copy, from `origin`. Once they hold,
    /// `made` is handed the copy's recorder, and the copy follows the document after that.
    ///
    /// # Errors
    ///
    /// What [`Session::edit_changes`] refuses, and [`SessionError::Viewing`] while no copy is
    /// shown. The copy then stays as it was.
    pub fn edit_behind<R: Recorder>(
        &mut self,
        changes: &[Change],
        origin: Origin,
        made: impl FnOnce(&mut R),
    ) -> Result<(), SessionError> {
        let behind = self.behind.as_mut().ok_or(SessionError::Viewing)?;
        behind.session.changes_by(changes, origin)?;
        if let Some((recorder, _)) = self.recorder_mut::<R>() {
            made(recorder);
        }
        self.follow_behind().map(|_| ())
    }

    /// Has the copy shown hold `files`, or no file where one has no bytes, as one step from
    /// outside of its history: what its owner lays over the document changed. Whether anything
    /// of it did.
    ///
    /// # Errors
    ///
    /// [`SessionError::Viewing`] while no copy is shown, else what [`Session::take_outside`]
    /// refuses.
    pub fn lay_over(
        &mut self,
        files: BTreeMap<String, Option<Vec<u8>>>,
    ) -> Result<bool, SessionError> {
        match self.behind.is_some() {
            true => self.take_in(files),
            false => Err(SessionError::Viewing),
        }
    }

    /// Takes on what the document behind the copy changed since the copy followed it last, as
    /// the copy's recorder says ([`Recorder::follow`]); whether it changed the copy.
    ///
    /// # Errors
    ///
    /// What [`Session::take_outside`] refuses.
    pub(super) fn follow_behind(&mut self) -> Result<bool, SessionError> {
        let Some(behind) = &mut self.behind else {
            return Ok(false);
        };
        let changes = behind.session.trail.as_mut().map(take).unwrap_or_default();
        if changes.is_empty() {
            return Ok(false);
        }
        let Some(recorder) = &mut self.recorder else {
            return Ok(false);
        };
        let files = recorder.follow(&behind.session.files, &changes);
        self.take_in(files)
    }

    /// Shows the document again in the place of its copy, which goes with its history: the
    /// parts the two draw otherwise are among the drawn changes. Whether a copy was shown.
    pub fn show_document(&mut self) -> bool {
        let Some(behind) = self.behind.take() else {
            return false;
        };
        let mut session = behind.session;
        session.trail = None;
        session.set_variant(self.variant.clone());
        let copy = replace(self, session);
        if let (Some(before), Some(built)) = (&copy.built, &self.built) {
            let (changes, drawn) =
                self.product
                    .take_built(&mut *self.state, Some(before), built, None);
            self.part_changes = changes;
            self.drawn_changes = drawn;
        }
        // The numbers go on: a job tells by them that another build is shown.
        self.builds = self.builds.max(copy.builds) + 1;
        true
    }

    /// Drains the watch of the document behind the copy and takes what it changed on to the
    /// copy; none while no copy is shown.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn follow_through(
        &mut self,
        wait: Option<Duration>,
    ) -> Option<Result<bool, SessionError>> {
        let drained = self.behind.as_mut()?.session.follow(wait);
        Some(drained.and_then(|_| self.follow_behind()))
    }
}
