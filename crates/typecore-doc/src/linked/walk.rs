//! Following a link target's path one component at a time, so that no name is looked up in a
//! place that could not be asked.
//!
//! Looking up a name inside an automounter's directory mounts what it names, and a lookup on a
//! network file system waits on its server, so each name is looked at only after the place before
//! it is known to be local and the path up to it is not under a directory an automounter fills.
//! The file system calls are held apart in [`Walk`] so a test can see which paths a walk reached.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use typecore_model::linked::LinkPlace;

use super::local::{self, under_automount};
use super::mounts::{self, Listing, Mount, classify};

/// What a walk learns of a path without following its last component.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stat {
    /// Whether the path is a link.
    pub symlink: bool,
    /// The device the path lies on: two paths with one device are on one file system. Zero
    /// where the platform names none.
    pub dev: u64,
}

/// The file system calls a path walk makes.
pub(super) struct Walk<'a> {
    /// The kind and device of the last component of a path, a link not followed.
    pub lstat: &'a dyn Fn(&Path) -> io::Result<Stat>,
    /// The target of a link.
    pub read_link: &'a dyn Fn(&Path) -> io::Result<PathBuf>,
    /// The system's list of mounts as it stands now, read without a lookup of any of them.
    pub mounts: &'a dyn Fn() -> Vec<Mount>,
    /// Whether the file system holding a path (not a link) is local, asked of the system.
    pub local: &'a dyn Fn(&Path) -> bool,
}

impl Walk<'static> {
    /// The calls made on the file system of this machine.
    pub(super) const HOST: Walk<'static> = Walk {
        lstat: &|path| {
            let meta = fs::symlink_metadata(path)?;
            Ok(Stat {
                symlink: meta.is_symlink(),
                dev: dev_of(&meta),
            })
        },
        read_link: &|path| fs::read_link(path),
        mounts: &mounts::read_host,
        local: &local::is_local,
    };
}

#[cfg(unix)]
fn dev_of(meta: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt;
    meta.dev()
}

#[cfg(not(unix))]
fn dev_of(_meta: &fs::Metadata) -> u64 {
    0
}

/// The most links one walk follows.
const MAX_LINKS: usize = 40;

/// One step of a walk.
enum Step {
    /// A Windows prefix: the walk starts over from it, and stops at one that is not a local
    /// drive.
    Prefix(OsString, bool),
    /// The root of the prefix the walk stands on, or of the file system.
    RootDir,
    Current,
    Parent,
    Name(OsString),
}

fn steps(path: &Path) -> impl Iterator<Item = Step> + '_ {
    path.components().map(|c| match c {
        Component::Prefix(prefix) => Step::Prefix(
            prefix.as_os_str().to_owned(),
            local::local_prefix(&prefix.kind()),
        ),
        Component::RootDir => Step::RootDir,
        Component::CurDir => Step::Current,
        Component::ParentDir => Step::Parent,
        Component::Normal(name) => Step::Name(name.to_owned()),
    })
}

/// The path `path` names with every link followed, found one component at a time. A name is
/// looked at (`lstat`) only when the path up to it is not under one of the directories `roots`
/// an automounter fills; a place that is not the same device as the place before it is a mount
/// point, which the list of mounts (and only then the system) must call local before the walk
/// goes on, so a name on the same device as a local place is never asked about; the target of
/// every link goes through the same steps and through the name check of a link target
/// ([`LinkPlace`]: shares, devices, drives and other hosts are refused), and a Windows prefix
/// that is not a local drive stops the walk. `None` for a path that reaches no existing place,
/// that loops, or that stops.
pub(super) fn resolve(path: &Path, roots: &[PathBuf], walk: &Walk<'_>) -> Option<PathBuf> {
    resolve_steps(steps(path).collect(), roots, walk)
}

/// [`resolve`] of a path already taken apart.
fn resolve_steps(
    mut pending: VecDeque<Step>,
    roots: &[PathBuf],
    walk: &Walk<'_>,
) -> Option<PathBuf> {
    let mut resolved = PathBuf::new();
    // The device of `resolved`, once asked.
    let mut dev: Option<u64> = None;
    let mut links = 0;
    // The list of mounts, read when a walk first meets a mount point and not kept past the walk.
    let mut mount_list: Option<Vec<Mount>> = None;
    while let Some(step) = pending.pop_front() {
        match step {
            Step::Prefix(prefix, local_drive) => {
                if !local_drive {
                    return None;
                }
                resolved = PathBuf::from(prefix);
                dev = None;
            }
            Step::RootDir => {
                resolved = match resolved.components().next() {
                    Some(prefix @ Component::Prefix(_)) => PathBuf::from(prefix.as_os_str()),
                    _ => PathBuf::new(),
                };
                resolved.push(std::path::MAIN_SEPARATOR_STR);
                dev = None;
            }
            Step::Current => {}
            Step::Parent => {
                resolved.pop();
                dev = None;
            }
            Step::Name(name) => {
                let parent_dev = match dev {
                    Some(dev) => dev,
                    None => {
                        let stat = (walk.lstat)(&resolved).ok()?;
                        // A root is the one place asked of the system without a local parent.
                        if resolved.parent().is_none() && !(walk.local)(&resolved) {
                            return None;
                        }
                        stat.dev
                    }
                };
                let candidate = resolved.join(&name);
                if under_automount(&candidate, roots) {
                    return None;
                }
                let stat = (walk.lstat)(&candidate).ok()?;
                if stat.symlink {
                    links += 1;
                    if links > MAX_LINKS {
                        return None;
                    }
                    let target = (walk.read_link)(&candidate).ok()?;
                    if LinkPlace::of(&target.to_string_lossy()) == LinkPlace::Elsewhere {
                        return None;
                    }
                    for step in steps(&target).collect::<Vec<_>>().into_iter().rev() {
                        pending.push_front(step);
                    }
                    dev = Some(parent_dev);
                    continue;
                }
                if stat.dev != parent_dev {
                    // A mount point: the list read for this walk says what it is. A point it
                    // does not hold may be a mount made since, so the list is read again once;
                    // one that is still unlisted is no mount point (a subvolume, say), and
                    // the system, which does not mount what is not one, is asked.
                    let list = mount_list.get_or_insert_with(|| (walk.mounts)());
                    let mut listing = classify(list, &candidate);
                    if listing == Listing::Unlisted {
                        let fresh = (walk.mounts)();
                        listing = classify(&fresh, &candidate);
                        *list = fresh;
                    }
                    let local = match listing {
                        Listing::Local => true,
                        Listing::Remote => false,
                        Listing::Unlisted => (walk.local)(&candidate),
                    };
                    if !local {
                        return None;
                    }
                }
                resolved = candidate;
                dev = Some(stat.dev);
            }
        }
    }
    (!resolved.as_os_str().is_empty()).then_some(resolved)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use super::*;

    /// A fake file system: paths with their device and, for links, their target.
    struct Fake {
        devs: HashMap<PathBuf, u64>,
        links: HashMap<PathBuf, PathBuf>,
        /// The paths `lstat` was asked about, in order.
        seen: RefCell<Vec<PathBuf>>,
        /// The paths `local` was asked about.
        asked: RefCell<Vec<PathBuf>>,
    }

    impl Fake {
        fn new(places: &[(&str, u64)], links: &[(&str, &str)]) -> Self {
            Self {
                devs: places.iter().map(|(p, d)| (PathBuf::from(p), *d)).collect(),
                links: links
                    .iter()
                    .map(|(p, t)| (PathBuf::from(p), PathBuf::from(t)))
                    .collect(),
                seen: RefCell::default(),
                asked: RefCell::default(),
            }
        }

        fn resolve(
            &self,
            path: &str,
            roots: &[PathBuf],
            mounts: &dyn Fn() -> Vec<Mount>,
            local: &dyn Fn(&Path) -> bool,
        ) -> Option<PathBuf> {
            let lstat = |p: &Path| {
                self.seen.borrow_mut().push(p.to_path_buf());
                if self.links.contains_key(p) {
                    return Ok(Stat {
                        symlink: true,
                        dev: 0,
                    });
                }
                self.devs
                    .get(p)
                    .map(|dev| Stat {
                        symlink: false,
                        dev: *dev,
                    })
                    .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
            };
            let read_link = |p: &Path| {
                self.links
                    .get(p)
                    .cloned()
                    .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
            };
            let asked_local = |p: &Path| {
                self.asked.borrow_mut().push(p.to_path_buf());
                local(p)
            };
            let walk = Walk {
                lstat: &lstat,
                read_link: &read_link,
                mounts,
                local: &asked_local,
            };
            resolve(Path::new(path), roots, &walk)
        }
    }

    fn nothing() -> Vec<Mount> {
        Vec::new()
    }

    #[test]
    fn a_name_on_the_device_of_a_local_place_is_never_asked_of_the_system() {
        let fake = Fake::new(&[("/", 1), ("/a", 1), ("/a/b", 1), ("/a/b/f.png", 1)], &[]);
        let found = fake.resolve("/a/b/f.png", &[], &nothing, &|_| true);
        assert_eq!(found, Some(PathBuf::from("/a/b/f.png")));
        // Only the root is asked: statfs follows the last component, so on a mount point it
        // would mount before it answered.
        assert_eq!(*fake.asked.borrow(), [PathBuf::from("/")]);
    }

    #[test]
    fn a_mount_point_is_classified_by_the_list_of_mounts_before_the_system_is_asked() {
        let places = [
            ("/", 1),
            ("/net2", 1),
            ("/net2/share", 2),
            ("/net2/share/f.png", 2),
        ];
        let fake = Fake::new(&places, &[]);
        let remote = || vec![(PathBuf::from("/net2/share"), false)];
        assert_eq!(
            fake.resolve("/net2/share/f.png", &[], &remote, &|_| true),
            None
        );
        assert_eq!(*fake.asked.borrow(), [PathBuf::from("/")]);
        // Nothing under the refused mount point was looked at.
        assert!(
            fake.seen
                .borrow()
                .iter()
                .all(|p| !(p.starts_with("/net2/share") && p != Path::new("/net2/share"))),
            "{:?}",
            fake.seen
        );

        let fake = Fake::new(&places, &[]);
        let local = || vec![(PathBuf::from("/net2/share"), true)];
        assert_eq!(
            fake.resolve("/net2/share/f.png", &[], &local, &|p| p == Path::new("/")),
            Some(PathBuf::from("/net2/share/f.png"))
        );
    }

    /// A mount stacked over another at one point is remote if either is, whichever the list
    /// names first.
    #[test]
    fn a_mount_point_listed_twice_is_refused_if_either_entry_is_remote() {
        let places = [("/", 1), ("/mnt", 2), ("/mnt/f.png", 2)];
        let share = || PathBuf::from("/mnt");
        for list in [
            vec![(share(), true), (share(), false)],
            vec![(share(), false), (share(), true)],
        ] {
            let fake = Fake::new(&places, &[]);
            let found = fake.resolve("/mnt/f.png", &[], &|| list.clone(), &|p| {
                p == Path::new("/")
            });
            assert_eq!(found, None, "{list:?}");
            assert_eq!(*fake.asked.borrow(), [PathBuf::from("/")]);
        }
        let fake = Fake::new(&places, &[]);
        let both = || vec![(share(), true), (share(), true)];
        assert!(
            fake.resolve("/mnt/f.png", &[], &both, &|p| p == Path::new("/"))
                .is_some()
        );
    }

    /// A mount made since the list was read is found by reading it again, before the system is
    /// asked about the point.
    #[test]
    fn a_point_the_list_lacks_is_looked_up_in_the_list_read_again() {
        use std::cell::Cell;
        let places = [("/", 1), ("/mnt", 2), ("/mnt/f.png", 2)];
        let reads = Cell::new(0);
        let changing = || {
            reads.set(reads.get() + 1);
            if reads.get() == 1 {
                Vec::new()
            } else {
                vec![(PathBuf::from("/mnt"), false)]
            }
        };
        let fake = Fake::new(&places, &[]);
        assert_eq!(fake.resolve("/mnt/f.png", &[], &changing, &|_| true), None);
        assert_eq!(reads.get(), 2);
        assert_eq!(*fake.asked.borrow(), [PathBuf::from("/")]);
        // A list that lacks the point after the second read leaves it to the system.
        let reads = Cell::new(0);
        let lacking = || {
            reads.set(reads.get() + 1);
            Vec::new()
        };
        let fake = Fake::new(&places, &[]);
        assert!(
            fake.resolve("/mnt/f.png", &[], &lacking, &|_| true)
                .is_some()
        );
        assert_eq!(reads.get(), 2);
    }

    /// Nothing is kept from one walk to the next: a list that says a point is local once and
    /// remote the next time is read afresh by the next walk.
    #[test]
    fn a_walk_reads_the_list_afresh() {
        use std::cell::Cell;
        let places = [("/", 1), ("/mnt", 2), ("/mnt/f.png", 2)];
        let reads = Cell::new(0);
        let changing = || {
            reads.set(reads.get() + 1);
            vec![(PathBuf::from("/mnt"), reads.get() == 1)]
        };
        let fake = Fake::new(&places, &[]);
        let ask = |_: &Path| true;
        assert!(fake.resolve("/mnt/f.png", &[], &changing, &ask).is_some());
        assert_eq!(fake.resolve("/mnt/f.png", &[], &changing, &ask), None);
        assert_eq!(reads.get(), 2);
    }

    #[test]
    fn a_mount_point_the_list_does_not_hold_is_asked_of_the_system() {
        let places = [("/", 1), ("/data", 2), ("/data/f.png", 2)];
        let fake = Fake::new(&places, &[]);
        let found = fake.resolve("/data/f.png", &[], &nothing, &|p| p != Path::new("/data"));
        assert_eq!(found, None);
        assert_eq!(
            *fake.asked.borrow(),
            [PathBuf::from("/"), PathBuf::from("/data")]
        );
        let fake = Fake::new(&places, &[]);
        assert!(
            fake.resolve("/data/f.png", &[], &nothing, &|_| true)
                .is_some()
        );
    }

    /// The target of every link goes through the name check of a link target, whatever the
    /// platform's own path rules say: a share, a device, a drive or another host is refused.
    #[test]
    fn a_link_target_naming_a_share_a_device_or_a_drive_is_refused() {
        for target in [
            "//host/share/f.png",
            "\\\\host\\share\\f.png",
            "\\\\?\\UNC\\host\\share\\f.png",
            "\\\\.\\pipe\\x",
            "C:\\pics\\f.png",
            "file://host/share/f.png",
            "https://example.com/f.png",
        ] {
            let fake = Fake::new(&[("/", 1), ("/dir", 1)], &[("/dir/link", target)]);
            assert_eq!(
                fake.resolve("/dir/link", &[], &nothing, &|_| true),
                None,
                "{target}"
            );
            // Nothing the target names was looked at.
            assert_eq!(fake.seen.borrow().len(), 3, "{target}: {:?}", fake.seen);
        }
        let fake = Fake::new(
            &[("/", 1), ("/dir", 1), ("/dir/f.png", 1)],
            &[("/dir/link", "f.png")],
        );
        assert_eq!(
            fake.resolve("/dir/link", &[], &nothing, &|_| true),
            Some(PathBuf::from("/dir/f.png"))
        );
    }

    #[test]
    fn a_walk_stops_at_the_first_name_under_an_automounter_directory() {
        let fake = Fake::new(
            &[("/", 1), ("/auto", 1), ("/auto/host", 2)],
            &[("/link", "/auto/host")],
        );
        let roots = [PathBuf::from("/auto")];
        assert_eq!(fake.resolve("/link", &roots, &nothing, &|_| true), None);
        assert!(
            fake.seen
                .borrow()
                .iter()
                .all(|p| p != Path::new("/auto/host")),
            "{:?}",
            fake.seen
        );
    }

    /// A Windows prefix that is not a local drive stops the walk before anything is looked at; a
    /// local drive goes on. (Taken apart by hand, since this machine's paths hold no prefix.)
    #[test]
    fn a_prefix_that_is_a_share_or_a_device_stops_the_walk() {
        let steps =
            |local: bool| VecDeque::from([Step::Prefix("X".into(), local), Step::Name("a".into())]);
        let fake = Fake::new(&[("X", 1), ("X/a", 1)], &[]);
        let run = |fake: &Fake, local: bool| {
            let lstat = |p: &Path| {
                fake.seen.borrow_mut().push(p.to_path_buf());
                fake.devs
                    .get(p)
                    .map(|dev| Stat {
                        symlink: false,
                        dev: *dev,
                    })
                    .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
            };
            let walk = Walk {
                lstat: &lstat,
                read_link: &|_| Err(io::ErrorKind::NotFound.into()),
                mounts: &nothing,
                local: &|_| true,
            };
            resolve_steps(steps(local), &[], &walk)
        };
        assert_eq!(run(&fake, false), None);
        assert!(fake.seen.borrow().is_empty(), "{:?}", fake.seen);
        assert_eq!(run(&fake, true), Some(PathBuf::from("X/a")));
    }

    /// A directory of fresh files for one walk test.
    #[cfg(unix)]
    fn walk_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("typeslides-walk-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::canonicalize(&dir).unwrap()
    }

    /// A walk on this machine's file system, with the paths `lstat` looked at.
    #[cfg(unix)]
    fn walked(path: &Path, roots: &[PathBuf]) -> (Option<PathBuf>, Vec<PathBuf>) {
        let seen = RefCell::new(Vec::new());
        let lstat = |p: &Path| {
            seen.borrow_mut().push(p.to_path_buf());
            (Walk::HOST.lstat)(p)
        };
        let walk = Walk {
            lstat: &lstat,
            ..Walk::HOST
        };
        let found = resolve(path, roots, &walk);
        (found, seen.into_inner())
    }

    #[cfg(unix)]
    #[test]
    fn a_walk_follows_links_and_dots_as_the_system_does() {
        let dir = walk_dir("follow");
        fs::create_dir_all(dir.join("a/b")).unwrap();
        fs::write(dir.join("a/b/f.png"), b"x").unwrap();
        std::os::unix::fs::symlink("a/b", dir.join("rel")).unwrap();
        std::os::unix::fs::symlink(dir.join("a"), dir.join("abs")).unwrap();
        std::os::unix::fs::symlink("../rel/f.png", dir.join("a/up")).unwrap();
        let want = dir.join("a/b/f.png");
        for path in [
            dir.join("rel/f.png"),
            dir.join("abs/b/f.png"),
            dir.join("a/./b/../b/f.png"),
            dir.join("a/up"),
            dir.join("rel/../b/f.png"),
        ] {
            let (found, _) = walked(&path, &[]);
            assert_eq!(found.as_deref(), Some(want.as_path()), "{path:?}");
            assert_eq!(found, fs::canonicalize(&path).ok(), "{path:?}");
        }
        assert_eq!(walked(&dir.join("missing/f.png"), &[]).0, None);
        std::os::unix::fs::symlink("loop2", dir.join("loop1")).unwrap();
        std::os::unix::fs::symlink("loop1", dir.join("loop2")).unwrap();
        assert_eq!(walked(&dir.join("loop1"), &[]).0, None);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The walk reaches this machine's own files through its firmlinks and mount points.
    #[cfg(unix)]
    #[test]
    fn a_walk_reaches_a_file_under_the_temporary_directory() {
        let dir = walk_dir("host");
        fs::write(dir.join("f.png"), b"x").unwrap();
        assert_eq!(walked(&dir.join("f.png"), &[]).0, Some(dir.join("f.png")));
        fs::remove_dir_all(&dir).unwrap();
    }
}
