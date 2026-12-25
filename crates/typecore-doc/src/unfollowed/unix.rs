//! Each name is opened in the handle of the folder before it.

use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::path::Path;

use nix::NixPath;
use nix::dir::{Dir, Type};
use nix::errno::Errno;
use nix::fcntl::{AtFlags, OFlag, openat, renameat};
use nix::sys::stat::{Mode, SFlag, fstatat, mkdirat};
use nix::unistd::{UnlinkatFlags, unlinkat};

use super::{EntryKind, Stands, UNFOLLOWED, fill, too_many};

/// What a new file and a new folder may be used for, less what the process keeps back.
const FILE_MODE: Mode = Mode::from_bits_truncate(0o666);
const FOLDER_MODE: Mode = Mode::from_bits_truncate(0o777);

pub(super) fn open_under(root: &Path, path: &str) -> io::Result<Stands<File>> {
    open_from(root, path, OFlag::empty(), false)
}

/// Writes `bytes` as the new file `first` of the folder at `folder` under `root` and gives it
/// the name `name`.
pub(super) fn write_in(
    (root, folder): (&Path, &str),
    (first, name): (&OsStr, &OsStr),
    bytes: &[u8],
) -> io::Result<Stands<()>> {
    let folder = match open_from(root, folder, OFlag::O_DIRECTORY, true)? {
        Stands::There(folder) => folder,
        Stands::Link(link) => return Ok(Stands::Link(link)),
        Stands::Other => return Ok(Stands::Other),
    };
    let new = OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_CLOEXEC | UNFOLLOWED;
    let file = again(|| openat(&folder, first, new, FILE_MODE))?;
    let written = fill(File::from(file), bytes).and_then(|()| {
        if first != name {
            renameat(&folder, first, &folder, name)?;
        }
        Ok(())
    });
    if written.is_err() {
        // The half-written file this call made is not left behind; its own error is not the
        // one that matters.
        let _ = unlinkat(&folder, first, UnlinkatFlags::NoRemoveDir);
    }
    written.map(Stands::There)
}

pub(super) fn remove_in((root, folder): (&Path, &str), name: &OsStr) -> io::Result<Stands<()>> {
    let folder = match open_from(root, folder, OFlag::O_DIRECTORY, false)? {
        Stands::There(folder) => folder,
        Stands::Link(link) => return Ok(Stands::Link(link)),
        Stands::Other => return Ok(Stands::Other),
    };
    unlinkat(&folder, name, UnlinkatFlags::NoRemoveDir)?;
    Ok(Stands::There(()))
}

pub(super) fn list_under(
    root: &Path,
    path: &str,
    most: usize,
) -> io::Result<Stands<Vec<(String, EntryKind)>>> {
    let folder = match open_from(root, path, OFlag::O_DIRECTORY, false)? {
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

/// What `call` gives once no signal comes while it waits for the disk.
fn again<T>(mut call: impl FnMut() -> nix::Result<T>) -> nix::Result<T> {
    loop {
        match call() {
            Err(Errno::EINTR) => {}
            answered => return answered,
        }
    }
}

/// What stands at `path` under `root`, opened with `last` besides what every open asks; with
/// `make`, the folders missing on the way and there are made.
fn open_from(root: &Path, path: &str, last: OFlag, make: bool) -> io::Result<Stands<File>> {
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
        let open = || again(|| openat(&at, part, read | kind, Mode::empty()));
        let opened = match open() {
            Err(Errno::ENOENT) if make => {
                match mkdirat(&at, part, FOLDER_MODE) {
                    // Another program may have made it since.
                    Ok(()) | Err(Errno::EEXIST) => {}
                    Err(e) => return Err(e.into()),
                }
                open()
            }
            opened => opened,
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
