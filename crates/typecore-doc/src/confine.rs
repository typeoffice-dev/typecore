//! Reading a document folder without leaving it: every file read as a document input resolves inside
//! the document folder's real location. A symbolic link anywhere on the way that leads out of the
//! folder, or a document path that names a place outside it, is refused with an error naming the
//! file; a link that stays inside the folder is followed. Writes are held to the same bound,
//! and the folders a write makes are made one at a time under folders already checked, so none
//! is made through a link.

use std::collections::BTreeSet;
use std::collections::hash_map::RandomState;
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::hash::{BuildHasher as _, Hasher as _};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::sources::disk_path;

/// A document folder by its real location, the bound every read under it is held to.
pub(crate) struct DeckRoot {
    /// The folder as given, which document paths are joined to.
    given: PathBuf,
    /// The folder with every link resolved.
    real: PathBuf,
}

impl DeckRoot {
    pub(crate) fn new(root: &Path) -> io::Result<Self> {
        Ok(DeckRoot {
            given: root.to_path_buf(),
            real: root.canonicalize()?,
        })
    }

    /// Where `path`, a file or folder under the given folder, really is, refused when that is
    /// outside the document folder. `name` is the document path the error names.
    pub(crate) fn resolve(&self, path: &Path, name: &str) -> io::Result<PathBuf> {
        let real = path.canonicalize()?;
        if real.starts_with(&self.real) {
            Ok(real)
        } else {
            Err(outside(name, &real, &self.real))
        }
    }

    /// The bytes of the document path `path`, refused when it is not a plain document path or resolves
    /// outside the document folder.
    pub(crate) fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        check_deck_path(path)?;
        let real = self.resolve(&disk_path(&self.given, path), path)?;
        std::fs::read(real)
    }

    /// Where the document path `path` is to be written or removed: every folder on the way
    /// resolved and held inside the document folder, missing ones made one at a time when
    /// `create` is set. With `follow_last`, a link at the file itself is resolved and held
    /// inside too; without, the file's own place is returned, so removing it removes the link.
    fn target(&self, path: &str, create: bool, follow_last: bool) -> io::Result<PathBuf> {
        check_deck_path(path)?;
        let parts: Vec<&str> = path.split('/').collect();
        let mut at = self.real.clone();
        for (i, part) in parts.iter().enumerate() {
            let last = i + 1 == parts.len();
            let next = at.join(part);
            match std::fs::symlink_metadata(&next) {
                Ok(meta) if meta.file_type().is_symlink() && (!last || follow_last) => {
                    at = match next.canonicalize() {
                        Ok(real) if real.starts_with(&self.real) => real,
                        Ok(real) => return Err(outside(path, &real, &self.real)),
                        Err(_) => return Err(outside(path, &next, &self.real)),
                    };
                }
                Ok(_) => at = next,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    if create && !last {
                        std::fs::create_dir(&next)?;
                    }
                    at = next;
                }
                Err(e) => return Err(e),
            }
        }
        Ok(at)
    }

    /// Hands every file under the folder to `visit` by document path, skipping entries `skip`
    /// names. A linked folder inside the document is walked once, however many links lead to it.
    pub(crate) fn walk(
        &self,
        skip: impl Fn(&str) -> bool,
        mut visit: impl FnMut(String, Vec<u8>),
    ) -> io::Result<()> {
        let mut seen = BTreeSet::from([self.real.clone()]);
        let mut dirs = vec![self.given.clone()];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir)? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if skip(&name) {
                    continue;
                }
                let path = entry.path();
                let relative = path
                    .strip_prefix(&self.given)
                    .map_err(|e| io::Error::other(e.to_string()))?
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                let kind = entry.file_type()?;
                let (is_dir, real) = if kind.is_symlink() {
                    let real = self.resolve(&path, &relative)?;
                    (real.is_dir(), real)
                } else {
                    (kind.is_dir(), path.clone())
                };
                if is_dir {
                    if !kind.is_symlink() || seen.insert(real) {
                        dirs.push(path);
                    }
                } else {
                    visit(relative, std::fs::read(&real)?);
                }
            }
        }
        Ok(())
    }
}

/// Reads the document path `path` of the document folder `root` as a document input: refused when `path`
/// is not a plain document path (an empty, `.` or `..` part, a leading `/`, a backslash or a
/// drive) or when it, or a link on its way, resolves outside the document folder.
pub fn read_deck_file(root: &Path, path: &str) -> io::Result<Vec<u8>> {
    DeckRoot::new(root)?.read(path)
}

/// Writes `bytes` at the document path `path` of the document folder `root`, making its missing folders
/// one at a time: refused, with nothing written, when `path` is not a plain document path or when a
/// folder on its way or the file itself is a link that leads outside the document folder.
pub fn write_deck_file(root: &Path, path: &str, bytes: &[u8]) -> io::Result<()> {
    let deck = DeckRoot::new(root)?;
    let target = deck.target(path, true, true)?;
    // The folder is checked again right before the write, in case a link replaced it since.
    let folder = target.parent().unwrap_or(&deck.real);
    deck.resolve(folder, path)?;
    write_by_rename(&target, bytes)
}

/// Writes `bytes` at `target` through a file beside it renamed into place, so a reader never
/// sees half a file and a link standing at `target` is replaced rather than written through.
/// The file beside it takes a random name and is created only where nothing stands, so a link
/// planted at that name is never written through.
pub fn write_by_rename(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let (temporary, mut file) = create_beside(target)?;
    let written = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| std::fs::rename(&temporary, target));
    if written.is_err() {
        // The half-written file this call created is not left behind; its own error is not
        // the one that matters.
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

/// A new file beside `target` under a random name, created only where nothing stands (a link
/// included), with another name tried when one is taken.
fn create_beside(target: &Path) -> io::Result<(PathBuf, File)> {
    let name = target
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "a file needs a name"))?;
    for _ in 0..16 {
        let mut temporary = OsString::from(".");
        temporary.push(name);
        temporary.push(format!(".{:016x}.tmp", random()));
        let temporary = target.with_file_name(temporary);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => return Ok((temporary, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!("no free temporary name beside {}", target.display()),
    ))
}

/// 64 random bits from the standard library's per-process random hash keys and the clock.
fn random() -> u64 {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u128(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    hasher.finish()
}

/// Removes the file at the document path `path` of the document folder `root`: refused when a folder on
/// its way leads outside the document folder. A link at the file itself is removed, not followed.
pub fn remove_deck_file(root: &Path, path: &str) -> io::Result<()> {
    let target = DeckRoot::new(root)?.target(path, false, false)?;
    std::fs::remove_file(target)
}

fn check_deck_path(path: &str) -> io::Result<()> {
    let plain = path
        .split('/')
        .all(|part| !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', ':']));
    if plain {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{path} is not a path inside the document folder"),
        ))
    }
}

fn outside(name: &str, real: &Path, root: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!(
            "{name} leads to {}, outside the document folder {}; a symbolic link is followed \
             only inside the document",
            real.display(),
            root.display()
        ),
    )
}
