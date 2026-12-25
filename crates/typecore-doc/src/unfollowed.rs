//! Opening the file or the folder that stands at a path and none a link leads to, without
//! waiting for what stands there, reading no more of a file than was asked, and writing one where
//! no link leads.
//!
//! What a file is, is told by the handle it is read through: a path looked at before the open
//! may name another file by then. Under a folder ([`open_under`], [`list_under`],
//! [`write_under`]) every folder on the way is held open while the next name is opened in it, so
//! one that is moved away and replaced by a link in the meantime leads nowhere else.

#[cfg(any(unix, windows))]
use std::ffi::{OsStr, OsString};
use std::fs::File;
#[cfg(any(unix, windows))]
use std::io::Write as _;
use std::io::{self, Read as _};
use std::path::Path;

#[cfg(unix)]
#[path = "unfollowed/unix.rs"]
mod system;
#[cfg(windows)]
#[path = "unfollowed/windows.rs"]
mod system;

#[cfg(unix)]
use nix::fcntl::OFlag;

#[cfg(any(unix, windows))]
use crate::confine::temporary_name;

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

/// What a file that is written may take the place of.
#[cfg(any(unix, windows))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Over {
    Nothing,
    /// The file of its name, or a link of that name, which is not written through.
    File,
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

/// Makes the file at `path`, a `/`-separated path under the folder `root`, hold `bytes`, with the
/// folders missing on the way to it. One that takes another's place does so in one step, so
/// nobody reads half of it.
///
/// # Errors
///
/// [`AlreadyExists`](io::ErrorKind::AlreadyExists) where it may take the place of nothing and
/// something stands there, and what does not write; nothing is left of it then.
#[cfg(any(unix, windows))]
pub(crate) fn write_under(
    root: &Path,
    path: &str,
    bytes: &[u8],
    over: Over,
) -> io::Result<Stands<()>> {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let first = match over {
        Over::Nothing => OsString::from(name),
        Over::File => temporary_name(OsStr::new(name)),
    };
    system::write_in((root, folder), (first.as_os_str(), OsStr::new(name)), bytes)
}

/// Removes the file at `path`, a `/`-separated path under the folder `root`; a link there is
/// removed itself.
///
/// # Errors
///
/// A path nothing stands at, and what is no file.
#[cfg(any(unix, windows))]
pub(crate) fn remove_under(root: &Path, path: &str) -> io::Result<Stands<()>> {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    system::remove_in((root, folder), OsStr::new(name))
}

/// Writes `bytes` as all of `file`, a new one, through to the disk.
#[cfg(any(unix, windows))]
fn fill(mut file: File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(any(unix, windows))]
fn too_many(path: &str, most: usize) -> io::Error {
    io::Error::other(format!("{path} holds more than {most} entries"))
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
