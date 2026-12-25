//! A name is opened by its path here, so everything on the way is held by a handle that lets
//! nobody move or remove it, and a held folder is looked at through that handle. An empty folder
//! can still be made a junction in place while it is held; what is held is looked at once more
//! after the last open, which leaves only one made a junction and a folder again in between.

use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use super::{EntryKind, Stands, fill, too_many};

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

/// Writes `bytes` as the new file `first` of the folder at `folder` under `root` and gives it
/// the name `name`.
pub(super) fn write_in(
    (root, folder): (&Path, &str),
    (first, name): (&OsStr, &OsStr),
    bytes: &[u8],
) -> io::Result<Stands<()>> {
    let held = match hold(root, folder, true)? {
        Stands::There(held) => held,
        Stands::Link(link) => return Ok(Stands::Link(link)),
        Stands::Other => return Ok(Stands::Other),
    };
    let made = held.at.join(first);
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&made)?;
    // Nothing is written of it where the folder led elsewhere by the time it was made.
    let written = match held.link() {
        Ok(None) => fill(file, bytes).and_then(|()| {
            if first != name {
                fs::rename(&made, held.at.join(name))?;
            }
            Ok(Stands::There(()))
        }),
        Ok(Some(link)) => {
            drop(file);
            Ok(Stands::Link(link))
        }
        Err(e) => Err(e),
    };
    if !matches!(written, Ok(Stands::There(()))) {
        // The half-written file this call made is not left behind; its own error is not the
        // one that matters.
        let _ = fs::remove_file(&made);
    }
    written
}

pub(super) fn remove_in((root, folder): (&Path, &str), name: &OsStr) -> io::Result<Stands<()>> {
    held(root, folder, |folder| fs::remove_file(folder.join(name)))
}

/// What `open` gives of the place at `path` under `root` while all on the way to it, itself
/// among them, is held.
fn held<T>(
    root: &Path,
    path: &str,
    open: impl FnOnce(&PathBuf) -> io::Result<T>,
) -> io::Result<Stands<T>> {
    let held = match hold(root, path, false)? {
        Stands::There(held) => held,
        Stands::Link(link) => return Ok(Stands::Link(link)),
        Stands::Other => return Ok(Stands::Other),
    };
    let opened = open(&held.at)?;
    Ok(match held.link()? {
        Some(link) => Stands::Link(link),
        None => Stands::There(opened),
    })
}

/// A place under a folder with all on the way to it, itself among them, held by handles.
struct Held<'p> {
    at: PathBuf,
    ways: Vec<(File, &'p str)>,
}

impl Held<'_> {
    /// The path of the first of what is held that was made a link since.
    fn link(&self) -> io::Result<Option<String>> {
        for (handle, way) in &self.ways {
            if handle.metadata()?.is_symlink() {
                return Ok(Some((*way).to_owned()));
            }
        }
        Ok(None)
    }
}

/// Holds the place at `path` under `root`; with `make`, the folders missing on the way and
/// there are made.
fn hold<'p>(root: &Path, path: &'p str, make: bool) -> io::Result<Stands<Held<'p>>> {
    let mut at = root.to_path_buf();
    let mut walked = 0;
    let mut ways: Vec<(File, &str)> = Vec::new();
    for part in path.split_terminator('/') {
        walked += part.len();
        at.push(part);
        let open = || {
            OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .open(&at)
        };
        let handle = match open() {
            Err(e) if make && e.kind() == io::ErrorKind::NotFound => {
                match fs::create_dir(&at) {
                    // Another program may have made it since.
                    Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
                    _ => open()?,
                }
            }
            opened => opened?,
        };
        if handle.metadata()?.is_symlink() {
            return Ok(Stands::Link(path[..walked].to_owned()));
        }
        ways.push((handle, &path[..walked]));
        // The separator.
        walked += 1;
    }
    Ok(Stands::There(Held { at, ways }))
}
