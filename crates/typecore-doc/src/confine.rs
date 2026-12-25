//! Reading a document folder without leaving it: every file read as a document input resolves inside
//! the document folder's real location. A symbolic link anywhere on the way that leads out of the
//! folder, or a document path that names a place outside it, is refused with an error naming the
//! file; a link that stays inside the folder is followed. Writes are held to the same bound,
//! and the folders a write makes are made one at a time under folders already checked, so none
//! is made through a link. Nor does a write reach a hidden entry of the folder, which holds what
//! belongs to other programs, by a path that does not name it: through a link, or by another name
//! the system has for it (another case, a short name).
//!
//! Files made from a document and kept outside it (one for each row of a data file) go to a
//! folder of the disk, which [`folder_standing`] places by the same real locations.

use std::collections::BTreeSet;
use std::collections::hash_map::RandomState;
use std::env::current_dir;
use std::ffi::{OsStr, OsString};
use std::fs::{File, OpenOptions};
use std::hash::{BuildHasher as _, Hasher as _};
use std::io::{self, Write as _};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::skipped_in_document_folder;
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
        let mut named = parts.clone();
        named.retain(|part| skipped_in_document_folder(part));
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
                Ok(meta) => {
                    at = next;
                    // Removing a link reaches nothing of where it leads.
                    if meta.file_type().is_symlink() {
                        continue;
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    if create && !last {
                        std::fs::create_dir(&next)?;
                    }
                    at = next;
                    continue;
                }
                Err(e) => return Err(e),
            }
            if self.is_other_hidden(&at, &named)? {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!(
                        "{path} leads to {}, a hidden entry of the document folder it does not name",
                        at.display()
                    ),
                ));
            }
        }
        Ok(at)
    }

    /// Whether `at`, which stands inside the folder, is a hidden entry of it or in one, by the
    /// names the system has for them, that is none of those `named`.
    fn is_other_hidden(&self, at: &Path, named: &[&str]) -> io::Result<bool> {
        let real = at.canonicalize()?;
        let inside = real.strip_prefix(&self.real).unwrap_or(&real);
        Ok(inside.components().any(|part| {
            let part = part.as_os_str().to_string_lossy();
            skipped_in_document_folder(&part)
                && !named.iter().any(|name| name.eq_ignore_ascii_case(&part))
        }))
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

/// Whether something stands at the document path `path` of the document folder `root`, a link that
/// leads nowhere among it. Refused, with nothing told of the place, when `path` is not a plain
/// document path or when a folder on its way is a link that leads outside the document folder.
pub fn stands_in_deck(root: &Path, path: &str) -> io::Result<bool> {
    let place = DeckRoot::new(root)?.target(path, false, false)?;
    match place.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Writes `bytes` at the document path `path` of the document folder `root`, making its missing folders
/// one at a time: refused, with nothing written, when `path` is not a plain document path, when a
/// folder on its way or the file itself is a link that leads outside the document folder, and when
/// it reaches a hidden entry of the folder that it does not name.
pub fn write_deck_file(root: &Path, path: &str, bytes: &[u8]) -> io::Result<()> {
    let deck = DeckRoot::new(root)?;
    let target = deck.target(path, true, true)?;
    // The folder is checked again right before the write, in case a link replaced it since.
    let folder = target.parent().unwrap_or(&deck.real);
    deck.resolve(folder, path)?;
    write_by_rename(&target, bytes)
}

/// Adds `bytes` at the end of the file at the document path `path` of the document folder `root`,
/// making the file and its missing folders when they are not there: refused as
/// [`write_deck_file`] refuses a write. The file grows in place, in one write where the system
/// takes it at once, so what stood in it before is never written again.
pub fn append_deck_file(root: &Path, path: &str, bytes: &[u8]) -> io::Result<()> {
    let deck = DeckRoot::new(root)?;
    let target = deck.target(path, true, true)?;
    let folder = target.parent().unwrap_or(&deck.real);
    deck.resolve(folder, path)?;
    OpenOptions::new()
        .append(true)
        .create(true)
        .open(target)?
        .write_all(bytes)
}

/// The files that stand in the folder at the document path `folder` of the document folder
/// `root`, each by its name with its length in bytes, in name order: the folders in it and the
/// links are left out. A folder that is not there holds none.
pub fn list_deck_files(root: &Path, folder: &str) -> io::Result<Vec<(String, u64)>> {
    let entries = match std::fs::read_dir(DeckRoot::new(root)?.target(folder, false, true)?) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            files.push((name, entry.metadata()?.len()));
        }
    }
    files.sort();
    Ok(files)
}

/// Moves the file or the folder at the document path `from` of the document folder `root` to `to`,
/// where nothing stands yet: refused when a folder on either way leads outside the document
/// folder. A link at `from` itself is moved, not followed.
pub fn move_deck_entry(root: &Path, from: &str, to: &str) -> io::Result<()> {
    let deck = DeckRoot::new(root)?;
    let source = deck.target(from, false, false)?;
    let target = deck.target(to, true, false)?;
    if std::fs::symlink_metadata(&target).is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{to} is there already"),
        ));
    }
    std::fs::rename(source, target)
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
        let temporary = target.with_file_name(temporary_name(name));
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

/// A name no file has yet, for one that is written before it takes the name `name`.
pub(crate) fn temporary_name(name: &OsStr) -> OsString {
    let mut temporary = OsString::from(".");
    temporary.push(name);
    temporary.push(format!(".{:016x}.tmp", random()));
    temporary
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

/// Where a folder stands to a document folder, both by their real locations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderStanding {
    /// The document folder itself or a folder inside it.
    Inside,
    /// Outside the document folder, in the folder that holds it.
    Beside,
    /// Anywhere else.
    Beyond,
}

/// The real location of `folder`, a path of the disk that need not exist yet, and where it
/// stands to the document folder `root`. The links on the way are followed, so a link into the
/// document folder is a folder inside it; the part that does not exist is taken as written.
pub fn folder_standing(root: &Path, folder: &Path) -> (PathBuf, FolderStanding) {
    let (document, folder) = (real_location(root), real_location(folder));
    let standing = if folder.starts_with(&document) {
        FolderStanding::Inside
    } else if document
        .parent()
        .is_some_and(|beside| folder.starts_with(beside))
    {
        FolderStanding::Beside
    } else {
        FolderStanding::Beyond
    };
    (folder, standing)
}

/// `path` made absolute and cleaned of `.` and `..`, with the links of the part that exists
/// resolved.
fn real_location(path: &Path) -> PathBuf {
    let absolute = match path.is_absolute() {
        true => path.to_path_buf(),
        // Without a current folder nothing relative has a place: the path stays relative and
        // stands beyond every document folder.
        false => current_dir().unwrap_or_default().join(path),
    };
    let mut clean = PathBuf::new();
    for part in absolute.components() {
        match part {
            Component::ParentDir => {
                clean.pop();
            }
            Component::CurDir => {}
            other => clean.push(other.as_os_str()),
        }
    }
    let mut missing = Vec::new();
    let mut existing = clean.clone();
    while !existing.exists() {
        match existing.file_name().map(OsString::from) {
            Some(name) => missing.push(name),
            None => return clean,
        }
        existing.pop();
    }
    let mut real = existing.canonicalize().unwrap_or(existing);
    real.extend(missing.iter().rev());
    real
}

pub(crate) fn check_deck_path(path: &str) -> io::Result<()> {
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

#[cfg(test)]
mod tests {
    use std::env::temp_dir;
    use std::fs::{create_dir, create_dir_all, read, remove_dir_all, write};
    use std::process::id;

    use super::*;

    #[test]
    fn what_stands_outside_the_folder_is_not_told() {
        let temp = temp_dir().join(format!("typecore-stands-in-deck-{}", id()));
        let document = temp.join("document");
        create_dir_all(document.join("slides")).expect("creates");
        std::fs::write(document.join("slides/one.tsx"), "one").expect("writes");
        std::fs::write(temp.join("beside.txt"), "beside").expect("writes");
        let stands = |path: &str| stands_in_deck(&document, path).ok();
        assert_eq!(stands("slides"), Some(true));
        assert_eq!(stands("slides/one.tsx"), Some(true));
        assert_eq!(stands("slides/two.tsx"), Some(false));
        assert_eq!(stands("made/two.tsx"), Some(false));
        assert!(!document.join("made").exists(), "nothing is made");
        for outside in [
            "../beside.txt",
            "../none.txt",
            "slides/../../beside.txt",
            "",
            "/etc",
        ] {
            assert_eq!(stands(outside), None, "{outside}");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            symlink(&temp, document.join("out")).expect("links");
            symlink("slides", document.join("in")).expect("links");
            symlink("nowhere", document.join("dead")).expect("links");
            assert_eq!(stands("out/beside.txt"), None);
            assert_eq!(stands("out/none.txt"), None);
            assert_eq!(stands("in/one.tsx"), Some(true));
            assert_eq!(stands("dead"), Some(true), "a link that leads nowhere");
            assert_eq!(
                stands("out"),
                Some(true),
                "the link itself is in the folder"
            );
        }
        remove_dir_all(&temp).expect("removes");
    }

    #[test]
    fn a_folder_stands_by_where_its_links_lead() {
        let temp = temp_dir().join(format!("typecore-folder-standing-{}", id()));
        let document = temp.join("holding/document");
        create_dir_all(&document).expect("creates");
        let real = temp.canonicalize().expect("resolves");
        let standing = |folder: &str| folder_standing(&document, &document.join(folder));
        assert_eq!(
            standing("../made/files"),
            (real.join("holding/made/files"), FolderStanding::Beside)
        );
        assert_eq!(standing("made").1, FolderStanding::Inside);
        assert_eq!(standing("made/../made2").1, FolderStanding::Inside);
        assert_eq!(standing("../document").1, FolderStanding::Inside);
        assert_eq!(
            standing("../../made"),
            (real.join("made"), FolderStanding::Beyond)
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            symlink(&document, temp.join("holding/into")).expect("links");
            symlink(&temp, temp.join("holding/out")).expect("links");
            assert_eq!(standing("../into/made").1, FolderStanding::Inside);
            assert_eq!(
                standing("../out/made"),
                (real.join("made"), FolderStanding::Beyond)
            );
        }
        remove_dir_all(&temp).expect("removes");
    }

    /// A document folder of the test's own, removed when the test ends.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = temp_dir().join(format!("typecore-confine-{name}-{}", id()));
            // Left by a run that was stopped.
            let _ = remove_dir_all(&folder);
            create_dir_all(&folder).unwrap();
            Folder(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_file_grows_in_place_and_its_folder_lists_it() {
        let folder = Folder::new("append");
        append_deck_file(&folder.0, "own/log/one.txt", b"first\n").unwrap();
        append_deck_file(&folder.0, "own/log/one.txt", b"second\n").unwrap();
        write_deck_file(&folder.0, "own/log/two.txt", b"x").unwrap();
        create_dir(folder.0.join("own/log/inner")).unwrap();
        assert_eq!(
            read_deck_file(&folder.0, "own/log/one.txt").unwrap(),
            b"first\nsecond\n"
        );
        assert_eq!(
            list_deck_files(&folder.0, "own/log").unwrap(),
            [("one.txt".to_string(), 13), ("two.txt".to_string(), 1)]
        );
        assert_eq!(list_deck_files(&folder.0, "own/none").unwrap(), []);
    }

    #[test]
    fn a_folder_moves_where_nothing_stands() {
        let folder = Folder::new("move");
        write_deck_file(&folder.0, "own/log/one.txt", b"1").unwrap();
        write_deck_file(&folder.0, "own/taken/one.txt", b"2").unwrap();
        let taken = move_deck_entry(&folder.0, "own/log", "own/taken").unwrap_err();
        assert_eq!(taken.kind(), io::ErrorKind::AlreadyExists);
        move_deck_entry(&folder.0, "own/log", "own/log.old").unwrap();
        assert_eq!(
            read_deck_file(&folder.0, "own/log.old/one.txt").unwrap(),
            b"1"
        );
        assert_eq!(list_deck_files(&folder.0, "own/log").unwrap(), []);
    }

    #[cfg(unix)]
    #[test]
    fn a_path_that_names_no_hidden_entry_reaches_none() {
        use std::os::unix::fs::symlink;

        let folder = Folder::new("hidden");
        let own = [".own/settings", "node_modules/a/index.js"];
        for path in own {
            write_deck_file(&folder.0, path, b"kept").unwrap();
        }
        symlink(".own", folder.0.join("pictures")).unwrap();
        symlink(".own/settings", folder.0.join("page.txt")).unwrap();
        symlink("node_modules/a", folder.0.join("a")).unwrap();
        // One the document keeps itself, which leads to what another program keeps.
        std::fs::create_dir(folder.0.join(".document")).unwrap();
        symlink("../.own/settings", folder.0.join(".document/config")).unwrap();
        let mut paths = vec![
            ".document/config",
            "pictures/settings",
            "pictures/new/deep",
            "page.txt",
            "a/index.js",
        ];
        // One entry for both names where the system takes them for the same.
        if folder.0.join("Node_Modules").exists() {
            paths.extend(["Node_Modules/a/index.js", "NODE_MODULES/b/new.js"]);
        }
        for path in paths {
            for refused in [
                write_deck_file(&folder.0, path, b"taken"),
                append_deck_file(&folder.0, path, b"taken"),
            ] {
                let kind = refused.unwrap_err().kind();
                assert_eq!(kind, io::ErrorKind::PermissionDenied, "{path}");
            }
        }
        assert!(!folder.0.join(".own/new").exists());
        assert!(!folder.0.join("node_modules/b").exists());
        for path in own {
            assert_eq!(read_deck_file(&folder.0, path).unwrap(), b"kept");
        }
        // The link itself goes, and what it leads to stays.
        remove_deck_file(&folder.0, "page.txt").unwrap();
        assert!(folder.0.join(".own/settings").exists());
        // A link between the files a document reads is followed.
        write_deck_file(&folder.0, "slides/one.txt", b"1").unwrap();
        symlink("slides", folder.0.join("pages")).unwrap();
        write_deck_file(&folder.0, "pages/one.txt", b"2").unwrap();
        assert_eq!(read_deck_file(&folder.0, "slides/one.txt").unwrap(), b"2");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_that_leads_outside_takes_no_bytes_lists_nothing_and_moves_nothing() {
        use std::os::unix::fs::symlink;

        let folder = Folder::new("inside");
        let outside = Folder::new("outside");
        write(outside.0.join("kept.txt"), b"kept").unwrap();
        symlink(&outside.0, folder.0.join("own")).unwrap();
        for refused in [
            append_deck_file(&folder.0, "own/kept.txt", b"more"),
            list_deck_files(&folder.0, "own").map(|_| ()),
            move_deck_entry(&folder.0, "own/kept.txt", "taken.txt"),
        ] {
            assert_eq!(refused.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        }
        assert_eq!(read(outside.0.join("kept.txt")).unwrap(), b"kept");
    }
}
