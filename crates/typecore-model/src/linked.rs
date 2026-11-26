//! Files a deck links rather than embeds: a picture whose blip names its file through an
//! external relationship (`a:blip@r:link`, `asvg:svgBlip@r:link`).
//!
//! The package holds no bytes of such a file. PowerPoint draws the linked file when it
//! can reach it, by a target relative to the deck's own folder or by an absolute path or
//! `file:` URL, and in place of an embedded copy of the same blip; an unreachable link
//! falls back to the embedded copy, or shows a frame saying the picture cannot be
//! displayed (`testing/powerpoint-probes/pictures-text`, `links`).
//!
//! The model never reads a file system. The renderer asks a [`LinkedSource`] for each linked
//! file a drawn picture needs, by the target as the relationship writes it, so only the
//! files drawn pictures use are ever read; the owner of an opened deck supplies the source (a
//! desktop owner one reading from beside the deck, `slideglance_doc::LinkedReader`; a web
//! owner none, which reaches no file). [`LinkedFiles`] is a source of bytes held in memory.
//!
//! **What is never opened.** A target [`LinkPlace::of`] classifies as [`LinkPlace::Elsewhere`]
//! names a place no local file system holds or one that reaches the network: a URL, a
//! Windows drive, a UNC or device path (two leading separators in any mix of `/` and `\`,
//! `\\?\`, `\\.\`), and a `file:` URL naming a host other than `localhost`. Opening a share
//! path makes the system authenticate to its host, so such a target draws as unreachable.

use std::collections::BTreeMap;
use std::sync::Arc;

/// The largest linked file read: a larger file is left unread and draws as unreachable.
/// 128 MiB holds an uncompressed 4096 by 4096 picture of 16-bit RGBA, the largest the
/// picture decoders take whole.
pub const MAX_LINKED_FILE: u64 = 128 * 1024 * 1024;

/// Where the renderer gets the bytes of the files a deck's pictures link.
pub trait LinkedSource: Send + Sync {
    /// The bytes of the file `target` (a relationship target as written) names, or `None`
    /// when it reaches no file.
    fn get(&self, target: &str) -> Option<Arc<[u8]>>;
}

/// The bytes of linked files held in memory, by relationship target.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinkedFiles {
    files: BTreeMap<String, Arc<[u8]>>,
}

impl LinkedFiles {
    /// No file held: every link is unreachable.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records the bytes held for `target`.
    pub fn insert(&mut self, target: String, bytes: Arc<[u8]>) {
        self.files.insert(target, bytes);
    }

    /// How many files are held.
    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Whether no file is held.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }
}

impl LinkedSource for LinkedFiles {
    fn get(&self, target: &str) -> Option<Arc<[u8]>> {
        self.files.get(target).cloned()
    }
}

/// Where a link's target points, read from how the relationship writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkPlace {
    /// A path from the deck's own folder, its segments split on `/` or `\`.
    Relative(Vec<String>),
    /// An absolute path: a `file:` URL decoded, or a path starting at a root.
    Absolute(String),
    /// An address no file system holds (`http:`, `https:` and other schemes), or a Windows
    /// drive or share path on a system that has none.
    Elsewhere,
}

impl LinkPlace {
    /// The place `target` names.
    pub fn of(target: &str) -> Self {
        if target.contains('\0') {
            return LinkPlace::Elsewhere;
        }
        let lower = target.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("file:") {
            let url = &target[target.len() - rest.len()..];
            // `file:/abs`, `file:///abs` and `file://localhost/abs` name `/abs`; any other
            // host names a share.
            let path = match url.strip_prefix("//") {
                Some(after) => {
                    let end = after.find(['/', '\\']).unwrap_or(after.len());
                    let host = &after[..end];
                    if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
                        return LinkPlace::Elsewhere;
                    }
                    &after[end..]
                }
                None => url,
            };
            let decoded = percent_decode(path);
            if decoded.contains('\0')
                || remote_or_drive(&decoded)
                || remote_or_drive(decoded.trim_start_matches('/'))
            {
                return LinkPlace::Elsewhere;
            }
            return if decoded.starts_with('/') && !decoded.contains('\\') {
                LinkPlace::Absolute(decoded)
            } else {
                LinkPlace::Elsewhere
            };
        }
        if has_scheme(target) || remote_or_drive(target) {
            return LinkPlace::Elsewhere;
        }
        let decoded = percent_decode(target);
        if decoded.contains('\0') || remote_or_drive(&decoded) {
            return LinkPlace::Elsewhere;
        }
        if decoded.starts_with('/') {
            return LinkPlace::Absolute(decoded);
        }
        if decoded.starts_with('\\') {
            // A rooted Windows path without a drive.
            return LinkPlace::Elsewhere;
        }
        LinkPlace::Relative(
            decoded
                .split(['/', '\\'])
                .filter(|s| !s.is_empty() && *s != ".")
                .map(str::to_owned)
                .collect(),
        )
    }
}

/// Whether `path` names a share or a device (two leading separators in any mix of `/` and
/// `\`, which covers `\\server`, `//server`, `\\?\` and `\\.\`) or a Windows drive.
fn remote_or_drive(path: &str) -> bool {
    let bytes = path.as_bytes();
    let separator = |b: Option<&u8>| matches!(b, Some(b'/' | b'\\'));
    (separator(bytes.first()) && separator(bytes.get(1))) || is_windows_path(path)
}

/// Whether `target` starts with a URL scheme of two or more letters (`http:`, `mailto:`); a
/// single letter before the colon is a Windows drive.
fn has_scheme(target: &str) -> bool {
    target.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    })
}

/// Whether `path` is a Windows drive path (`C:\`, `C:/`).
fn is_windows_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// `text` with each `%XX` escape replaced by its byte; an escape that is not two hex digits,
/// or bytes that are not UTF-8, are kept as written.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let (Some(h), Some(l)) = (
                bytes.get(i + 1).and_then(|b| (*b as char).to_digit(16)),
                bytes.get(i + 2).and_then(|b| (*b as char).to_digit(16)),
            )
        {
            // Two hex digits make one byte.
            out.push(u8::try_from(h * 16 + l).unwrap_or(b'%'));
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_of_targets() {
        assert_eq!(
            LinkPlace::of("../links/a%20b.png"),
            LinkPlace::Relative(vec!["..".into(), "links".into(), "a b.png".into()])
        );
        assert_eq!(
            LinkPlace::of("pics\\c.jpg"),
            LinkPlace::Relative(vec!["pics".into(), "c.jpg".into()])
        );
        assert_eq!(
            LinkPlace::of("file:///Users/x/My%20Pics/a.png"),
            LinkPlace::Absolute("/Users/x/My Pics/a.png".into())
        );
        assert_eq!(
            LinkPlace::of("file://localhost/tmp/a.png"),
            LinkPlace::Absolute("/tmp/a.png".into())
        );
        assert_eq!(
            LinkPlace::of("file:/tmp/a.png"),
            LinkPlace::Absolute("/tmp/a.png".into())
        );
        assert_eq!(
            LinkPlace::of("/tmp/a.png"),
            LinkPlace::Absolute("/tmp/a.png".into())
        );
    }

    /// Shares, devices, drives and other hosts are never opened: a share path makes the system
    /// authenticate to its host.
    #[test]
    fn network_and_device_targets_are_elsewhere() {
        for target in [
            "\\\\server\\share\\a.png",
            "//server/share/a.png",
            "/\\server/a.png",
            "\\/server/a.png",
            "\\\\?\\C:\\a.png",
            "\\\\.\\pipe\\x",
            "%5C%5Cserver%5Cshare%5Ca.png",
            "%2F%2Fserver/a.png",
            "\\rooted\\a.png",
            "C:\\pics\\a.png",
            "c:/pics/a.png",
            "file://server/share/a.png",
            "file://evil.example/a.png",
            "file:////server/share/a.png",
            "file://localhost//server/a.png",
            "file:///C:\\pics\\a.png",
            "file:///%5C%5Cserver/a.png",
            "smb://server/a.png",
            "https://example.com/a.png",
            "a\0b.png",
            "a%00b.png",
        ] {
            assert_eq!(LinkPlace::of(target), LinkPlace::Elsewhere, "{target}");
        }
    }

    #[test]
    fn a_bad_escape_is_kept() {
        assert_eq!(
            LinkPlace::of("a%zz.png"),
            LinkPlace::Relative(vec!["a%zz.png".into()])
        );
    }
}
