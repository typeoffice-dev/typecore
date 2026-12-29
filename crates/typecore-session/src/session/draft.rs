//! A change shown before it is made: a value dragged on a slider is shown on the part while
//! the pointer moves, and becomes one step of the history when it is let go.
//!
//! Each [`Session::draft`] applies its changes on top of the files as they stand, as an edit
//! does, and builds through the same fast path, so the part shows the value dragged to. It
//! writes nothing into the document folder and records nothing in the history. The draft keeps the
//! bytes each file it touched held before its first change. [`Session::keep_draft`] writes the
//! touched files and records one step whose change takes each file back to those bytes (the
//! smallest patch between the two texts); [`Session::drop_draft`] puts the bytes back and
//! builds again. Any other change of the session keeps an open draft first, so the history
//! never holds an edit made over a draft it does not know; writes the folder refused
//! ([`Session::refuse_writes`]) take it back with them. An agent's edit
//! ([`Session::agent_changes`]) keeps only a draft of a file it writes or one made over changes
//! supposed: a value the person drags in another file stays theirs to let go of.
//!
//! One frame of a drag costs what one edit costs: its patches, one build of the parts they
//! touch. Releasing costs the writes of the touched files and no build.
//!
//! Bound: the bytes of the files the draft touched and the model of the build before it, which
//! shares every part the draft leaves alone with the build shown; both are released when it is
//! kept or dropped.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use typecore_doc::SharedModel;
use typecore_model::assets::AssetError;

use super::{Session, Step};
use crate::PatchError;
use crate::SessionError;
use crate::{Change, Entry, Origin};

/// What a draft was opened over.
#[derive(Default)]
pub(super) struct Draft {
    /// The files it touched, each with the bytes it held before the draft's first change; none
    /// for a file the draft created.
    before: BTreeMap<String, Option<Vec<u8>>>,
    /// The document as it was built then; none where nothing was built.
    model: Option<SharedModel>,
}

impl Draft {
    fn touched(&self) -> BTreeSet<String> {
        self.before.keys().cloned().collect()
    }
}

impl Session {
    /// Applies `changes` on top of the files as they stand and builds again, as an edit does,
    /// without writing them into the document folder or recording a step of the history: the
    /// value a drag shows while it moves. Several drafts in a row add up to one draft.
    ///
    /// # Errors
    ///
    /// [`SessionError`] when the session only views its document or a change does not apply; the
    /// files are then as they were before this call.
    pub fn draft(&mut self, changes: &[Change]) -> Result<(), SessionError> {
        self.writable()?;
        if changes.is_empty() {
            return Ok(());
        }
        // The bytes of each file this call touches first, read before any change applies.
        let mut before: BTreeMap<String, Option<Vec<u8>>> = BTreeMap::new();
        for change in changes {
            let file = change.file();
            let known = self
                .draft
                .as_ref()
                .is_some_and(|d| d.before.contains_key(file));
            if !known && !before.contains_key(file) {
                before.insert(file.to_string(), self.read_now(file)?);
            }
        }
        let entry = Entry {
            origin: Origin::Edit,
            changes: changes.to_vec(),
            parts: Vec::new(),
            mark: None,
        };
        entry.apply(&mut self.files)?;
        let touched = entry.files();
        let built = self.built.as_ref();
        self.draft
            .get_or_insert_with(|| Draft {
                before: BTreeMap::new(),
                model: built.map(|built| Arc::clone(&built.model)),
            })
            .before
            .extend(before);
        self.mark(touched);
        self.build();
        Ok(())
    }

    /// Whether a draft is open.
    #[must_use]
    pub fn has_draft(&self) -> bool {
        self.draft.is_some()
    }

    /// What `file` held before the open draft first changed it; none when no draft is open, the
    /// draft leaves the file alone, or it made the file. A drag that states its whole change
    /// each frame writes it over these bytes, not over the frame before.
    #[must_use]
    pub fn before_draft(&self, file: &str) -> Option<&[u8]> {
        self.draft.as_ref()?.before.get(file)?.as_deref()
    }

    /// The document as it was built when the open draft was opened; none when no draft is open.
    /// A drag that states its whole change each frame counts it from here, not from the frame
    /// before.
    #[must_use]
    pub fn model_before_draft(&self) -> Option<&SharedModel> {
        self.draft.as_ref()?.model.as_ref()
    }

    /// Whether the open draft changed `file`.
    #[must_use]
    pub fn drafts_file(&self, file: &str) -> bool {
        self.draft
            .as_ref()
            .is_some_and(|draft| draft.before.contains_key(file))
    }

    /// Makes the open draft one step of the history: writes the files it touched and records
    /// the change back to what they held before it. Builds nothing: the build shown is the
    /// draft's. `Ok(false)` when no draft is open or it changed nothing in the end.
    ///
    /// # Errors
    ///
    /// [`SessionError`] when a touched file cannot be written; the draft is then dropped, the
    /// files and the folder put back as they were before it, and the document built again.
    pub fn keep_draft(&mut self) -> Result<bool, SessionError> {
        let Some(draft) = self.draft.take() else {
            return Ok(false);
        };
        let told = self.records();
        let mut back = Vec::new();
        let mut changes = Vec::new();
        for (file, old) in &draft.before {
            let now = self.read_now(file)?;
            if let Some(change) = Change::between(file, now.as_deref(), old.as_deref()) {
                back.push(change);
            }
            if told {
                changes.extend(Change::between(file, old.as_deref(), now.as_deref()));
            }
        }
        if back.is_empty() {
            return Ok(false);
        }
        let touched = self.with_supposed(draft.touched());
        if let Err(e) = self.write(&touched) {
            self.put_back(&draft)?;
            self.take_supposed_back()?;
            self.write_back(&touched);
            self.mark(touched);
            self.build();
            return Err(e);
        }
        // Each file is changed once: the reversal is what takes the changes back, last first.
        back.reverse();
        self.keep(Step::Made(&Origin::Edit), &changes, &back);
        self.history.record(Entry {
            origin: Origin::Edit,
            changes: back,
            parts: Vec::new(),
            mark: None,
        });
        Ok(true)
    }

    /// Takes the open draft back: the files it touched hold what they held before it, and the
    /// document is built again. `Ok(false)` when no draft is open.
    ///
    /// # Errors
    ///
    /// [`SessionError`] when a file cannot be put back.
    pub fn drop_draft(&mut self) -> Result<bool, SessionError> {
        if self.draft.is_none() {
            return Ok(false);
        }
        let touched = self.take_draft_back()?;
        self.mark(touched);
        self.build();
        Ok(true)
    }

    /// Puts back what the open draft changed, with no build; the files it touched, none when no
    /// draft is open.
    pub(super) fn take_draft_back(&mut self) -> Result<BTreeSet<String>, SessionError> {
        let Some(draft) = self.draft.take() else {
            return Ok(BTreeSet::new());
        };
        self.put_back(&draft)?;
        Ok(draft.touched())
    }

    /// Puts the bytes each file held before `draft` back into the files held.
    fn put_back(&mut self, draft: &Draft) -> Result<(), SessionError> {
        for (file, old) in &draft.before {
            let put = match old {
                Some(bytes) => self.files.insert(file, bytes.clone()),
                None => self.files.remove(file),
            };
            put.map_err(PatchError::Unreadable)?;
        }
        Ok(())
    }

    /// The bytes `file` holds now; none for a file the session does not hold.
    pub(super) fn read_now(&self, file: &str) -> Result<Option<Vec<u8>>, SessionError> {
        match self.files.read(file) {
            Ok(bytes) => Ok(Some(bytes.to_vec())),
            Err(AssetError::Unknown(_)) => Ok(None),
            Err(e) => Err(SessionError::Asset(e)),
        }
    }

    /// Keeps an open draft before another change is made over it.
    pub(super) fn settle_draft(&mut self) -> Result<(), SessionError> {
        self.keep_draft().map(|_| ())
    }
}
