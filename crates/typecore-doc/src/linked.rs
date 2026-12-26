//! Reading the files a document's pictures link (`typecore_model::linked`) from where the document
//! is, as PowerPoint reaches them: a relative target from the document's folder (the folder holding
//! a PPTX file, or a document folder itself), an absolute path or `file:` URL as written
//! (`testing/powerpoint-probes/pictures-text`, `links`). PowerPoint 16.114 for Mac loads a
//! reachable linked picture when it draws it and asks nothing first.
//!
//! [`LinkedReader`] reads a file only when the renderer asks for it, so only the targets drawn
//! pictures use are read, and keeps what it read (or that it reached nothing) for the reader's
//! life. A target is left unread, and draws as PowerPoint draws an unreachable link, when it
//! names a place [`LinkPlace::Elsewhere`] covers (a URL, a share, a device, a Windows drive, a
//! `file:` URL of another host), when it lies under an automounter's directory or on a
//! file system that is not local, when its canonical path is not a regular file (a FIFO or a
//! device is never opened), when the file is larger than [`MAX_LINKED_FILE`], or once the
//! reader has read [`MAX_LINKED_FILES`] files or [`MAX_LINKED_BYTES`] bytes. Targets naming the
//! same canonical path share one read. A web build makes no reader: it has no file system.
//!
//! A target's path is followed one component at a time (`local::resolve`): each component is
//! looked at only after the place before it is known to be local and not under an automounter's
//! directory, and the target of every link goes through the same steps, so no lookup reaches an
//! automounted or network place. The file is then opened without following a link in its last
//! component, and the handle is checked again. What remains is a directory on the path
//! replaced by a link between the walk and the open; the handle's file system is checked after
//! the open, but a lookup that swap sent to an automounter has been made by then.
//!
//! The reader's lock covers its maps and budgets only; a file is opened and read without it, so
//! a slow target holds up no other lookup. A budget is reached by what was committed under the
//! lock, so concurrent lookups never read past it.
//!
//! **Who reads.** The desktop apps read links, as PowerPoint does. The `typeslides` CLI and other
//! headless callers read them only when asked (`typeslides render --linked-files`), since a document from
//! anywhere could name any file on the machine. The bytes read are drawn; no writer of a
//! package copies them into the document.

mod local;
mod mounts;
mod walk;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use typecore_model::linked::{LinkPlace, LinkedSource, MAX_LINKED_FILE};

use crate::unfollowed::read_most;

/// The most files one reader reads.
pub const MAX_LINKED_FILES: usize = 256;

/// The most bytes one reader holds across its files.
pub const MAX_LINKED_BYTES: u64 = 512 * 1024 * 1024;

/// What a reader may read.
#[derive(Clone, Copy, Debug)]
struct Limits {
    /// The most files.
    files: usize,
    /// The most bytes across all files.
    bytes: u64,
    /// The most bytes of one file.
    file: u64,
}

impl Limits {
    const DEFAULT: Limits = Limits {
        files: MAX_LINKED_FILES,
        bytes: MAX_LINKED_BYTES,
        file: MAX_LINKED_FILE,
    };
}

/// The absolute `path` with every link on it followed, found without a lookup outside this
/// computer's own disks: each name is looked at only once the place before it is known to be local
/// and no automounter's. `None` for a path that reaches no file there. What a document links, a
/// sound or a video as a picture, is looked up only through here before a person confirmed it.
pub fn resolve_local(path: &Path) -> Option<PathBuf> {
    if !path.is_absolute() {
        return None;
    }
    walk::resolve(path, &local::automount_roots(), &walk::Walk::HOST)
}

/// Reads the files a document's pictures link from beside the document, each when first asked for.
#[derive(Debug)]
pub struct LinkedReader {
    /// The absolute folder relative targets are read from; `None` refuses every target, so
    /// a folder that cannot be told never falls back to the current directory.
    folder: Option<PathBuf>,
    limits: Limits,
    /// The directories an automounter fills, which no target under is looked up.
    automount: Vec<PathBuf>,
    state: Mutex<Held>,
}

/// What a reader has read.
#[derive(Debug, Default)]
struct Held {
    /// Each target asked for: its bytes, or `None` for one reaching no file.
    targets: HashMap<String, Option<Arc<[u8]>>>,
    /// The bytes read, by canonical path.
    paths: HashMap<PathBuf, Arc<[u8]>>,
    /// The bytes held across `paths`.
    held: u64,
}

impl LinkedReader {
    /// A reader of the links of a document living in `folder`: the document folder it was built from.
    /// A relative `folder` is anchored at the current directory now; an empty one reads
    /// nothing.
    pub fn new(folder: &Path) -> Self {
        Self::with_limits(folder, Limits::DEFAULT)
    }

    /// A reader of the links of a document read from the PPTX file `file`, from the folder holding
    /// it; `None` for a path with no folder (a root, an empty path).
    pub fn beside(file: &Path) -> Option<Self> {
        let file = std::path::absolute(file).ok()?;
        file.parent().map(Self::new)
    }

    fn with_limits(folder: &Path, limits: Limits) -> Self {
        Self {
            folder: std::path::absolute(folder).ok(),
            limits,
            automount: local::automount_roots(),
            state: Mutex::default(),
        }
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many distinct files the reader has read.
    pub fn files_read(&self) -> usize {
        self.held().paths.len()
    }

    /// How many bytes the reader holds.
    pub fn bytes_read(&self) -> u64 {
        self.held().held
    }

    /// The bytes of the file `target` names, asking `read` for the file at a path once the
    /// budgets leave room for it.
    fn get_with(
        &self,
        target: &str,
        read: &dyn Fn(&Path, u64) -> Option<Vec<u8>>,
    ) -> Option<Arc<[u8]>> {
        if let Some(known) = self.held().targets.get(target) {
            return known.clone();
        }
        let fetched = self.fetch(target, read);
        self.held()
            .targets
            .insert(target.to_owned(), fetched.clone());
        fetched
    }

    /// The bytes at the canonical path `target` names. The lock is taken to look at the maps
    /// and the budgets, and again to commit what was read; the file is opened and read between.
    fn fetch(
        &self,
        target: &str,
        read: &dyn Fn(&Path, u64) -> Option<Vec<u8>>,
    ) -> Option<Arc<[u8]>> {
        let path = place(self.folder.as_deref()?, target)?;
        let path = walk::resolve(&path, &self.automount, &walk::Walk::HOST)?;
        let room = {
            let state = self.held();
            if let Some(bytes) = state.paths.get(&path) {
                return Some(Arc::clone(bytes));
            }
            if state.paths.len() >= self.limits.files {
                return None;
            }
            self.limits
                .file
                .min(self.limits.bytes.saturating_sub(state.held))
        };
        if room == 0 {
            return None;
        }
        let bytes: Arc<[u8]> = Arc::from(read(&path, room)?);
        let len = bytes.len() as u64;
        let mut state = self.held();
        // Another lookup may have read the same file, or used up the budget, meanwhile.
        if let Some(known) = state.paths.get(&path) {
            return Some(Arc::clone(known));
        }
        if state.paths.len() >= self.limits.files
            || len > self.limits.bytes.saturating_sub(state.held)
        {
            return None;
        }
        state.held += len;
        state.paths.insert(path, Arc::clone(&bytes));
        Some(bytes)
    }
}

/// The bytes of the regular file at `path` on a local file system, or `None` for anything
/// else or a file past `room` bytes.
fn read_file(path: &Path, room: u64) -> Option<Vec<u8>> {
    let file = local::open_regular(path).ok().flatten()?;
    read_most(file, room).ok().flatten()
}

impl LinkedSource for LinkedReader {
    fn get(&self, target: &str) -> Option<Arc<[u8]>> {
        self.get_with(target, &read_file)
    }
}

/// The path `target` names from `folder`, or `None` for a place no local file system holds.
///
/// A target reaching outside the document's folder (`../x.png`, an absolute path) is read without
/// asking, as PowerPoint reads it: it loads every picture element holding an external link
/// with no prompt or block in front (measured in PowerPoint 16.114: every `pictures-text`
/// links run loaded linked files from outside the document's folder with no dialog).
fn place(folder: &Path, target: &str) -> Option<PathBuf> {
    match LinkPlace::of(target) {
        LinkPlace::Relative(segments) => {
            let mut path = folder.to_path_buf();
            path.extend(segments);
            Some(path)
        }
        LinkPlace::Absolute(path) => Some(PathBuf::from(path)),
        LinkPlace::Elsewhere => None,
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};

    use super::*;

    /// A fresh folder for one test.
    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("typeslides-linked-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reads_relative_and_absolute_targets_and_leaves_out_the_rest() {
        let dir = folder("places");
        let pics = dir.join("pics");
        fs::create_dir_all(&pics).unwrap();
        fs::write(pics.join("a b.png"), b"relative").unwrap();
        fs::write(dir.join("abs.png"), b"absolute").unwrap();
        let absolute = format!("file://{}", dir.join("abs.png").display());
        let reader = LinkedReader::new(&dir);
        assert_eq!(
            reader.get("pics/a%20b.png").as_deref(),
            Some(&b"relative"[..])
        );
        assert_eq!(reader.get(&absolute).as_deref(), Some(&b"absolute"[..]));
        assert_eq!(reader.get("pics/missing.png"), None);
        assert_eq!(reader.get("pics"), None, "a folder is no file");
        assert_eq!(reader.get("https://example.com/a.png"), None);
        assert_eq!(reader.files_read(), 2);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Only what is asked for is read; two targets naming one file share one read.
    #[test]
    fn reads_only_what_is_asked_and_once_a_file() {
        let dir = folder("once");
        fs::write(dir.join("a.png"), vec![7u8; 4096]).unwrap();
        fs::write(dir.join("unused.png"), b"never").unwrap();
        let reader = LinkedReader::new(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        let first = reader.get("a.png").unwrap();
        let second = reader.get("./sub/../a.png").unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(reader.files_read(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A crafted document naming shares and devices opens none of them.
    #[test]
    fn share_and_device_targets_are_never_opened() {
        let dir = folder("shares");
        let reader = LinkedReader::new(&dir);
        for target in [
            "\\\\attacker\\share\\a.png",
            "//attacker/share/a.png",
            "file://attacker/share/a.png",
            "\\\\?\\UNC\\attacker\\a.png",
            "%5C%5Cattacker%5Ca.png",
            "C:\\pics\\a.png",
            "file://attacker/a.png",
            "//attacker/a.png",
        ] {
            assert_eq!(reader.get(target), None, "{target}");
        }
        assert_eq!(reader.files_read(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A file past the per-file cap is left unread, and the reader stops at its file count.
    #[test]
    fn caps_hold() {
        let dir = folder("caps");
        // A sparse file one byte past the cap costs no disk.
        let big = File::create(dir.join("big.png")).unwrap();
        big.set_len(MAX_LINKED_FILE + 1).unwrap();
        for n in 0..=MAX_LINKED_FILES {
            fs::write(dir.join(format!("{n}.png")), [1u8]).unwrap();
        }
        let reader = LinkedReader::new(&dir);
        assert_eq!(reader.get("big.png"), None);
        for n in 0..MAX_LINKED_FILES {
            assert!(reader.get(&format!("{n}.png")).is_some(), "{n}");
        }
        assert_eq!(reader.get(&format!("{MAX_LINKED_FILES}.png")), None);
        assert_eq!(reader.files_read(), MAX_LINKED_FILES);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Dropping a reader releases every file it read.
    #[test]
    fn dropping_the_reader_releases_its_files() {
        let dir = folder("drop");
        fs::write(dir.join("a.png"), vec![7u8; 4096]).unwrap();
        let reader = LinkedReader::new(&dir);
        let held = reader.get("a.png").unwrap();
        drop(reader);
        assert_eq!(Arc::strong_count(&held), 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A FIFO a document names is not opened: the open of a FIFO waits for a writer.
    #[cfg(unix)]
    #[test]
    fn a_fifo_target_is_not_waited_on() {
        use nix::sys::stat::Mode;
        use std::sync::mpsc;
        use std::time::Duration;

        let dir = folder("fifo");
        nix::unistd::mkfifo(&dir.join("pipe.png"), Mode::S_IRWXU).unwrap();
        fs::write(dir.join("ok.png"), b"ok").unwrap();
        let reader = Arc::new(LinkedReader::new(&dir));
        let (sent, received) = mpsc::channel();
        let asker = Arc::clone(&reader);
        std::thread::spawn(move || {
            let fifo = asker.get("pipe.png");
            let absolute = asker.get(&format!("file://{}", dir.join("pipe.png").display()));
            let _ = sent.send((fifo, absolute));
        });
        let (fifo, absolute) = received
            .recv_timeout(Duration::from_secs(5))
            .expect("the lookup of a FIFO returned");
        assert_eq!((fifo, absolute), (None, None));
        assert_eq!(reader.get("ok.png").as_deref(), Some(&b"ok"[..]));
    }

    /// A device a document names is not read.
    #[cfg(unix)]
    #[test]
    fn a_device_target_is_not_read() {
        let reader = LinkedReader::new(Path::new("/"));
        assert_eq!(reader.get("file:///dev/null"), None);
        assert_eq!(reader.get("/dev/zero"), None);
        assert_eq!(reader.files_read(), 0);
    }

    /// A target under an automounter's directory is refused before any lookup, by the name
    /// as written and by the name after `..` is resolved.
    #[test]
    fn automounter_targets_are_not_looked_up() {
        let dir = folder("automount");
        let reader = LinkedReader::new(&dir);
        let up = "../".repeat(dir.components().count());
        for target in [
            "file:///net/host/export/a.png",
            "/Network/Servers/host/a.png",
            "file:///System/Volumes/Data/net/host/a.png",
            &format!("{up}net/host/a.png"),
            "/tmp/../net/host/a.png",
        ] {
            assert_eq!(reader.get(target), None, "{target}");
        }
        assert_eq!(reader.files_read(), 0);
    }

    /// A target under a directory an automounter fills is not looked up, whether it is written
    /// as that directory or reaches it through a symbolic link.
    #[cfg(unix)]
    #[test]
    fn a_file_under_an_automounter_directory_is_not_read() {
        let dir = fs::canonicalize(folder("automount-dir")).unwrap();
        let auto = dir.join("auto");
        fs::create_dir_all(auto.join("host")).unwrap();
        fs::write(auto.join("host").join("a.png"), b"remote").unwrap();
        fs::write(dir.join("b.png"), b"local").unwrap();
        std::os::unix::fs::symlink(auto.join("host"), dir.join("link")).unwrap();
        let mut reader = LinkedReader::new(&dir);
        reader.automount = vec![auto.clone()];
        let absolute = format!("file://{}", auto.join("host").join("a.png").display());
        assert_eq!(reader.get(&absolute), None);
        assert_eq!(reader.get("auto/host/a.png"), None);
        assert_eq!(reader.get("link/a.png"), None, "through a symbolic link");
        assert_eq!(reader.get("b.png").as_deref(), Some(&b"local"[..]));
        assert_eq!(reader.files_read(), 1);
    }

    /// A file system mounted by an automounter is not local, though the path names no
    /// automounter directory.
    #[cfg(target_os = "macos")]
    #[test]
    fn an_automounted_file_system_is_not_local() {
        let mounts = std::process::Command::new("/sbin/mount").output().unwrap();
        let mounts = String::from_utf8_lossy(&mounts.stdout);
        let Some(autofs) = mounts
            .lines()
            .filter(|l| l.contains("(autofs"))
            .filter_map(|l| l.split(" on ").nth(1))
            .filter_map(|l| l.split(" (").next())
            .next()
        else {
            return;
        };
        assert!(!local::is_local(Path::new(autofs)), "{autofs}");
    }

    /// An outside-the-deck absolute path and a `..` path are read without asking, as
    /// PowerPoint reads them.
    #[test]
    fn a_target_outside_the_deck_folder_is_read() {
        let dir = folder("outside");
        let deck = dir.join("deck");
        fs::create_dir_all(&deck).unwrap();
        fs::write(dir.join("beside.png"), b"outside").unwrap();
        let reader = LinkedReader::new(&deck);
        assert_eq!(
            reader.get("../beside.png").as_deref(),
            Some(&b"outside"[..])
        );
        let absolute = format!("file://{}", dir.join("beside.png").display());
        assert_eq!(reader.get(&absolute).as_deref(), Some(&b"outside"[..]));
        assert_eq!(reader.files_read(), 1);
    }

    /// A reader with no folder reads nothing, not the current directory's files.
    #[test]
    fn an_empty_folder_reads_nothing() {
        let reader = LinkedReader::new(Path::new(""));
        assert_eq!(reader.get("Cargo.toml"), None);
        assert!(LinkedReader::beside(Path::new("/")).is_none());
        assert!(LinkedReader::beside(Path::new("")).is_none());
        assert!(LinkedReader::beside(Path::new("deck.pptx")).is_some());
    }

    /// Reading one file does not hold the lock: while a read is under way, another lookup
    /// completes.
    #[test]
    fn a_slow_read_holds_up_no_other_lookup() {
        use std::sync::mpsc;
        use std::time::Duration;

        let dir = folder("slow");
        fs::write(dir.join("slow.png"), b"slow").unwrap();
        fs::write(dir.join("fast.png"), b"fast").unwrap();
        let reader = Arc::new(LinkedReader::new(&dir));
        let (started, wait_started) = mpsc::channel();
        let (release, wait_release) = mpsc::channel::<()>();
        let slow = Arc::clone(&reader);
        let slow_read = std::thread::spawn(move || {
            let held_back = |path: &Path, room: u64| {
                let _ = started.send(());
                let _ = wait_release.recv_timeout(Duration::from_secs(30));
                read_file(path, room)
            };
            slow.get_with("slow.png", &held_back)
        });
        wait_started
            .recv_timeout(Duration::from_secs(30))
            .expect("the slow read began");
        let (sent, received) = mpsc::channel();
        let fast = Arc::clone(&reader);
        std::thread::spawn(move || {
            let _ = sent.send((fast.get("fast.png"), fast.files_read()));
        });
        let (fast_bytes, _) = received
            .recv_timeout(Duration::from_secs(5))
            .expect("a lookup ran while another file was being read");
        assert_eq!(fast_bytes.as_deref(), Some(&b"fast"[..]));
        release.send(()).unwrap();
        assert_eq!(slow_read.join().unwrap().as_deref(), Some(&b"slow"[..]));
        assert_eq!(reader.files_read(), 2);
    }

    /// Lookups from many threads never read past either budget.
    #[test]
    fn concurrent_lookups_cannot_overrun_the_budgets() {
        let dir = folder("race");
        for n in 0..64 {
            fs::write(dir.join(format!("{n}.png")), [n as u8; 100]).unwrap();
        }
        for (limits, files_at_most, bytes_at_most) in [
            (
                Limits {
                    files: 8,
                    bytes: 10_000,
                    file: 1_000,
                },
                8,
                800,
            ),
            (
                Limits {
                    files: 64,
                    bytes: 1_050,
                    file: 1_000,
                },
                10,
                1_000,
            ),
        ] {
            let reader = Arc::new(LinkedReader::with_limits(&dir, limits));
            let threads: Vec<_> = (0..16)
                .map(|t| {
                    let reader = Arc::clone(&reader);
                    std::thread::spawn(move || {
                        (0..64)
                            .filter_map(|n| reader.get(&format!("{}.png", (n + t * 4) % 64)))
                            .count()
                    })
                })
                .collect();
            for thread in threads {
                thread.join().unwrap();
            }
            assert_eq!(reader.files_read(), files_at_most, "{limits:?}");
            assert_eq!(reader.bytes_read(), bytes_at_most, "{limits:?}");
        }
    }
}
