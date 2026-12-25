//! A folder whose files others write, a team's shared folder ([`SharedFolder`]), read and written
//! without following a link: who writes there can lead one to a file of the reader's own, which
//! would be read as a file of the folder and handed on with what is made of it, or written over.
//!
//! No link is followed wherever it leads, one that stays inside the folder among them: where it
//! leads can change after it was looked at. A folder kept in step by a service may hold a link
//! in good faith, so one is left out and told, and the rest is read.
//!
//! The folder itself is the reader's choice: a link that names it is followed.

use std::io;
use std::path::{Path, PathBuf};

use crate::confine::check_deck_path;
use crate::unfollowed::{
    EntryKind, Over, Stands, is_absent, list_under, open_under, read_most, remove_under,
    write_under,
};

/// Such a folder, by its real location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedFolder {
    real: PathBuf,
}

/// What stands in a folder of a [`SharedFolder`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SharedEntries {
    /// The names of its files, in order.
    pub files: Vec<String>,
    /// The names of the folders in it, in order.
    pub folders: Vec<String>,
    /// The links left out by their paths under the shared folder, in order: those that stand in
    /// the folder, or the one that stands on the way to it.
    pub links: Vec<String>,
}

/// What became of a write into a [`SharedFolder`].
#[must_use]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SharedWrite {
    Written,
    /// Nothing was written: a link stands on the way, by its path under the shared folder.
    Link(String),
}

impl SharedFolder {
    /// The folder at `folder` of the disk.
    ///
    /// # Errors
    ///
    /// A path nothing stands at, or one that does not resolve.
    pub fn new(folder: &Path) -> io::Result<Self> {
        let real = folder.canonicalize()?;
        Ok(SharedFolder { real })
    }

    /// What stands in the folder at `path`, a `/`-separated path under this one, or in this one
    /// where `path` is empty; nothing where no folder stands there. A file or a folder of a name no
    /// path here can hold (`:`, `\`, bytes that are not UTF-8) is left out.
    ///
    /// # Errors
    ///
    /// A path that names a place outside the folder, a folder that does not read, and one that
    /// holds more than `most` entries of whatever kind.
    pub fn list(&self, path: &str, most: usize) -> io::Result<SharedEntries> {
        if !path.is_empty() {
            check_deck_path(path)?;
        }
        let mut out = SharedEntries::default();
        let entries = match list_under(&self.real, path, most) {
            Ok(Stands::There(entries)) => entries,
            Ok(Stands::Link(link)) => {
                out.links.push(link);
                return Ok(out);
            }
            Ok(Stands::Other) => return Ok(out),
            Err(e) if is_absent(&e) => return Ok(out),
            Err(e) => return Err(e),
        };
        for (name, kind) in entries {
            let named = check_deck_path(&name).is_ok();
            match kind {
                EntryKind::File if named => out.files.push(name),
                EntryKind::Folder if named => out.folders.push(name),
                EntryKind::Link if path.is_empty() => out.links.push(name),
                EntryKind::Link => out.links.push(format!("{path}/{name}")),
                EntryKind::File | EntryKind::Folder | EntryKind::Other => {}
            }
        }
        out.files.sort();
        out.folders.sort();
        out.links.sort();
        Ok(out)
    }

    /// The bytes of the file at `path`, a `/`-separated path under the folder; `None` where a link
    /// stands on the way or at the file, and for what is no regular file. What the file is, is
    /// asked of the handle it is read through.
    ///
    /// # Errors
    ///
    /// A path that names a place outside the folder, a file that does not read, and
    /// [`FileTooLarge`](io::ErrorKind::FileTooLarge) for one of more than `most` bytes, of which
    /// no more than those are read.
    pub fn read(&self, path: &str, most: u64) -> io::Result<Option<Vec<u8>>> {
        check_deck_path(path)?;
        let Stands::There(file) = open_under(&self.real, path)? else {
            return Ok(None);
        };
        match read_most(file, most)? {
            Some(bytes) => Ok(Some(bytes)),
            None => Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                format!("{path} holds more than {most} bytes"),
            )),
        }
    }

    /// Makes the file at `path`, a `/`-separated path under the folder where nothing stands yet,
    /// hold `bytes`, with the folders missing on the way to it.
    ///
    /// # Errors
    ///
    /// A path that names a place outside the folder,
    /// [`AlreadyExists`](io::ErrorKind::AlreadyExists) where something stands at it, a link too, and
    /// a file that does not write, of which nothing is left.
    pub fn create(&self, path: &str, bytes: &[u8]) -> io::Result<SharedWrite> {
        self.write(path, bytes, Over::Nothing)
    }

    /// Makes the file at `path` hold `bytes` in one step, so nobody reads half of it, with the
    /// folders missing on the way to it. A link that stands at it is replaced and not written
    /// through.
    ///
    /// # Errors
    ///
    /// A path that names a place outside the folder, and a file that does not write; what stood
    /// there stands then.
    pub fn replace(&self, path: &str, bytes: &[u8]) -> io::Result<SharedWrite> {
        self.write(path, bytes, Over::File)
    }

    fn write(&self, path: &str, bytes: &[u8], over: Over) -> io::Result<SharedWrite> {
        check_deck_path(path)?;
        written(path, write_under(&self.real, path, bytes, over)?)
    }

    /// Removes the file at `path`, a `/`-separated path under the folder; a link that stands at it
    /// is removed itself.
    ///
    /// # Errors
    ///
    /// A path that names a place outside the folder, one nothing stands at, and a file that is not
    /// removed.
    pub fn remove(&self, path: &str) -> io::Result<SharedWrite> {
        check_deck_path(path)?;
        written(path, remove_under(&self.real, path)?)
    }
}

/// What a write at `path` that stood so came to.
fn written(path: &str, stands: Stands<()>) -> io::Result<SharedWrite> {
    match stands {
        Stands::There(()) => Ok(SharedWrite::Written),
        Stands::Link(link) => Ok(SharedWrite::Link(link)),
        Stands::Other => Err(io::Error::new(
            io::ErrorKind::NotADirectory,
            format!("a file stands on the way to {path}"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::env::temp_dir;
    use std::fs;
    use std::process::id;

    use super::*;

    /// A folder of the test's own with a shared folder in it and files beside that one, removed
    /// when the test ends.
    struct Disk(PathBuf);

    impl Disk {
        fn new(name: &str) -> Self {
            let disk = temp_dir().join(format!("typecore-shared-{name}-{}", id()));
            // Left by a run that was stopped.
            let _ = fs::remove_dir_all(&disk);
            for folder in ["shared/a/b", "own"] {
                fs::create_dir_all(disk.join(folder)).unwrap();
            }
            for (path, text) in [
                ("shared/a/one.json", "one"),
                ("shared/a/b/two.json", "two"),
                ("own/secret.json", "secret"),
                ("own/two.json", "secret"),
            ] {
                fs::write(disk.join(path), text).unwrap();
            }
            Disk(disk)
        }

        fn shared(&self) -> SharedFolder {
            SharedFolder::new(&self.0.join("shared")).unwrap()
        }
    }

    impl Drop for Disk {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn entries(files: &[&str], folders: &[&str], links: &[&str]) -> SharedEntries {
        let owned = |of: &[&str]| of.iter().map(ToString::to_string).collect();
        SharedEntries {
            files: owned(files),
            folders: owned(folders),
            links: owned(links),
        }
    }

    #[test]
    fn a_folder_lists_its_files_and_reads_them() {
        let disk = Disk::new("plain");
        let shared = disk.shared();
        assert_eq!(shared.list("", 9).unwrap(), entries(&[], &["a"], &[]));
        assert_eq!(
            shared.list("a", 2).unwrap(),
            entries(&["one.json"], &["b"], &[])
        );
        assert!(shared.list("a", 1).is_err(), "a file and a folder");
        assert_eq!(shared.list("a/c", 9).unwrap(), SharedEntries::default());
        assert_eq!(
            shared.list("a/one.json", 9).unwrap(),
            SharedEntries::default(),
            "a file holds none"
        );
        assert_eq!(shared.read("a/b/two.json", 3).unwrap().unwrap(), b"two");
        assert!(shared.read("a/b", 3).unwrap().is_none(), "a folder");
        let absent = shared.read("a/none.json", 3).expect_err("nothing is there");
        assert_eq!(absent.kind(), io::ErrorKind::NotFound);
        assert!(shared.read("", 9).is_err(), "the folder itself is no file");
        for path in ["../own/secret.json", "/etc/hosts", "a//b", "a/./b"] {
            assert!(shared.read(path, 9).is_err(), "{path}");
            assert!(shared.list(path, 9).is_err(), "{path}");
        }
    }

    #[test]
    fn a_file_is_made_with_its_folders_where_nothing_stands() {
        let disk = Disk::new("made");
        let shared = disk.shared();
        let made = shared.create("c/d/new.json", b"new").unwrap();
        assert_eq!(made, SharedWrite::Written);
        assert_eq!(shared.read("c/d/new.json", 9).unwrap().unwrap(), b"new");
        let taken = shared.create("a/one.json", b"mine").expect_err("it stands");
        assert_eq!(taken.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(shared.read("a/one.json", 9).unwrap().unwrap(), b"one");
        assert!(shared.create("a/one.json/x", b"").is_err(), "in a file");
        for path in ["", "../own/new.json", "/new.json", "a//b", "a/./b"] {
            assert!(shared.create(path, b"").is_err(), "{path}");
            assert!(shared.replace(path, b"").is_err(), "{path}");
            assert!(shared.remove(path).is_err(), "{path}");
        }
        assert!(!disk.0.join("own/new.json").exists());
    }

    #[test]
    fn a_file_is_replaced_whole_and_removed() {
        let disk = Disk::new("replaced");
        let shared = disk.shared();
        for (path, text) in [("a/one.json", "other"), ("a/b/three.json", "three")] {
            let replaced = shared.replace(path, text.as_bytes()).unwrap();
            assert_eq!(replaced, SharedWrite::Written);
            assert_eq!(shared.read(path, 9).unwrap().unwrap(), text.as_bytes());
        }
        assert_eq!(
            shared.list("a/b", 9).unwrap(),
            entries(&["three.json", "two.json"], &[], &[]),
            "nothing is left of how it was written"
        );
        assert!(shared.replace("a/b", b"").is_err(), "a folder");
        assert_eq!(shared.list("a", 9).unwrap().folders, ["b"]);
        assert_eq!(shared.remove("a/one.json").unwrap(), SharedWrite::Written);
        assert!(shared.list("a", 9).unwrap().files.is_empty());
        let gone = shared.remove("a/one.json").expect_err("nothing is there");
        assert_eq!(gone.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn no_more_of_a_file_is_read_than_asked() {
        let disk = Disk::new("long");
        let refused = disk.shared().read("a/one.json", 2).expect_err("refused");
        assert_eq!(refused.kind(), io::ErrorKind::FileTooLarge);
    }

    #[cfg(unix)]
    mod links {
        use std::os::unix::fs::symlink;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::thread;

        use nix::sys::stat::Mode;
        use nix::unistd::mkfifo;

        use super::*;

        #[test]
        fn a_link_is_told_and_followed_nowhere() {
            let disk = Disk::new("links");
            let shared = disk.0.join("shared");
            symlink(disk.0.join("own/secret.json"), shared.join("a/out.json")).unwrap();
            symlink("one.json", shared.join("a/in.json")).unwrap();
            symlink("gone", shared.join("a/lost.json")).unwrap();
            symlink(disk.0.join("own"), shared.join("a/c")).unwrap();
            symlink("b", shared.join("a/d")).unwrap();
            symlink("a", shared.join("e")).unwrap();
            let of = disk.shared();
            assert_eq!(
                of.list("a", 9).unwrap(),
                entries(
                    &["one.json"],
                    &["b"],
                    &["a/c", "a/d", "a/in.json", "a/lost.json", "a/out.json"]
                )
            );
            assert_eq!(of.list("", 9).unwrap(), entries(&[], &["a"], &["e"]));
            for link in ["a/c", "a/d", "e"] {
                assert_eq!(of.list(link, 9).unwrap(), entries(&[], &[], &[link]));
            }
            for path in [
                "a/out.json",
                "a/in.json",
                "a/lost.json",
                "a/c/secret.json",
                "a/d/two.json",
            ] {
                assert!(of.read(path, 99).unwrap().is_none(), "{path}");
            }
        }

        /// Another program puts a link in the place of a folder and the folder back, over and
        /// over, while the folder is listed and a file in it read.
        #[test]
        fn a_folder_that_becomes_a_link_while_it_is_read_leads_nowhere() {
            const TIMES: usize = 2000;
            let disk = Disk::new("swapped");
            let (at, kept) = (disk.0.join("shared/a/b"), disk.0.join("shared/a/kept"));
            let own = disk.0.join("own");
            let of = disk.shared();
            let ended = AtomicBool::new(false);
            thread::scope(|scope| {
                scope.spawn(|| {
                    for _ in 0..TIMES {
                        fs::rename(&at, &kept).unwrap();
                        symlink(&own, &at).unwrap();
                        fs::remove_file(&at).unwrap();
                        fs::rename(&kept, &at).unwrap();
                    }
                    ended.store(true, Ordering::Relaxed);
                });
                while !ended.load(Ordering::Relaxed) {
                    let files = of.list("a/b", 9).unwrap().files;
                    assert!(files.is_empty() || files == ["two.json"], "{files:?}");
                    match of.read("a/b/two.json", 9) {
                        Ok(bytes) => assert!(bytes.is_none_or(|bytes| bytes == b"two")),
                        Err(e) => assert_eq!(e.kind(), io::ErrorKind::NotFound),
                    }
                }
            });
        }

        /// The files of the folder beside the shared one with what they hold.
        fn own(disk: &Disk) -> Vec<(String, Vec<u8>)> {
            let read = |entry: io::Result<fs::DirEntry>| {
                let entry = entry.unwrap();
                let name = entry.file_name().into_string().unwrap();
                (name, fs::read(entry.path()).unwrap())
            };
            let mut files: Vec<_> = fs::read_dir(disk.0.join("own"))
                .unwrap()
                .map(read)
                .collect();
            files.sort();
            files
        }

        #[test]
        fn nothing_is_written_through_a_link() {
            let disk = Disk::new("through");
            let shared = disk.0.join("shared");
            symlink(disk.0.join("own"), shared.join("a/c")).unwrap();
            symlink("c", shared.join("a/d")).unwrap();
            symlink(disk.0.join("own/secret.json"), shared.join("a/out.json")).unwrap();
            symlink(disk.0.join("own/lost.json"), shared.join("a/lost.json")).unwrap();
            let before = own(&disk);
            let of = disk.shared();
            for (link, path) in [("a/c", "a/c/secret.json"), ("a/d", "a/d/e/new.json")] {
                let told = SharedWrite::Link(link.to_owned());
                assert_eq!(of.create(path, b"mine").unwrap(), told, "{path}");
                assert_eq!(of.replace(path, b"mine").unwrap(), told, "{path}");
                assert_eq!(of.remove(path).unwrap(), told, "{path}");
            }
            for path in ["a/out.json", "a/lost.json"] {
                let taken = of.create(path, b"mine").expect_err("a link stands there");
                assert_eq!(taken.kind(), io::ErrorKind::AlreadyExists, "{path}");
                assert_eq!(of.replace(path, b"mine").unwrap(), SharedWrite::Written);
                assert_eq!(of.read(path, 9).unwrap().unwrap(), b"mine", "a file now");
            }
            symlink(disk.0.join("own/secret.json"), shared.join("a/last.json")).unwrap();
            assert_eq!(of.remove("a/last.json").unwrap(), SharedWrite::Written);
            assert_eq!(own(&disk), before);
        }

        /// Another program puts a link in the place of a folder and the folder back, over and
        /// over, while files are written in it.
        #[test]
        fn a_folder_that_becomes_a_link_while_it_is_written_in_leads_nowhere() {
            const TIMES: usize = 500;
            let disk = Disk::new("written");
            let (at, kept) = (disk.0.join("shared/a/b"), disk.0.join("shared/a/kept"));
            let own_folder = disk.0.join("own");
            let before = own(&disk);
            let of = disk.shared();
            let ended = AtomicBool::new(false);
            thread::scope(|scope| {
                scope.spawn(|| {
                    for _ in 0..TIMES {
                        fs::rename(&at, &kept).unwrap();
                        // A write that finds no folder there makes one.
                        while symlink(&own_folder, &at).is_err() {
                            let _ = fs::remove_dir_all(&at);
                        }
                        fs::remove_file(&at).unwrap();
                        while fs::rename(&kept, &at).is_err() {
                            let _ = fs::remove_dir_all(&at);
                        }
                    }
                    ended.store(true, Ordering::Relaxed);
                });
                while !ended.load(Ordering::Relaxed) {
                    // Where a write lands, or that it does not, depends on when the link stands.
                    let _ = of.create("a/b/new.json", b"mine");
                    let _ = of.replace("a/b/secret.json", b"mine");
                    let _ = of.remove("a/b/new.json");
                }
            });
            assert_eq!(own(&disk), before);
        }

        #[test]
        fn a_link_to_the_folder_itself_is_followed() {
            let disk = Disk::new("itself");
            symlink("shared", disk.0.join("team")).unwrap();
            let of = SharedFolder::new(&disk.0.join("team")).unwrap();
            assert_eq!(of, disk.shared());
            assert_eq!(of.read("a/one.json", 3).unwrap().unwrap(), b"one");
        }

        #[test]
        fn a_name_no_path_can_hold_is_left_out() {
            let disk = Disk::new("names");
            fs::write(disk.0.join("shared/a/b/c:d.json"), "").unwrap();
            fs::create_dir(disk.0.join("shared/a/b/e\\f")).unwrap();
            let found = disk.shared().list("a/b", 9).unwrap();
            assert_eq!(found, entries(&["two.json"], &[], &[]));
        }

        #[test]
        fn a_pipe_is_neither_listed_nor_waited_for() {
            let disk = Disk::new("pipe");
            mkfifo(&disk.0.join("shared/a/pipe.json"), Mode::S_IRWXU).unwrap();
            let of = disk.shared();
            assert_eq!(
                of.list("a", 9).unwrap(),
                entries(&["one.json"], &["b"], &[])
            );
            assert!(of.read("a/pipe.json", 9).unwrap().is_none());
        }
    }
}
