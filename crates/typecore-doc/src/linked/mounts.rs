//! The list of mounted file systems, read without a lookup of any of them: a mount point is
//! called local or not from what the system lists, since asking the system about the mount point
//! itself (`statfs`) follows it, and on an automounter's or a network mount point that mounts or
//! waits before it answers.

use std::path::{Path, PathBuf};

/// A mount point and whether its file system is local.
pub(super) type Mount = (PathBuf, bool);

/// Whether a file system type named as the kernel lists it is a network, user-space or
/// automounter file system.
#[cfg(any(target_os = "linux", test))]
fn network_type(name: &str) -> bool {
    const NETWORK: [&str; 13] = [
        "nfs", "nfs4", "cifs", "smb3", "smbfs", "smb", "9p", "ceph", "afs", "coda", "gfs2",
        "ocfs2", "lustre",
    ];
    NETWORK.contains(&name) || name.starts_with("fuse") || name == "autofs" || name == "ncpfs"
}

/// The mounts `/proc/self/mountinfo` lists (`mount(8)` form: id, parent, major:minor, root,
/// mount point, options, optional fields, `-`, type, source, super options), the mount point
/// with its octal escapes (`\040`) undone.
#[cfg(any(target_os = "linux", test))]
pub(super) fn parse_mountinfo(text: &str) -> Vec<Mount> {
    text.lines()
        .filter_map(|line| {
            let (before, after) = line.split_once(" - ")?;
            let point = before.split(' ').nth(4)?;
            let kind = after.split(' ').next()?;
            Some((PathBuf::from(unescape(point)), !network_type(kind)))
        })
        .collect()
}

#[cfg(any(target_os = "linux", test))]
fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let octal = bytes.get(i + 1..i + 4).and_then(|d| {
            let digits = std::str::from_utf8(d).ok()?;
            (bytes[i] == b'\\')
                .then(|| u8::from_str_radix(digits, 8).ok())
                .flatten()
        });
        match octal {
            Some(byte) => {
                out.push(byte);
                i += 4;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The mounts `mount(8)` prints on macOS: `device on /mount/point (type, option, ...)`, local
/// where its options say `local` and no automounter owns it.
#[cfg(any(target_os = "macos", test))]
pub(super) fn parse_mount_output(text: &str) -> Vec<Mount> {
    text.lines()
        .filter_map(|line| {
            let (head, options) = line.rsplit_once(" (")?;
            let (_, point) = head.split_once(" on ")?;
            let options: Vec<&str> = options.trim_end_matches(')').split(", ").collect();
            let local = options.contains(&"local")
                && !options.contains(&"automounted")
                && !options.contains(&"autofs");
            Some((PathBuf::from(point), local))
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn read_mounts() -> Vec<Mount> {
    std::fs::read_to_string("/proc/self/mountinfo")
        .map(|text| parse_mountinfo(&text))
        .unwrap_or_default()
}

#[cfg(target_os = "macos")]
fn read_mounts() -> Vec<Mount> {
    std::process::Command::new("/sbin/mount")
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| parse_mount_output(&String::from_utf8_lossy(&out.stdout)))
        .unwrap_or_default()
}

/// The system's list of mounts as it stands now, in mount order; empty on a platform that lists
/// none.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(super) fn read_host() -> Vec<Mount> {
    read_mounts()
}

/// See the Linux and macOS form.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(super) fn read_host() -> Vec<Mount> {
    Vec::new()
}

/// What a list of mounts says of a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Listing {
    /// Every entry for the path is a local file system.
    Local,
    /// An entry for the path is not: one file system mounted over another at one point is
    /// remote if either is, since the list's order is not trusted to name the top one.
    Remote,
    /// No entry names the path.
    Unlisted,
}

/// What `list` says of the mount point `path`.
pub(super) fn classify(list: &[Mount], path: &Path) -> Listing {
    let mut seen = list.iter().filter(|(point, _)| point == path).peekable();
    if seen.peek().is_none() {
        Listing::Unlisted
    } else if seen.all(|(_, local)| *local) {
        Listing::Local
    } else {
        Listing::Remote
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mountinfo_lists_each_mount_point_and_its_kind() {
        let text = concat!(
            "36 35 98:0 /mnt1 /mnt2 rw,noatime master:1 - ext3 /dev/root rw\n",
            "40 36 0:41 / /mnt/my\\040share rw - nfs4 server:/export rw\n",
            "41 36 0:42 / /mnt/fuse rw shared:3 - fuse.sshfs me@host:/ rw\n",
            "42 36 0:43 / /net rw - autofs systemd-1 rw\n",
            "43 36 0:44 / /dev/shm rw - tmpfs tmpfs rw\n",
        );
        let mounts = parse_mountinfo(text);
        assert_eq!(
            mounts,
            [
                (PathBuf::from("/mnt2"), true),
                (PathBuf::from("/mnt/my share"), false),
                (PathBuf::from("/mnt/fuse"), false),
                (PathBuf::from("/net"), false),
                (PathBuf::from("/dev/shm"), true),
            ]
        );
    }

    #[test]
    fn the_mount_command_lists_each_mount_point_and_its_kind() {
        let text = concat!(
            "/dev/disk1s6s1 on / (apfs, sealed, local, read-only, journaled)\n",
            "map auto_home on /System/Volumes/Data/home (autofs, automounted, nobrowse)\n",
            "//me@server/share on /Volumes/share (smbfs, nodev, nosuid, mounted by me)\n",
            "/dev/disk4s1 on /Volumes/USB DISK (exfat, local, nodev, nosuid, mounted by me)\n",
        );
        assert_eq!(
            parse_mount_output(text),
            [
                (PathBuf::from("/"), true),
                (PathBuf::from("/System/Volumes/Data/home"), false),
                (PathBuf::from("/Volumes/share"), false),
                (PathBuf::from("/Volumes/USB DISK"), true),
            ]
        );
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[test]
    fn the_host_lists_its_root_as_local() {
        let list = read_host();
        assert_eq!(classify(&list, Path::new("/")), Listing::Local);
        assert_eq!(
            classify(&list, Path::new("/no/such/mount/point")),
            Listing::Unlisted
        );
    }

    #[test]
    fn a_mount_point_listed_twice_is_local_only_if_every_entry_is() {
        let point = PathBuf::from("/mnt");
        let other = PathBuf::from("/other");
        let list = vec![
            (point.clone(), true),
            (other.clone(), true),
            (point.clone(), false),
        ];
        assert_eq!(classify(&list, &point), Listing::Remote);
        assert_eq!(classify(&list, &other), Listing::Local);
        let list = vec![(point.clone(), false), (point.clone(), true)];
        assert_eq!(classify(&list, &point), Listing::Remote);
        let list = vec![(point.clone(), true), (point.clone(), true)];
        assert_eq!(classify(&list, &point), Listing::Local);
        assert_eq!(classify(&list, Path::new("/elsewhere")), Listing::Unlisted);
    }
}
