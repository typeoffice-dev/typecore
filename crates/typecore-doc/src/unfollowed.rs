//! Opening the file or the folder that stands at a path and none a link leads to, without
//! waiting for what stands there, and reading no more of a file than was asked.
//!
//! What a file is, is told by the handle it is read through: a path looked at before the open
//! may name another file by then. Under a folder ([`open_under`], [`list_under`]) every folder on
//! the way is held open while the next name is opened in it, so one that is moved away and
//! replaced by a link in the meantime leads nowhere else.

use std::fs::File;
use std::io::{self, Read as _};
use std::path::Path;

#[cfg(unix)]
use nix::fcntl::OFlag;

/// What stands at a path under a folder.
#[cfg(any(unix, windows))]
pub(crate) enum Stands<T> {
    /// What was asked for.
    There(T),
    /// A link, by its path under the folder: the one at the path, or the first on the way to it.
    Link(String),
    /// Neither what was asked for nor a link.
    Other,
}

/// What an entry of a folder is.
#[cfg(any(unix, windows))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryKind {
    /// A regular file.
    File,
    Folder,
    Link,
    Other,
}

/// How a file is opened: a link in the last component is not followed, and a FIFO's writer or a
/// device is not waited for.
#[cfg(unix)]
const UNFOLLOWED: OFlag = OFlag::O_NONBLOCK.union(OFlag::O_NOFOLLOW);

/// Opens `path` for reading without waiting for a FIFO's writer and without following a link
/// in its last component.
#[cfg(unix)]
pub(crate) fn open(path: &Path) -> io::Result<File> {
    use std::fs::OpenOptions;
    use std::os::unix::fs::OpenOptionsExt as _;
    OpenOptions::new()
        .read(true)
        .custom_flags(UNFOLLOWED.bits())
        .open(path)
}

#[cfg(not(unix))]
pub(crate) fn open(path: &Path) -> io::Result<File> {
    File::open(path)
}

/// Opens the regular file at `path`, a `/`-separated path under the folder `root`.
///
/// # Errors
///
/// A path nothing stands at, and what does not open.
#[cfg(any(unix, windows))]
pub(crate) fn open_under(root: &Path, path: &str) -> io::Result<Stands<File>> {
    Ok(match system::open_under(root, path)? {
        Stands::There(file) if !file.metadata()?.is_file() => Stands::Other,
        stands => stands,
    })
}

/// The entries of the folder at `path`, a `/`-separated path under the folder `root`, or of
/// `root` where `path` is empty, in no order: the names that are UTF-8, each with what it is.
///
/// # Errors
///
/// A path nothing stands at, a folder that does not read, and one of more than `most` entries.
#[cfg(any(unix, windows))]
pub(crate) fn list_under(
    root: &Path,
    path: &str,
    most: usize,
) -> io::Result<Stands<Vec<(String, EntryKind)>>> {
    system::list_under(root, path, most)
}

#[cfg(any(unix, windows))]
fn too_many(path: &str, most: usize) -> io::Error {
    io::Error::other(format!("{path} holds more than {most} entries"))
}

/// Each name is opened in the handle of the folder before it.
#[cfg(unix)]
mod system {
    use std::fs::File;
    use std::io;
    use std::os::fd::{AsFd, OwnedFd};
    use std::path::Path;

    use nix::NixPath;
    use nix::dir::{Dir, Type};
    use nix::errno::Errno;
    use nix::fcntl::{AtFlags, OFlag, openat};
    use nix::sys::stat::{Mode, SFlag, fstatat};

    use super::{EntryKind, Stands, UNFOLLOWED, too_many};

    pub(super) fn open_under(root: &Path, path: &str) -> io::Result<Stands<File>> {
        open_from(root, path, OFlag::empty())
    }

    pub(super) fn list_under(
        root: &Path,
        path: &str,
        most: usize,
    ) -> io::Result<Stands<Vec<(String, EntryKind)>>> {
        let folder = match open_from(root, path, OFlag::O_DIRECTORY)? {
            Stands::There(folder) => folder,
            Stands::Link(link) => return Ok(Stands::Link(link)),
            Stands::Other => return Ok(Stands::Other),
        };
        let mut folder = Dir::from_fd(OwnedFd::from(folder))?;
        let mut entries = Vec::new();
        let mut unknown = Vec::new();
        let mut seen = 0;
        for entry in folder.iter() {
            let entry = entry?;
            // The folder itself and the one it stands in.
            if [c".", c".."].contains(&entry.file_name()) {
                continue;
            }
            seen += 1;
            if seen > most {
                return Err(too_many(path, most));
            }
            let Ok(name) = entry.file_name().to_str() else {
                continue;
            };
            let kind = match entry.file_type() {
                Some(Type::File) => EntryKind::File,
                Some(Type::Directory) => EntryKind::Folder,
                Some(Type::Symlink) => EntryKind::Link,
                Some(_) => EntryKind::Other,
                None => {
                    unknown.push(entries.len());
                    EntryKind::Other
                }
            };
            entries.push((name.to_owned(), kind));
        }
        // Some file systems do not tell what an entry is where they list it.
        for at in unknown {
            let (name, kind) = &mut entries[at];
            *kind = kind_of(&folder, name.as_str())?;
        }
        Ok(Stands::There(entries))
    }

    /// What stands at `path` under `root`, opened with `last` besides what every open asks.
    fn open_from(root: &Path, path: &str, last: OFlag) -> io::Result<Stands<File>> {
        let read = OFlag::O_RDONLY | OFlag::O_CLOEXEC | UNFOLLOWED;
        let mut at = File::open(root)?;
        let mut walked = 0;
        for part in path.split_terminator('/') {
            walked += part.len();
            let kind = if walked == path.len() {
                last
            } else {
                OFlag::O_DIRECTORY
            };
            let opened = loop {
                match openat(&at, part, read | kind, Mode::empty()) {
                    // A signal came while the open waited for the disk.
                    Err(Errno::EINTR) => {}
                    opened => break opened,
                }
            };
            at = match opened {
                Ok(opened) => File::from(opened),
                // Which of the two a link is refused by depends on the system.
                Err(Errno::ELOOP | Errno::ENOTDIR) => {
                    return Ok(match kind_of(&at, part)? {
                        EntryKind::Link => Stands::Link(path[..walked].to_owned()),
                        EntryKind::File | EntryKind::Folder | EntryKind::Other => Stands::Other,
                    });
                }
                Err(e) => return Err(e.into()),
            };
            // The separator.
            walked += 1;
        }
        Ok(Stands::There(at))
    }

    /// What the name `name` in `folder` is; [`EntryKind::Other`] where nothing has it by now.
    fn kind_of(folder: impl AsFd, name: &(impl NixPath + ?Sized)) -> io::Result<EntryKind> {
        let stat = match fstatat(folder, name, AtFlags::AT_SYMLINK_NOFOLLOW) {
            Ok(stat) => stat,
            Err(Errno::ENOENT) => return Ok(EntryKind::Other),
            Err(e) => return Err(e.into()),
        };
        let kind = SFlag::from_bits_truncate(stat.st_mode) & SFlag::S_IFMT;
        Ok(match kind {
            SFlag::S_IFREG => EntryKind::File,
            SFlag::S_IFDIR => EntryKind::Folder,
            SFlag::S_IFLNK => EntryKind::Link,
            _ => EntryKind::Other,
        })
    }
}

/// A name is opened by its path here, so everything on the way is held by a handle that lets
/// nobody move or remove it, and a held folder is looked at through that handle. An empty folder
/// can still be made a junction in place while it is held; what is held is looked at once more
/// after the last open, which leaves only one made a junction and a folder again in between.
#[cfg(windows)]
mod system {
    use std::fs::{self, File, OpenOptions};
    use std::io;
    use std::os::windows::fs::OpenOptionsExt as _;
    use std::path::{Path, PathBuf};

    use super::{EntryKind, Stands, too_many};

    // The names and values of the Windows API (`CreateFileW`).
    const FILE_SHARE_READ: u32 = 0x1;
    const FILE_SHARE_WRITE: u32 = 0x2;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;

    pub(super) fn open_under(root: &Path, path: &str) -> io::Result<Stands<File>> {
        held(root, path, |at| File::open(at))
    }

    pub(super) fn list_under(
        root: &Path,
        path: &str,
        most: usize,
    ) -> io::Result<Stands<Vec<(String, EntryKind)>>> {
        held(root, path, |folder| {
            let mut entries = Vec::new();
            for (at, entry) in fs::read_dir(folder)?.enumerate() {
                let entry = entry?;
                if at >= most {
                    return Err(too_many(path, most));
                }
                let kind = entry.file_type()?;
                // A junction is a link to this too.
                let kind = if kind.is_symlink() {
                    EntryKind::Link
                } else if kind.is_file() {
                    EntryKind::File
                } else if kind.is_dir() {
                    EntryKind::Folder
                } else {
                    EntryKind::Other
                };
                if let Ok(name) = entry.file_name().into_string() {
                    entries.push((name, kind));
                }
            }
            Ok(entries)
        })
    }

    /// What `open` gives of the place at `path` under `root` while all on the way to it, itself
    /// among them, is held.
    fn held<T>(
        root: &Path,
        path: &str,
        open: impl FnOnce(&PathBuf) -> io::Result<T>,
    ) -> io::Result<Stands<T>> {
        let mut at = root.to_path_buf();
        let mut walked = 0;
        let mut ways: Vec<(File, &str)> = Vec::new();
        for part in path.split_terminator('/') {
            walked += part.len();
            at.push(part);
            let handle = OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .open(&at)?;
            if handle.metadata()?.is_symlink() {
                return Ok(Stands::Link(path[..walked].to_owned()));
            }
            ways.push((handle, &path[..walked]));
            // The separator.
            walked += 1;
        }
        let opened = open(&at)?;
        for (handle, way) in &ways {
            if handle.metadata()?.is_symlink() {
                return Ok(Stands::Link((*way).to_owned()));
            }
        }
        Ok(Stands::There(opened))
    }
}

/// Whether `e` says that nothing stands at a path: no such name, or a file on the way to it.
#[cfg(any(unix, windows))]
pub(crate) fn is_absent(e: &io::Error) -> bool {
    use io::ErrorKind::{NotADirectory, NotFound};
    matches!(e.kind(), NotFound | NotADirectory)
}

/// The bytes of `file`, or `None` where it holds more than `most`: the reading stops there,
/// whatever length the file told, since it may grow while it is read.
pub(crate) fn read_most(file: File, most: u64) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    // One byte past the most tells a file that does not fit.
    file.take(most.saturating_add(1)).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= most).then_some(bytes))
}
