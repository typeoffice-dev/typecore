//! Which paths a linked picture may be read from: a regular file on a file system of this
//! machine, reached without touching an automounter, a network mount or a device.
//!
//! A document chooses its link targets, so a target can name a FIFO or a device (an open waits
//! for a writer or a hardware event), an automounter path (a lookup mounts a network share
//! and may authenticate to its host), or a file on a network mount (a read waits on a remote
//! server). [`open_regular`] opens none of them.

use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};

/// Directories an automounter fills on lookup: `/net/<host>` mounts the host's exports on
/// macOS and Linux, `/Network` is the macOS network browser, `/misc` the Linux autofs
/// default. A path under one is refused by name, before any file system call walks it.
pub(super) fn automount_roots() -> Vec<PathBuf> {
    [
        "/net",
        "/Network",
        "/misc",
        "/System/Volumes/Data/net",
        "/System/Volumes/Data/Network",
        "/System/Volumes/Data/misc",
    ]
    .iter()
    .map(PathBuf::from)
    .collect()
}

/// `path` with `.` and `..` resolved by name alone, without asking the file system (which
/// would follow, and so trigger, what lies on the way).
pub(super) fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Whether `path` lies under one of the directories `roots` an automounter fills.
pub(super) fn under_automount(path: &Path, roots: &[PathBuf]) -> bool {
    let path = lexical(path);
    roots
        .iter()
        .any(|root| path.starts_with(root) && path != *root)
}

/// Whether the file system `fs` describes is local and not an automounter's.
#[cfg(target_os = "macos")]
fn statfs_local(fs: &nix::sys::statfs::Statfs) -> bool {
    use nix::mount::MntFlags;
    let flags = fs.flags();
    flags.contains(MntFlags::MNT_LOCAL) && !flags.contains(MntFlags::MNT_AUTOMOUNTED)
}

/// Whether the file system `fs` describes is local and not an automounter's.
#[cfg(target_os = "linux")]
fn statfs_local(fs: &nix::sys::statfs::Statfs) -> bool {
    // The field's width is the platform's; its low 32 bits carry the magic number.
    !network_or_automount(fs.filesystem_type().0 as u32)
}

/// A platform whose mount flags are not read refuses every path, so a link is never read
/// from a file system that could not be classified.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "linux"))))]
fn statfs_local(_fs: &nix::sys::statfs::Statfs) -> bool {
    false
}

/// Whether the file system holding `path` is local and not an automounter's.
#[cfg(unix)]
pub(super) fn is_local(path: &Path) -> bool {
    nix::sys::statfs::statfs(path).is_ok_and(|fs| statfs_local(&fs))
}

/// Whether the file system holding the open `file` is local and not an automounter's.
#[cfg(unix)]
pub(super) fn is_local_file(file: &File) -> bool {
    nix::sys::statfs::fstatfs(file).is_ok_and(|fs| statfs_local(&fs))
}

/// Whether the drive or share a Windows path starts with is a local drive: a plain or verbatim
/// drive letter. A share (UNC and verbatim UNC), a device namespace and a verbatim name are not.
pub(super) fn local_prefix(prefix: &std::path::Prefix<'_>) -> bool {
    use std::path::Prefix;
    matches!(prefix, Prefix::Disk(_) | Prefix::VerbatimDisk(_))
}

/// A path is local where it names no share or device: the path walk stops at any other prefix,
/// and the target of a link names no drive. The drive of the document's own folder is taken as
/// local; telling a mapped network drive from a disk needs `GetDriveTypeW`, which this crate
/// cannot call (it forbids `unsafe`).
#[cfg(not(unix))]
pub(super) fn is_local(path: &Path) -> bool {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => local_prefix(&prefix.kind()),
        _ => true,
    }
}

/// See the `unix` form.
#[cfg(not(unix))]
pub(super) fn is_local_file(_file: &File) -> bool {
    true
}

/// Whether the low 32 bits of a Linux `statfs` `f_type` name a network file system, a
/// user-space file system (whose backing store cannot be told), or the automounter itself.
#[cfg(any(target_os = "linux", test))]
fn network_or_automount(f_type: u32) -> bool {
    const REMOTE: [u32; 14] = [
        0x6969,      // NFS
        0x517B,      // SMB
        0xFF53_4D42, // CIFS
        0xFE53_4D42, // SMB2
        0x7375_7245, // Coda
        0x5346_414F, // AFS
        0x0102_1997, // 9P
        0x00C3_6400, // Ceph
        0x0116_1970, // GFS2
        0x7461_636F, // OCFS2
        0x564C,      // NCP
        0x0BD0_0BD0, // Lustre
        0x6573_5546, // FUSE
        0x0187,      // autofs
    ];
    REMOTE.contains(&f_type)
}

/// Opens `path` for reading when it is a regular file on a local file system, without
/// waiting. The path is checked by its kind and file system before it is opened. The open does
/// not wait for a FIFO's writer and does not follow a link in the last component, and the
/// opened handle is checked again for its kind and file system, so a path swapped between the
/// check and the open still opens nothing but a regular file on a local file system.
pub(super) fn open_regular(path: &Path) -> io::Result<Option<File>> {
    open_regular_where(path, &is_local, &is_local_file)
}

/// [`open_regular`], asking `path_local` whether the file system holding the path is local
/// before the open and `file_local` whether the one holding the handle is, after it.
fn open_regular_where(
    path: &Path,
    path_local: &dyn Fn(&Path) -> bool,
    file_local: &dyn Fn(&File) -> bool,
) -> io::Result<Option<File>> {
    if !fs::symlink_metadata(path)?.is_file() || !path_local(path) {
        return Ok(None);
    }
    let file = open_nonblocking(path)?;
    Ok((file.metadata()?.is_file() && file_local(&file)).then_some(file))
}

/// Opens `path` for reading without waiting for a FIFO's writer and without following a link
/// in its last component.
#[cfg(unix)]
fn open_nonblocking(path: &Path) -> io::Result<File> {
    use nix::fcntl::OFlag;
    use std::fs::OpenOptions;
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new()
        .read(true)
        .custom_flags((OFlag::O_NONBLOCK | OFlag::O_NOFOLLOW).bits())
        .open(path)
}

#[cfg(not(unix))]
fn open_nonblocking(path: &Path) -> io::Result<File> {
    File::open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automounter_directories_are_found_by_name() {
        let roots = automount_roots();
        for path in [
            "/net/host/a.png",
            "/Network/Servers/host/a.png",
            "/System/Volumes/Data/net/host/a.png",
            "/misc/x/a.png",
            "/tmp/../net/host/a.png",
            "/Users/x/../../net/host/a.png",
            "/./net/host/a.png",
        ] {
            assert!(under_automount(Path::new(path), &roots), "{path}");
        }
        for path in [
            "/tmp/net/a.png",
            "/Users/x/Network/a.png",
            "/netbook/a.png",
            "/net",
            "/System/Volumes/Data/Users/a.png",
        ] {
            assert!(!under_automount(Path::new(path), &roots), "{path}");
        }
    }

    #[test]
    fn network_file_system_types_are_named() {
        for f_type in [
            0x6969,
            0xFF53_4D42,
            0xFE53_4D42,
            0x517B,
            0x6573_5546,
            0x0187,
        ] {
            assert!(network_or_automount(f_type), "{f_type:#x}");
        }
        // ext4, tmpfs, btrfs, xfs, overlayfs
        for f_type in [0xEF53, 0x0102_1994, 0x9123_683E, 0x5846_5342, 0x794C_7630] {
            assert!(!network_or_automount(f_type), "{f_type:#x}");
        }
        // A sign-extended 32-bit magic compares by its low 32 bits.
        assert!(network_or_automount(0xFFFF_FFFF_FF53_4D42u64 as i64 as u32));
    }

    #[test]
    fn a_file_on_a_file_system_that_is_not_local_is_not_opened() {
        let path =
            std::env::temp_dir().join(format!("typeslides-local-open-{}", std::process::id()));
        fs::write(&path, b"x").unwrap();
        assert!(open_regular(&path).unwrap().is_some());
        assert!(
            open_regular_where(&path, &|_| true, &|_| true)
                .unwrap()
                .is_some()
        );
        assert!(
            open_regular_where(&path, &|_| false, &|_| true)
                .unwrap()
                .is_none()
        );
        // The file system under the handle is the one asked after the open.
        assert!(
            open_regular_where(&path, &|_| true, &|_| false)
                .unwrap()
                .is_none()
        );
        fs::remove_file(&path).unwrap();
    }

    /// A path swapped for a link between the check and the open is not followed.
    #[cfg(unix)]
    #[test]
    fn a_link_in_the_last_component_is_not_opened() {
        let dir =
            std::env::temp_dir().join(format!("typeslides-local-nofollow-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("real"), b"x").unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        assert!(open_nonblocking(&dir.join("real")).is_ok());
        assert!(open_nonblocking(&dir.join("link")).is_err());
        assert!(open_regular(&dir.join("link")).unwrap().is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_open_file_is_local() {
        let path =
            std::env::temp_dir().join(format!("typeslides-local-handle-{}", std::process::id()));
        fs::write(&path, b"x").unwrap();
        assert!(is_local_file(&File::open(&path).unwrap()));
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn only_a_drive_prefix_is_local() {
        use std::ffi::OsStr;
        use std::path::Prefix;
        let (host, share) = (OsStr::new("host"), OsStr::new("share"));
        assert!(local_prefix(&Prefix::Disk(b'C')));
        assert!(local_prefix(&Prefix::VerbatimDisk(b'C')));
        assert!(!local_prefix(&Prefix::UNC(host, share)));
        assert!(!local_prefix(&Prefix::VerbatimUNC(host, share)));
        assert!(!local_prefix(&Prefix::DeviceNS(OsStr::new("pipe"))));
        assert!(!local_prefix(&Prefix::Verbatim(OsStr::new("name"))));
    }

    #[test]
    fn the_temporary_directory_is_local() {
        assert!(is_local(&std::env::temp_dir()));
    }
}
