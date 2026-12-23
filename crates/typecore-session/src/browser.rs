//! The document folder of a writing session in the browser (viewer.md 「웹의 쓰기 세션」): a folder the
//! person picked through the File System Access API ([`BrowserFolder::local`]) or a folder of the
//! origin private file system ([`BrowserFolder::private`]), read and written through one handle
//! type, and the Web Locks lock that keeps one writer per document in the browser.
//!
//! The session stays synchronous: it builds and keeps its history as everywhere, and notes the
//! files each change touched. What reaches the folder is asynchronous and comes after the answer
//! to the change: the host that runs the session takes those writes behind the frame that made
//! them (the product session's `take_writes`), writes them one batch after the other
//! ([`BrowserWrites::write`]), and has the session take back a batch the folder refused (the
//! product session's `refuse_writes`). On a local folder it reads what other programs changed
//! (the product session's `outside_poll`, [`BrowserPoll::read`]) every [`crate::QUIET`] while it
//! is idle.
//!
//! Bound: one modification time and size per file of the folder; the paths a change touched until
//! the host takes them; the lock and its holder record while the session lives.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use js_sys::{
    Array, AsyncIterator, Date, Error as JsError, Function, Object, Promise, Reflect, Uint8Array,
};
use typecore_doc::{Files, skipped_in_document_folder};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    File, FileSystemCreateWritableOptions, FileSystemDirectoryHandle, FileSystemFileHandle,
    FileSystemGetDirectoryOptions, FileSystemGetFileOptions, FileSystemHandle,
    FileSystemHandleKind, FileSystemRemoveOptions, FileSystemWritableFileStream, window,
};

use crate::error::SessionError;
use crate::folder::DocumentFolder;
use crate::lock::Holder;

#[wasm_bindgen]
extern "C" {
    /// `navigator.locks.request(name, options, callback)`, which web-sys offers only behind its
    /// unstable cfg.
    #[wasm_bindgen(js_namespace = ["navigator", "locks"], js_name = request)]
    fn request_lock(name: &str, options: &JsValue, callback: &Function) -> Promise;
}

/// Where a document folder lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// A folder the person picked: other programs may change it.
    Local,
    /// A folder of the origin private file system: this tab's session alone writes it.
    Private,
}

/// A document folder in the browser, with the modification time and size of each file as the
/// session last read or wrote it.
#[derive(Clone)]
pub struct BrowserFolder {
    handle: FileSystemDirectoryHandle,
    /// What the product keeps in the folder and the names it keeps it under.
    folder: DocumentFolder,
    kind: Kind,
    name: String,
    modified: Rc<RefCell<BTreeMap<String, Mark>>>,
}

impl BrowserFolder {
    /// The document folder the person picked (`showDirectoryPicker`); other programs and other
    /// browsers may change it, and the session reads their changes.
    pub fn local(handle: FileSystemDirectoryHandle, folder: &DocumentFolder) -> BrowserFolder {
        let name = handle.unchecked_ref::<FileSystemHandle>().name();
        BrowserFolder {
            handle,
            folder: *folder,
            kind: Kind::Local,
            name,
            modified: Rc::default(),
        }
    }

    /// The document folder `name` of the origin private file system, made when it is missing.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the browser refuses the folder.
    pub async fn private(
        name: &str,
        folder: &DocumentFolder,
    ) -> Result<BrowserFolder, SessionError> {
        let root = private_root(folder).await?;
        let handle = directory(&root, name, true, name).await?;
        Ok(BrowserFolder {
            handle,
            folder: *folder,
            kind: Kind::Private,
            name: name.to_owned(),
            modified: Rc::default(),
        })
    }

    /// The names of the document folders of the origin private file system, in name order: the
    /// documents the browser holds for a person whose browser has no folder access.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the browser refuses the file system or its listing.
    pub async fn private_names(folder: &DocumentFolder) -> Result<Vec<String>, SessionError> {
        let root = private_root(folder).await?;
        let mut names: Vec<String> = entries_of(&root, &folder.storage_prefix())
            .await?
            .into_iter()
            .filter(|(name, handle)| {
                handle.kind() == FileSystemHandleKind::Directory && !name.starts_with('.')
            })
            .map(|(name, _)| name)
            .collect();
        names.sort();
        Ok(names)
    }

    /// Removes the document folder `name` of the origin private file system with every file in
    /// it, as an import that did not finish leaves it; a folder already gone is removed.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the browser refuses the removal.
    pub async fn remove_private(name: &str, folder: &DocumentFolder) -> Result<(), SessionError> {
        let root = private_root(folder).await?;
        let options = FileSystemRemoveOptions::new();
        options.set_recursive(true);
        match JsFuture::from(root.remove_entry_with_options(name, &options)).await {
            Ok(_) => Ok(()),
            Err(e) if is_not_found(&e) => Ok(()),
            Err(e) => Err(browser(name, &e)),
        }
    }

    /// The name of the folder.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The handle the folder is read and written through.
    pub fn handle(&self) -> &FileSystemDirectoryHandle {
        &self.handle
    }

    /// Writes `files` into the folder, as an import into a private folder does.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] naming the first file the browser refused.
    pub async fn put(&self, files: &Files) -> Result<(), SessionError> {
        for (path, bytes) in files {
            self.write(path, Some(bytes)).await?;
        }
        Ok(())
    }

    /// Every file of the folder by document path, as the product's folder reading reads a document
    /// folder from disk: hidden entries and `node_modules` left out, but for the hidden files
    /// its [`DocumentFolder`] keeps; records their modification times.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when a file or a folder cannot be read.
    pub async fn read_all(&self) -> Result<Files, SessionError> {
        let mut files = Files::new();
        let mut modified = BTreeMap::new();
        for (path, handle) in self.list().await? {
            let file = file_of(&handle, &path).await?;
            modified.insert(path.clone(), Mark::of(&file));
            files.insert(path.clone(), bytes_of(&file, &path).await?);
        }
        *self.modified.borrow_mut() = modified;
        Ok(files)
    }

    /// The names of the Web Locks lock of the document, each with its holder key, its own first,
    /// then the names an earlier version's tab takes for the same folder: the same folder always takes the same name,
    /// so two tabs writing one folder never miss each other; two folders of one name are taken
    /// for one, and the second is refused with the first named.
    fn lock_names(&self) -> Vec<(String, String)> {
        self.folder.lock_names(self.kind_name(), &self.name)
    }

    fn kind_name(&self) -> &'static str {
        match self.kind {
            Kind::Local => "local",
            Kind::Private => "private",
        }
    }

    /// Every file of the folder with its handle, by document path.
    async fn list(&self) -> Result<Vec<(String, FileSystemFileHandle)>, SessionError> {
        let mut out = Vec::new();
        let mut folders = vec![(String::new(), self.handle.clone())];
        while let Some((prefix, folder)) = folders.pop() {
            for (name, handle) in entries_of(&folder, &prefix).await? {
                if skipped_in_document_folder(&name) {
                    continue;
                }
                let path = format!("{prefix}{name}");
                match handle.kind() {
                    FileSystemHandleKind::Directory => {
                        folders.push((format!("{path}/"), handle.unchecked_into()));
                    }
                    _ => out.push((path, handle.unchecked_into())),
                }
            }
        }
        for kept in self.folder.kept {
            if let Some(handle) = self.handle_at(kept).await? {
                out.push(((*kept).to_owned(), handle));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(out)
    }

    /// The handle of the file at the document path `path`, one its listing leaves out among them;
    /// `None` when the folder holds no such file.
    async fn handle_at(&self, path: &str) -> Result<Option<FileSystemFileHandle>, SessionError> {
        let (Some(folder), name) = self.parent_of(path, false).await? else {
            return Ok(None);
        };
        match JsFuture::from(folder.get_file_handle(name)).await {
            Ok(handle) => Ok(Some(handle.unchecked_into())),
            Err(e) if is_not_found(&e) => Ok(None),
            Err(e) => Err(browser(path, &e)),
        }
    }

    /// Writes `bytes` at `path`, or removes the file at `path` for `None`, and records the
    /// modification time the browser gives the file.
    async fn write(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), SessionError> {
        let Some(bytes) = bytes else {
            self.remove(path).await?;
            self.modified.borrow_mut().remove(path);
            return Ok(());
        };
        let (folder, name) = self.parent_of(path, true).await?;
        let folder = folder.ok_or_else(|| browser_message(path, "no folder"))?;
        let file = put_file(&folder, name, bytes, Stays::Nothing, path).await?;
        self.modified
            .borrow_mut()
            .insert(path.to_owned(), Mark::of(&file));
        Ok(())
    }

    /// Removes the file at `path`; one already gone is the removal asked for.
    async fn remove(&self, path: &str) -> Result<(), SessionError> {
        if let (Some(folder), name) = self.parent_of(path, false).await? {
            let _ = JsFuture::from(folder.remove_entry(name)).await;
        }
        Ok(())
    }

    /// The bytes of the file at `path` that is no file of the document (a feature's settings,
    /// a file made in the folder); none where the folder holds none.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the browser refuses the file.
    pub async fn read_aside(&self, path: &str) -> Result<Option<Vec<u8>>, SessionError> {
        let Some(handle) = self.handle_at(path).await? else {
            return Ok(None);
        };
        let file = file_of(&handle, path).await?;
        bytes_of(&file, path).await.map(Some)
    }

    /// Writes `bytes` at `path`, a file that is none of the document's: a session of the folder
    /// is told nothing of it, neither here nor by its next look at the folder.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the browser refuses the file.
    pub async fn write_aside(&self, path: &str, bytes: &[u8]) -> Result<(), SessionError> {
        let (folder, name) = self.parent_of(path, true).await?;
        let folder = folder.ok_or_else(|| browser_message(path, "no folder"))?;
        put_file(&folder, name, bytes, Stays::Nothing, path)
            .await
            .map(drop)
    }

    /// The names of what stands directly in the folder, files and folders, hidden ones too.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the browser refuses the listing.
    pub async fn names(&self) -> Result<BTreeSet<String>, SessionError> {
        let failed = |e: &JsValue| browser(&self.name, e);
        let entries: AsyncIterator = self.handle.keys();
        let mut names = BTreeSet::new();
        loop {
            let next = JsFuture::from(entries.next().map_err(|e| failed(&e))?)
                .await
                .map_err(|e| failed(&e))?;
            let done = Reflect::get(&next, &"done".into()).map_err(|e| failed(&e))?;
            if done.as_bool().unwrap_or(true) {
                return Ok(names);
            }
            let name = Reflect::get(&next, &"value".into()).map_err(|e| failed(&e))?;
            names.extend(name.as_string());
        }
    }

    /// The folder holding `path` and the file's name: made when `create`, `None` when it is
    /// missing and not made.
    async fn parent_of<'p>(
        &self,
        path: &'p str,
        create: bool,
    ) -> Result<(Option<FileSystemDirectoryHandle>, &'p str), SessionError> {
        let mut folder = self.handle.clone();
        let mut parts: Vec<&str> = path.split('/').collect();
        let name = parts.pop().unwrap_or(path);
        for part in parts {
            match directory(&folder, part, create, path).await {
                Ok(next) => folder = next,
                Err(_) if !create => return Ok((None, name)),
                Err(e) => return Err(e),
            }
        }
        Ok((Some(folder), name))
    }
}

/// The files a product keeps in the folder of its own beside the document's
/// ([`DocumentFolder::document_dir`]), by their path under the document folder. They are no file
/// of the document: a session holds none of them, and reading or writing one records nothing the
/// watch of the folder ([`BrowserPoll`]) compares.
impl BrowserFolder {
    /// Adds `bytes` at the end of the file at `path`, made when it is missing. The browser
    /// copies the file to write into it, so an addition costs the file's length.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the browser refuses the write; the file is as it was.
    pub async fn append_aside(&self, path: &str, bytes: &[u8]) -> Result<(), SessionError> {
        let (folder, name) = self.parent_of(path, true).await?;
        let folder = folder.ok_or_else(|| browser_message(path, "no folder"))?;
        put_file(&folder, name, bytes, Stays::All, path)
            .await
            .map(drop)
    }

    /// Removes the file at `path`; one that is not there is removed.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the browser refuses the folder it stands in.
    pub async fn remove_aside(&self, path: &str) -> Result<(), SessionError> {
        self.remove(path).await
    }

    /// The files that stand in the folder at `folder`, each by its name with its length in
    /// bytes, in name order; none for a folder that is not there.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the browser refuses the folder or a file of it.
    pub async fn list_aside(&self, folder: &str) -> Result<Vec<(String, u64)>, SessionError> {
        let Some(found) = self.folder_at(folder).await? else {
            return Ok(Vec::new());
        };
        let mut files = Vec::new();
        for (name, handle) in entries_of(&found, folder).await? {
            if handle.kind() == FileSystemHandleKind::File {
                let file = file_of(handle.unchecked_ref(), folder).await?;
                files.push((name, file.size() as u64));
            }
        }
        files.sort();
        Ok(files)
    }

    /// Moves the folder at `from` with everything in it to `to`: a browser moves no folder, so
    /// its files are written there and then removed. `Ok(false)`, with nothing moved, when a
    /// folder stands at `to` already.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the browser refuses a file; the files stay where they were
    /// until every one of them is written.
    pub async fn move_aside(&self, from: &str, to: &str) -> Result<bool, SessionError> {
        if self.folder_at(to).await?.is_some() {
            return Ok(false);
        }
        let Some(source) = self.folder_at(from).await? else {
            return Err(browser_message(from, "no such folder"));
        };
        let mut folders = vec![(String::new(), source)];
        while let Some((prefix, folder)) = folders.pop() {
            for (name, handle) in entries_of(&folder, from).await? {
                let inner = format!("{prefix}/{name}");
                if handle.kind() == FileSystemHandleKind::Directory {
                    folders.push((inner, handle.unchecked_into()));
                } else {
                    let file = file_of(handle.unchecked_ref(), from).await?;
                    let bytes = bytes_of(&file, from).await?;
                    self.write_aside(&format!("{to}{inner}"), &bytes).await?;
                }
            }
        }
        let (Some(parent), name) = self.parent_of(from, false).await? else {
            return Ok(true);
        };
        let options = FileSystemRemoveOptions::new();
        options.set_recursive(true);
        JsFuture::from(parent.remove_entry_with_options(name, &options))
            .await
            .map(|_| true)
            .map_err(|e| browser(from, &e))
    }

    /// The folder at `path`, `None` when there is none.
    async fn folder_at(
        &self,
        path: &str,
    ) -> Result<Option<FileSystemDirectoryHandle>, SessionError> {
        let (Some(parent), name) = self.parent_of(path, false).await? else {
            return Ok(None);
        };
        let options = FileSystemGetDirectoryOptions::new();
        options.set_create(false);
        match JsFuture::from(parent.get_directory_handle_with_options(name, &options)).await {
            Ok(folder) => Ok(Some(folder.unchecked_into())),
            Err(e) if is_not_found(&e) => Ok(None),
            Err(e) => Err(browser(path, &e)),
        }
    }
}

/// What stays of a file as bytes are written into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stays {
    /// Nothing: the bytes are the file.
    Nothing,
    /// All of it: the bytes are added at its end.
    All,
}

/// What tells a file's content changed without reading it: its modification time and size. A
/// program that keeps a file's time but changes its length is still seen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mark {
    at: f64,
    size: f64,
}

impl Mark {
    fn of(file: &File) -> Mark {
        Mark {
            at: file.last_modified(),
            size: file.size(),
        }
    }
}

/// The files a session changed and has not written yet, with the bytes it holds for them now,
/// `None` for a file it took out.
pub struct BrowserWrites {
    folder: BrowserFolder,
    files: Vec<(String, Option<Vec<u8>>)>,
}

/// Why writes did not reach the folder: the reason, and what the folder holds now at the paths
/// the session changed (a path that could not be read either is left out), which the session
/// takes back (the product session's `refuse_writes`).
pub struct WriteFailure {
    pub reason: SessionError,
    pub folder: BTreeMap<String, Option<Vec<u8>>>,
}

impl BrowserWrites {
    /// The paths to write.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|(p, _)| p.as_str())
    }

    /// Writes every file into the folder, in path order.
    ///
    /// # Errors
    ///
    /// [`WriteFailure`] at the first file the browser refused, with what the folder holds at
    /// each path of the writes.
    pub async fn write(self) -> Result<(), WriteFailure> {
        for (path, bytes) in &self.files {
            if let Err(reason) = self.folder.write(path, bytes.as_deref()).await {
                let mut folder = BTreeMap::new();
                for (path, _) in &self.files {
                    if let Ok(now) = self.folder.read_one(path).await {
                        folder.insert(path.clone(), now);
                    }
                }
                return Err(WriteFailure { reason, folder });
            }
        }
        Ok(())
    }
}

impl BrowserFolder {
    /// The bytes of the file at `path`, `None` when the folder has none there.
    async fn read_one(&self, path: &str) -> Result<Option<Vec<u8>>, SessionError> {
        let (Some(folder), name) = self.parent_of(path, false).await? else {
            return Ok(None);
        };
        let handle = match JsFuture::from(folder.get_file_handle(name)).await {
            Ok(handle) => handle.unchecked_into::<FileSystemFileHandle>(),
            Err(_) => return Ok(None),
        };
        let file = file_of(&handle, path).await?;
        bytes_of(&file, path).await.map(Some)
    }
}

/// A look at what other programs changed in a local folder since the session last read or wrote
/// it.
pub struct BrowserPoll {
    folder: BrowserFolder,
}

impl BrowserPoll {
    /// The files whose modification time or size differs from the one recorded, with their
    /// bytes now,
    /// and `None` for the files recorded that the folder no longer has; records the times read.
    ///
    /// # Errors
    ///
    /// [`SessionError::Browser`] when the folder cannot be listed or a changed file read.
    pub async fn read(self) -> Result<BTreeMap<String, Option<Vec<u8>>>, SessionError> {
        let listed = self.folder.list().await?;
        let mut changed = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for (path, handle) in listed {
            let file = file_of(&handle, &path).await?;
            let at = Mark::of(&file);
            seen.insert(path.clone());
            let known = self.folder.modified.borrow().get(&path).copied();
            if known == Some(at) {
                continue;
            }
            let bytes = bytes_of(&file, &path).await?;
            self.folder.modified.borrow_mut().insert(path.clone(), at);
            changed.insert(path, Some(bytes));
        }
        let gone: Vec<String> = self
            .folder
            .modified
            .borrow()
            .keys()
            .filter(|p| !seen.contains(*p))
            .cloned()
            .collect();
        for path in gone {
            self.folder.modified.borrow_mut().remove(&path);
            changed.insert(path, None);
        }
        Ok(changed)
    }
}

/// The document's Web Locks lock, held while it lives: its own name and the names an earlier
/// version's tab would take for the same folder.
pub struct BrowserLock {
    held: Vec<Held>,
}

/// One Web Locks lock held.
struct Held {
    /// Ends the lock's callback, which lets the lock go.
    release: Function,
    /// The local storage key of the holder record.
    key: String,
    /// The callback the lock runs, kept alive while the lock is held.
    _callback: Closure<dyn FnMut(JsValue) -> Promise>,
}

impl BrowserLock {
    /// Takes the lock of `folder` at once under each of its names, or says who holds one.
    ///
    /// # Errors
    ///
    /// [`SessionError::Locked`] naming the holding tab as far as it left its record
    /// (its title and when it took the lock); [`SessionError::Browser`] when the browser has
    /// no Web Locks.
    pub async fn take(folder: &BrowserFolder) -> Result<BrowserLock, SessionError> {
        let mut lock = BrowserLock { held: Vec::new() };
        for (name, key) in folder.lock_names() {
            match Held::take(&name, key.clone()).await? {
                Some(held) => lock.held.push(held),
                // The names already held go with `lock`.
                None => {
                    return Err(SessionError::Locked {
                        holder: holder_record(&key),
                    });
                }
            }
        }
        Ok(lock)
    }
}

impl Held {
    /// The lock `name` taken at once with its holder recorded under `key`, or `None` when
    /// another tab holds it.
    async fn take(name: &str, key: String) -> Result<Option<Held>, SessionError> {
        // Answers whether the lock was granted; its own resolve ends the hold.
        let answer: Rc<RefCell<Option<Function>>> = Rc::default();
        let release: Rc<RefCell<Option<Function>>> = Rc::default();
        let granted = Promise::new(&mut |resolve, _| *answer.borrow_mut() = Some(resolve));
        let (told, held) = (Rc::clone(&answer), Rc::clone(&release));
        let callback = Closure::wrap(Box::new(move |lock: JsValue| {
            let got = !lock.is_null();
            if let Some(tell) = told.borrow_mut().take() {
                // A resolve function does not throw.
                let _ = tell.call1(&JsValue::NULL, &JsValue::from_bool(got));
            }
            match got {
                true => Promise::new(&mut |resolve, _| *held.borrow_mut() = Some(resolve)),
                false => Promise::resolve(&JsValue::UNDEFINED),
            }
        }) as Box<dyn FnMut(JsValue) -> Promise>);
        let options = Object::new();
        Reflect::set(&options, &"ifAvailable".into(), &JsValue::TRUE)
            .map_err(|e| browser(name, &e))?;
        // The request's own promise settles when the lock is let go; nothing waits for it.
        let _ = request_lock(name, &options, callback.as_ref().unchecked_ref());
        let got = JsFuture::from(granted)
            .await
            .map_err(|e| browser(name, &e))?
            .as_bool()
            .unwrap_or(false);
        if !got {
            return Ok(None);
        }
        let release = release
            .borrow_mut()
            .take()
            .ok_or_else(|| browser_message(name, "the lock was granted without a hold"))?;
        write_holder_record(&key);
        Ok(Some(Held {
            release,
            key,
            _callback: callback,
        }))
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(storage) = window().and_then(|w| w.local_storage().ok().flatten()) {
            // A record left behind names a holder the next refusal would not find holding.
            let _ = storage.remove_item(&self.key);
        }
        // A resolve function does not throw.
        let _ = self.release.call0(&JsValue::NULL);
    }
}

impl BrowserFolder {
    /// A look at the changes other programs made, for a local folder; `None` for a private
    /// folder, which only this tab writes.
    pub fn poll(&self) -> Option<BrowserPoll> {
        (self.kind == Kind::Local).then(|| BrowserPoll {
            folder: self.clone(),
        })
    }

    /// The writes of `files`, to be taken from the folder.
    pub fn writes(&self, files: Vec<(String, Option<Vec<u8>>)>) -> BrowserWrites {
        BrowserWrites {
            folder: self.clone(),
            files,
        }
    }
}

/// Writes `bytes` into the file `name` of `folder` after what `stays` of it, made when it is
/// missing, `path` naming it in an error; the file as the browser holds it then. A reader sees the
/// file before the write or after it, since the browser puts what a stream wrote in the file's
/// place as the stream closes.
async fn put_file(
    folder: &FileSystemDirectoryHandle,
    name: &str,
    bytes: &[u8],
    stays: Stays,
    path: &str,
) -> Result<File, SessionError> {
    let options = FileSystemGetFileOptions::new();
    options.set_create(true);
    let handle: FileSystemFileHandle =
        JsFuture::from(folder.get_file_handle_with_options(name, &options))
            .await
            .map_err(|e| browser(path, &e))?
            .unchecked_into();
    let options = FileSystemCreateWritableOptions::new();
    options.set_keep_existing_data(stays == Stays::All);
    let stream: FileSystemWritableFileStream =
        JsFuture::from(handle.create_writable_with_options(&options))
            .await
            .map_err(|e| browser(path, &e))?
            .unchecked_into();
    if stays == Stays::All {
        let end = file_of(&handle, path).await?.size();
        let moved = stream.seek_with_f64(end).map_err(|e| browser(path, &e))?;
        JsFuture::from(moved).await.map_err(|e| browser(path, &e))?;
    }
    // The bytes are copied out of the module's memory first: a view of it may be read after
    // the call returns, when the memory has moved on (WebKit reads it so, and writes what
    // the memory holds by then).
    let written = stream
        .write_with_js_u8_array(&Uint8Array::from(bytes))
        .map_err(|e| browser(path, &e))?;
    JsFuture::from(written)
        .await
        .map_err(|e| browser(path, &e))?;
    JsFuture::from(stream.close())
        .await
        .map_err(|e| browser(path, &e))?;
    file_of(&handle, path).await
}

/// The holder a refused tab reads: the title and the time the holding tab left.
fn holder_record(key: &str) -> Option<Holder> {
    let storage = window()?.local_storage().ok().flatten()?;
    let text = storage.get_item(key).ok().flatten()?;
    let (title, opened) = text.split_once('\n')?;
    Some(Holder {
        pid: 0,
        program: title.to_owned(),
        tab_opened: Some(opened.to_owned()),
    })
}

/// Leaves this tab's title and the time it took the lock for a tab the lock refuses.
fn write_holder_record(key: &str) {
    let Some(w) = window() else {
        return;
    };
    let title = w.document().map(|d| d.title()).unwrap_or_default();
    let opened: String = Date::new_0().to_iso_string().into();
    if let Ok(Some(storage)) = w.local_storage() {
        // Without the record a refused tab names no holder; the lock holds all the same.
        let _ = storage.set_item(key, &format!("{title}\n{opened}"));
    }
}

/// The root of the origin private file system's document folders, named by the product's
/// storage prefix; while the browser holds none of that name, the first root an earlier version
/// kept (read and written where it is, as the browser moves no folder), else a new one.
async fn private_root(folder: &DocumentFolder) -> Result<FileSystemDirectoryHandle, SessionError> {
    let root_name = &folder.storage_prefix();
    let navigator = window()
        .ok_or_else(|| browser_message(root_name, "no window"))?
        .navigator();
    let root: FileSystemDirectoryHandle = JsFuture::from(navigator.storage().get_directory())
        .await
        .map_err(|e| browser(root_name, &e))?
        .unchecked_into();
    for name in std::iter::once(root_name.clone()).chain(folder.earlier_storage_prefixes()) {
        // A root that is not there answers NotFoundError; the next name is tried.
        if let Ok(found) = directory(&root, &name, false, &name).await {
            return Ok(found);
        }
    }
    directory(&root, root_name, true, root_name).await
}

/// The entries of `folder` by name, as the browser lists them; `path` names the folder in an
/// error.
async fn entries_of(
    folder: &FileSystemDirectoryHandle,
    path: &str,
) -> Result<Vec<(String, FileSystemHandle)>, SessionError> {
    let entries: AsyncIterator = folder.entries();
    let mut out = Vec::new();
    loop {
        let next = JsFuture::from(entries.next().map_err(|e| browser(path, &e))?)
            .await
            .map_err(|e| browser(path, &e))?;
        let done = Reflect::get(&next, &"done".into())
            .ok()
            .and_then(|d| d.as_bool());
        if done.unwrap_or(true) {
            return Ok(out);
        }
        let pair: Array = Reflect::get(&next, &"value".into())
            .map_err(|e| browser(path, &e))?
            .unchecked_into();
        let name = pair.get(0).as_string().unwrap_or_default();
        out.push((name, pair.get(1).unchecked_into()));
    }
}

/// The folder `name` inside `parent`, made when `create`.
async fn directory(
    parent: &FileSystemDirectoryHandle,
    name: &str,
    create: bool,
    path: &str,
) -> Result<FileSystemDirectoryHandle, SessionError> {
    let options = FileSystemGetDirectoryOptions::new();
    options.set_create(create);
    JsFuture::from(parent.get_directory_handle_with_options(name, &options))
        .await
        .map(JsCast::unchecked_into)
        .map_err(|e| browser(path, &e))
}

async fn file_of(handle: &FileSystemFileHandle, path: &str) -> Result<File, SessionError> {
    JsFuture::from(handle.get_file())
        .await
        .map(JsCast::unchecked_into)
        .map_err(|e| browser(path, &e))
}

async fn bytes_of(file: &File, path: &str) -> Result<Vec<u8>, SessionError> {
    let buffer = JsFuture::from(file.array_buffer())
        .await
        .map_err(|e| browser(path, &e))?;
    Ok(Uint8Array::new(&buffer).to_vec())
}

/// Whether the browser's error says the entry is not there (a `DOMException` named
/// `NotFoundError`).
fn is_not_found(error: &JsValue) -> bool {
    Reflect::get(error, &"name".into())
        .ok()
        .and_then(|n| n.as_string())
        .is_some_and(|n| n == "NotFoundError")
}

/// The browser's refusal at `path`.
fn browser(path: &str, error: &JsValue) -> SessionError {
    let message = error
        .dyn_ref::<JsError>()
        .map(|e| String::from(e.message()))
        .or_else(|| error.as_string())
        .unwrap_or_else(|| format!("{error:?}"));
    browser_message(path, &message)
}

fn browser_message(path: &str, message: &str) -> SessionError {
    SessionError::Browser {
        path: path.to_owned(),
        message: message.to_owned(),
    }
}

/// What a session writing a browser folder holds of it: the folder, its lock, and the paths
/// its changes touched that the host has not taken to write yet.
pub struct BrowserPlace {
    pub folder: BrowserFolder,
    pub _lock: BrowserLock,
    pub unwritten: RefCell<BTreeSet<String>>,
}
