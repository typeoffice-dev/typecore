//! A folder whose files others write, a team's shared folder ([`SharedFolder`]), read without
//! following a link: who writes there can lead one to a file of the reader's own, which would be
//! read as a file of the folder and handed on with what is made of it.
//!
//! No link is followed wherever it leads, one that stays inside the folder among them: where it
//! leads can change after it was looked at. A folder kept in step by a service may hold a link
//! in good faith, so one is left out and told, and the rest is read.
//!
//! The folder itself is the reader's choice: a link that names it is followed.

use std::io;
use std::path::{Path, PathBuf};

use crate::confine::check_deck_path;
use crate::unfollowed::{EntryKind, Stands, is_absent, list_under, open_under, read_most};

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
