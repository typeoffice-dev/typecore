//! Changes a session builds with before anyone makes them: how a page the document does not state is
//! read and edited. An app shows such a page as the one it stands for (a presentation's notes
//! master is the program's default one until the document writes its own). No element of it has a
//! source to read a value from or to patch, so the app supposes the changes that would write the
//! page, and its elements stand in a module as every other element does.
//!
//! [`Session::suppose`] applies the changes to the files held and builds through the fast path an
//! edit takes. It writes nothing into the document folder and records nothing in the history. The
//! next edit is made over them and takes them in: the files of both are written, and one step of
//! the history takes both back. An undo, a redo and a change from outside are made on the document
//! as it was made: the supposed changes are taken back first, in the same build, and the app
//! supposes them again while it shows the page. [`Session::forget_supposed`] takes them back when
//! the page is left as it was.
//!
//! What leaves the session is the document as it was made: [`Session::made_files`].
//!
//! One edit: the one made over them writes their files too; every other edit pays nothing.
//! Supposing and forgetting cost one build each, of the modules the changes touch.
//!
//! Bound: the changes, the bytes of the files they touch as they were before them, and what takes the
//! changes back, released when they are taken in or taken back.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use typecore_doc::{Files, Sources};
use typecore_model::assets::AssetError;

use super::{Session, inside_deck};
use crate::{Change, Entry, Origin, PatchError, SessionError};

/// The changes a session builds with that nobody made yet.
#[derive(Debug)]
pub(super) struct Supposed {
    pub(super) changes: Vec<Change>,
    /// The bytes each file they touch held before them; none for a file they create.
    before: BTreeMap<String, Option<Vec<u8>>>,
    /// What takes them back, in the order it applies, on the files as they are with them.
    pub(super) back: Vec<Change>,
}

/// The files of a session's document as it was made: those held, without the changes supposed.
#[derive(Clone, Copy)]
pub struct MadeFiles<'a> {
    files: &'a Sources,
    supposed: Option<&'a Supposed>,
}

impl<'a> MadeFiles<'a> {
    pub(super) fn of(files: &'a Sources, supposed: Option<&'a Supposed>) -> Self {
        MadeFiles { files, supposed }
    }

    /// The files: those held where nothing is supposed, else a copy that shares every file but the
    /// modules with them.
    #[must_use]
    pub fn sources(self) -> Cow<'a, Sources> {
        let Some(supposed) = self.supposed else {
            return Cow::Borrowed(self.files);
        };
        let mut files = self.files.clone();
        for (path, before) in &supposed.before {
            match before {
                Some(bytes) => files.replace(path, bytes.clone()),
                None => files.remove_unread(path),
            }
        }
        Cow::Owned(files)
    }
}

impl Session {
    /// Builds the document as though `changes` were made to it, in place of the changes supposed
    /// before: in the files held alone, and as no step of the history. The next edit takes them
    /// in. No change at all takes back the ones supposed before.
    ///
    /// A session that only views its document supposes too: nothing is written, and every edit
    /// stays refused.
    ///
    /// # Errors
    ///
    /// [`SessionError`] when a file lies outside the document or a change does not apply; nothing
    /// is supposed then.
    pub fn suppose(&mut self, changes: &[Change]) -> Result<(), SessionError> {
        for change in changes {
            if let Change::Write { file, .. } = change
                && !inside_deck(file)
            {
                return Err(SessionError::BadPath(file.clone()));
            }
        }
        self.settle_draft()?;
        let forgotten = self.take_supposed_back()?;
        if changes.is_empty() {
            if forgotten {
                self.build();
            }
            return Ok(());
        }
        let supposed = match self.apply_supposed(changes) {
            Ok(supposed) => supposed,
            Err(e) => {
                if forgotten {
                    self.build();
                }
                return Err(e);
            }
        };
        let touched = supposed.before.keys().cloned().collect();
        self.supposed = Some(supposed);
        // Letters typed over them start a step of their own, which takes them in.
        self.history.break_run();
        self.mark(touched);
        self.build();
        Ok(())
    }

    /// Applies `changes` to the files held, all or none.
    fn apply_supposed(&mut self, changes: &[Change]) -> Result<Supposed, SessionError> {
        let mut before = BTreeMap::new();
        for change in changes {
            let file = change.file();
            if !before.contains_key(file) {
                before.insert(file.to_string(), self.read_now(file)?);
            }
        }
        let made = Entry {
            origin: Origin::Edit,
            changes: changes.to_vec(),
            parts: Vec::new(),
            mark: None,
        };
        let back = made.apply(&mut self.files)?;
        Ok(Supposed {
            changes: made.changes,
            before,
            back: back.changes,
        })
    }

    /// Whether the session builds with changes nobody made yet.
    #[must_use]
    pub fn supposes(&self) -> bool {
        self.supposed.is_some()
    }

    /// Takes back the changes supposed: the files hold what they held before them, and the
    /// document is built again. `Ok(false)` when none are, and a draft stays open then.
    ///
    /// # Errors
    ///
    /// [`SessionError`] when a draft open over them cannot be kept or a file cannot be put back.
    pub fn forget_supposed(&mut self) -> Result<bool, SessionError> {
        if !self.supposes() {
            return Ok(false);
        }
        self.settle_draft()?;
        let forgotten = self.take_supposed_back()?;
        if forgotten {
            self.build();
        }
        Ok(forgotten)
    }

    /// The files of the document as it was made: those held, without the changes supposed.
    ///
    /// # Errors
    ///
    /// [`AssetError`] when a file's released bytes cannot be read again.
    pub fn made_files(&self) -> Result<Files, AssetError> {
        let mut files = self.files.to_files()?;
        for (path, before) in self.supposed.iter().flat_map(|s| &s.before) {
            match before {
                Some(bytes) => files.insert(path.clone(), bytes.clone()),
                None => files.remove(path),
            };
        }
        Ok(files)
    }

    /// The bytes `path` holds in the document as it was made; none for a file it does not hold.
    pub(super) fn made(&self, path: &str) -> Result<Option<Vec<u8>>, AssetError> {
        if let Some(before) = self.supposed.as_ref().and_then(|s| s.before.get(path)) {
            return Ok(before.clone());
        }
        match self.files.read(path) {
            Ok(bytes) => Ok(Some(bytes.to_vec())),
            Err(AssetError::Unknown(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Takes the supposed changes back from the files held, which the next build reads again;
    /// whether there were any.
    pub(super) fn take_supposed_back(&mut self) -> Result<bool, SessionError> {
        let Some(Supposed { before, .. }) = self.supposed.take() else {
            return Ok(false);
        };
        let touched: BTreeSet<String> = before.keys().cloned().collect();
        for (file, bytes) in before {
            match bytes {
                Some(bytes) => self.files.insert(&file, bytes),
                None => self.files.remove(&file),
            }
            .map_err(PatchError::Unreadable)?;
        }
        self.mark(touched);
        Ok(true)
    }

    /// What the files the supposed changes touch hold in the document as it was made; none for a
    /// file they create.
    pub(super) fn before_supposed(&self) -> BTreeMap<String, Option<Vec<u8>>> {
        self.supposed
            .as_ref()
            .map(|supposed| supposed.before.clone())
            .unwrap_or_default()
    }

    /// The files an edit that touched `touched` writes: its own and those of the supposed changes
    /// it was made over, which no folder holds yet.
    pub(super) fn with_supposed(&self, mut touched: BTreeSet<String>) -> BTreeSet<String> {
        if let Some(supposed) = &self.supposed {
            touched.extend(supposed.before.keys().cloned());
        }
        touched
    }

    /// The step recorded next was made over the supposed changes and takes them in.
    pub(super) fn take_supposed_in(&mut self) -> Option<Supposed> {
        let supposed = self.supposed.take()?;
        self.history.take_in(supposed.back.clone());
        Some(supposed)
    }

    /// The files of an edit made over the supposed changes could not all be written, and the edit
    /// was taken back from the files held: the supposed changes go with it, and the folder gets
    /// back what it held of the files `touched`. Nothing for an edit made over none.
    pub(super) fn refuse_over_supposed(
        &mut self,
        touched: &BTreeSet<String>,
    ) -> Result<(), SessionError> {
        if self.take_supposed_back()? {
            self.write_back(touched);
            self.build();
        }
        Ok(())
    }
}
