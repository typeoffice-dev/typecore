//! A build of the session's files with some of them replaced, for reading only
//! ([`PreviewBuild`]): a batch row previewed with the row's values in the variables module
//! ([`Session::preview_row`]) or a change seen before it is made, with every file it writes
//! ([`PreviewBuild::set_with`]), the document as a version of it had it beside the document
//! ([`Session::preview_files`]). It never touches the session's history, files or build.
//!
//! The preview is a viewing session of its own, so a window takes a [`Snapshot`] of it and draws
//! it as it draws the document. It starts where the session stands: its files are the session's
//! (those replaced are held apart, every other file is in the store both share), its fonts the
//! session's, its build the session's, and its memo a fork of the session's ([`Memo::fork`]), so
//! its first build runs the document's modules on an engine of its own and builds the parts the
//! files replaced reach, and the next text of a row is one incremental build told its module
//! alone. A preview of several files kept over the edits of the session is brought up to date the
//! same way ([`PreviewBuild::set_files`]).
//!
//! **One edit.** An edit of the session does no work for a preview: the session's file log and
//! the number of its build tell that the preview is stale ([`PreviewBuild::is_stale`]), and the
//! files changed since are taken, with one build of what they reach, when the preview is shown
//! again ([`PreviewBuild::show`]). Nothing of a preview makes the session build again. A
//! corrected picture the session puts off is the provisional one in the preview too: the preview
//! starts no computation of its own (`Bakes::fork`) and shows the computed one with its next
//! build, which a build of the session asks for though no file changed.
//!
//! Bound: one engine (and the spare one a session keeps), one memo, one build, one copy of the
//! module sources and the files replaced; the parts, faces and files shared with the session are
//! held once. All of it goes when the preview is dropped.

use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::sync::Arc;

use typecore_doc::{Changed, DocError, Work};
use typecore_lang::SourceIndex;
use typecore_model::assets::AssetId;
use typecore_registry::part::PartChanges;
use typecore_registry::steps::block_on;
use typecore_registry::variants::VariantSelection;

use super::{FilesMark, Session, file_log, known_selection, same_fonts};
use crate::{History, Snapshot};

/// The session's files with some of them replaced, built for reading.
pub struct PreviewBuild {
    /// The preview's own session, which only views.
    session: Session,
    /// The document path of the module a row's values stand in; empty in a preview of files.
    path: String,
    /// The document paths of the files replaced, those the preview has no file at among them.
    replaced: BTreeSet<String>,
    /// Where the files of the session previewed stood when the preview took them.
    mark: FilesMark,
    /// The number of the session's build the preview followed last.
    live_build: u64,
    /// Whether the session was built since the preview's own last build. What that build took no
    /// file may tell: a computed picture, a face that arrived.
    again: bool,
}

impl Session {
    /// A preview of the session's files with the module at `module_path` holding `text`, built
    /// in the variant `selection`. The caller holds it while it is shown and drops it after.
    ///
    /// # Errors
    ///
    /// Why the files do not build so.
    pub fn preview_row(
        &self,
        module_path: &str,
        text: Vec<u8>,
        selection: VariantSelection,
    ) -> Result<PreviewBuild, DocError> {
        block_on(
            self.preview_row_unbuilt(module_path, text, selection)
                .built(),
        )
    }

    /// [`Session::preview_row`] with its first build left to make, for an owner with no thread
    /// to spare that makes it in steps between its frames ([`PreviewBuild::built`]).
    #[must_use]
    pub fn preview_row_unbuilt(
        &self,
        module_path: &str,
        text: Vec<u8>,
        selection: VariantSelection,
    ) -> PreviewBuild {
        let mut preview = self.preview_files(row_files(module_path, text), selection);
        module_path.clone_into(&mut preview.path);
        preview
    }

    /// A preview of the session's files with each of `files` in the place of the one at its
    /// path, or with no file there where it has no bytes, in the variant `selection`: the
    /// document as a version of it had it. Its first build is left to make
    /// ([`PreviewBuild::build`]).
    #[must_use]
    pub fn preview_files(
        &self,
        files: BTreeMap<String, Option<Vec<u8>>>,
        selection: VariantSelection,
    ) -> PreviewBuild {
        let mut preview = PreviewBuild {
            session: self.beside(selection),
            path: String::new(),
            replaced: BTreeSet::new(),
            mark: self.files_mark(),
            live_build: self.builds,
            again: false,
        };
        preview.put(files);
        preview
    }

    /// A copy of the document as it was made that is edited apart from it, with each of `files` in
    /// the place of the one at its path, or with no file there where it has no bytes. It is a session in
    /// memory: what is edited in it is written nowhere, and it has a history of its own that
    /// begins empty. What changes in the document since is its owner's to bring into it
    /// ([`Session::take_outside`]). Its first build is left to make ([`Session::build_put_off`]).
    ///
    /// It starts from the session's build and shares its files, faces and parts, as a preview
    /// does, so its first build is of what `files` reach. A corrected picture it puts off it
    /// computes itself.
    #[must_use]
    pub fn copy_apart(&self, files: BTreeMap<String, Option<Vec<u8>>>) -> Session {
        let mut given = self.before_supposed();
        given.extend(files);
        let mut copy = self.preview_files(given, self.variant.clone()).session;
        copy.viewing = false;
        if let Some(bakes) = copy.memo.bakes() {
            bakes.set_deferred(true);
            bakes.record_pending();
        }
        copy.build_waits = true;
        copy
    }

    /// A viewing session over the session's files that starts from its build, in the variant
    /// `selection`, with nothing told changed but what the session itself has not built yet.
    fn beside(&self, selection: VariantSelection) -> Session {
        let variant = known_selection(&self.variants, selection);
        let mut beside = Session {
            files: self.files.clone(),
            entry: self.entry.clone(),
            fonts: self.fonts.clone(),
            source_index: SourceIndex::new(self.product.lang()),
            state: self.product.new_state(),
            product: Arc::clone(&self.product),
            memo: self.memo.fork(),
            built: None,
            builds: self.builds,
            problem: None,
            reimport: None,
            reimport_fresh: false,
            history: History::default(),
            recorder: None,
            trail: None,
            behind: None,
            changed: match variant == self.variant {
                true => self.changed.clone(),
                false => Changed::All,
            },
            file_log: file_log::FileLog::new(),
            part_changes: PartChanges::default(),
            drawn_changes: PartChanges::default(),
            font_files: Arc::clone(&self.font_files),
            fonts_stale: self.fonts_stale,
            viewing: true,
            variant,
            variants: Arc::clone(&self.variants),
            linked: self.linked.clone(),
            #[cfg(not(target_arch = "wasm32"))]
            followed: None,
            #[cfg(not(target_arch = "wasm32"))]
            stashed: None,
            #[cfg(target_arch = "wasm32")]
            browser: None,
            index_changed: None,
            index_tree: None,
            draft: None,
            // What the session supposes stands in the files it shares, which a preview only reads.
            supposed: None,
            #[cfg(not(target_arch = "wasm32"))]
            baking: super::Baking::default(),
            #[cfg(not(target_arch = "wasm32"))]
            spares: super::spare::Spares::default(),
            builds_put_off: false,
            build_waits: false,
        };
        // The session's own build is where the preview's changes are read from: a window that
        // showed the document draws again the parts its first build changes.
        if let Some(built) = &self.built {
            beside.take_built(built.clone(), None);
            beside.part_changes = PartChanges::default();
            beside.drawn_changes = PartChanges::default();
        }
        beside
    }
}

/// The files of a row's preview: `text` in the module at `path`.
fn row_files(path: &str, text: Vec<u8>) -> BTreeMap<String, Option<Vec<u8>>> {
    BTreeMap::from([(path.to_owned(), Some(text))])
}

impl PreviewBuild {
    /// Shows `text` in the place of a row's module over the files `live`, the session previewed,
    /// holds now: one build of what changed since the last one, none when nothing did and the
    /// session was not built either. A change of that module in the session is the caller's to
    /// bring into `text`.
    ///
    /// # Errors
    ///
    /// Why the files do not build so; the build before stays the one shown.
    pub fn show(&mut self, live: &Session, text: Vec<u8>) -> Result<(), &DocError> {
        self.set(live, text);
        block_on(self.build())
    }

    /// Takes the files `live` changed since the preview took them, and `text` in the module's
    /// place, with nothing built: [`PreviewBuild::build`] builds what changed.
    pub fn set(&mut self, live: &Session, text: Vec<u8>) {
        self.set_with(live, text, BTreeMap::new());
    }

    /// [`PreviewBuild::set`] with `others`, by their document paths, in the place of more files or
    /// beside them: what a change that writes more than the module leaves. A file replaced so
    /// before and not in `others` is the one `live` holds again.
    pub fn set_with(&mut self, live: &Session, text: Vec<u8>, others: BTreeMap<String, Vec<u8>>) {
        let mut files = row_files(&self.path, text);
        files.extend(others.into_iter().map(|(path, bytes)| (path, Some(bytes))));
        self.set_files(live, files);
    }

    /// Takes the files `live` changed since the preview took them, and each of `files` in the
    /// place of the one at its path, or no file there where it has no bytes, with nothing built.
    /// A file replaced before that `files` does not name is the one `live` has again.
    pub fn set_files(&mut self, live: &Session, files: BTreeMap<String, Option<Vec<u8>>>) {
        self.follow(live);
        let before = mem::take(&mut self.replaced).into_iter();
        let (kept, given_back) = before.partition(|path| files.contains_key(path));
        self.replaced = kept;
        let mut touched: BTreeSet<String> = given_back;
        let held = &self.session.files;
        touched.retain(|path| held.id(path) != live.files.id(path));
        self.take(live, touched);
        self.put(files);
    }

    /// Takes the files `live` changed since the preview last took them, those replaced kept as
    /// they are: what [`PreviewBuild::set`] does for an owner whose files stand. The font set
    /// `live` measures with is the preview's too.
    pub fn follow(&mut self, live: &Session) {
        self.again |= live.builds != self.live_build;
        self.live_build = live.builds;
        if !same_fonts(self.session.fonts.as_ref(), live.fonts.as_ref()) {
            self.session.fonts.clone_from(&live.fonts);
            self.session.changed = Changed::All;
        }
        let now = live.files_mark();
        if now == self.mark {
            return;
        }
        let paths = live.files_changed_since(self.mark);
        self.mark = now;
        let Some(paths) = paths else {
            return self.follow_whole(live);
        };
        let touched = paths
            .into_iter()
            .filter(|path| !self.replaced.contains(*path))
            .map(str::to_string)
            .collect();
        self.take(live, touched);
    }

    /// Takes the files at `paths` as `live` holds them, marked changed.
    fn take(&mut self, live: &Session, paths: BTreeSet<String>) {
        for path in &paths {
            if !live.files.contains_key(path) {
                self.session.files.remove_unread(path);
            } else if let Ok(bytes) = live.files.read(path) {
                self.session.files.replace(path, bytes.to_vec());
            } else {
                return self.follow_whole(live);
            }
        }
        self.session.mark(paths);
    }

    /// Builds what changed since the last build, in steps an owner with no thread to spare runs
    /// between its frames; nothing when nothing did.
    ///
    /// # Errors
    ///
    /// Why the files do not build; the build before stays the one shown.
    pub async fn build(&mut self) -> Result<(), &DocError> {
        let changed = match &self.session.changed {
            Changed::All => true,
            Changed::Files(paths) => !paths.is_empty(),
        };
        if changed || self.again {
            self.session.build_stepping().await;
            self.again = false;
        }
        self.session.problem().map_or(Ok(()), Err)
    }

    /// The preview with its first build made ([`PreviewBuild::build`]).
    ///
    /// # Errors
    ///
    /// Why the files do not build.
    pub async fn built(mut self) -> Result<Self, DocError> {
        let failed = self.build().await.is_err();
        match self.session.problem.take_if(|_| failed) {
            Some(problem) => Err(problem),
            None => Ok(self),
        }
    }

    /// Whether `live`, the session previewed, changed since the preview followed it: its files,
    /// or its build.
    #[must_use]
    pub fn is_stale(&self, live: &Session) -> bool {
        live.files_mark() != self.mark || live.builds != self.live_build
    }

    /// What a window draws of the preview, with the parts its builds changed since the last
    /// snapshot: the first one's are the parts it changes of the build it was made beside.
    pub fn snapshot<P>(&mut self, describe: fn(&DocError) -> P) -> Snapshot<P> {
        Snapshot::take(&mut self.session, describe)
    }

    /// The preview's own session, to read.
    #[must_use]
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The preview's own session, for the reads that keep what they computed and for an edit
    /// planned on what is shown. It only views, so it refuses every change of the document.
    #[must_use]
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// The document path of the module a row's values stand in; empty in a preview of files.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Where the files of the session previewed stood when the preview last took them: the
    /// module replaced is read again when it changed since.
    #[must_use]
    pub fn files_mark(&self) -> FilesMark {
        self.mark
    }

    /// The work of the preview's builds.
    #[must_use]
    pub fn work(&self) -> Work {
        self.session.work()
    }

    /// Puts each of `files` in the place of the one at its path, or takes the one there out
    /// where it has no bytes, and marks the paths changed whose content is another then.
    fn put(&mut self, files: BTreeMap<String, Option<Vec<u8>>>) {
        let mut touched = BTreeSet::new();
        for (path, bytes) in files {
            let held = &mut self.session.files;
            if held.id(&path) != bytes.as_deref().map(AssetId::of) {
                match bytes {
                    Some(bytes) => held.replace_held(&path, bytes),
                    None => held.remove_unread(&path),
                }
                touched.insert(path.clone());
            }
            self.replaced.insert(path);
        }
        if !touched.is_empty() {
            self.session.mark(touched);
        }
    }

    /// Takes every file of `live` again, those replaced kept: what changed is not known, or a
    /// file changed is one its store can no longer read.
    fn follow_whole(&mut self, live: &Session) {
        let before = mem::replace(&mut self.session.files, live.files.clone());
        for path in &self.replaced {
            // One the preview has no file at reads as none.
            match before.read(path) {
                Ok(bytes) => self.session.files.replace_held(path, bytes.to_vec()),
                Err(_) => self.session.files.remove_unread(path),
            }
        }
        self.session.changed = Changed::All;
    }
}
