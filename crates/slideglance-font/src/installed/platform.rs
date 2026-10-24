//! Where the operating system keeps the font files it has installed, and
//! which of its own families end a chain that has no app set to end in.
//!
//! The one place that knows a platform's font folders and families. Each
//! branch names the source of its list; a folder that does not exist on a
//! machine is listed anyway and simply holds nothing, and a family not
//! installed is passed over. Folders are read recursively, so a list names
//! the roots only.

use std::env;
use std::path::PathBuf;

/// The folders the operating system installs font files into, user folders
/// after the system's, each once.
#[must_use]
pub fn os_font_directories() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for dir in platform_directories() {
        if !out.contains(&dir) {
            out.push(dir);
        }
    }
    out
}

/// macOS: Apple's 「Font locations and their purposes on Mac」
/// (support.apple.com/en-us/103194) lists the system fonts in
/// `/System/Library/Fonts` (its `Supplemental` folder included), fonts for
/// every user in `/Library/Fonts`, fonts on a network in
/// `/Network/Library/Fonts`, and one user's in `~/Library/Fonts`.
#[cfg(target_os = "macos")]
fn platform_directories() -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/System/Library/Fonts"),
        PathBuf::from("/Library/Fonts"),
        PathBuf::from("/Network/Library/Fonts"),
    ];
    if let Some(home) = env::var_os("HOME").filter(|h| !h.is_empty()) {
        dirs.push(PathBuf::from(home).join("Library/Fonts"));
    }
    dirs
}

/// Windows: the system font folder is `FOLDERID_Fonts` of Microsoft's Known
/// Folders reference, `Fonts` under the Windows folder (`%WINDIR%`,
/// `C:\Windows` when unset); since Windows 10 version 1809 a font installed
/// for one user is copied to `%LOCALAPPDATA%\Microsoft\Windows\Fonts`.
#[cfg(target_os = "windows")]
fn platform_directories() -> Vec<PathBuf> {
    let windows = env::var_os("WINDIR")
        .or_else(|| env::var_os("SystemRoot"))
        .filter(|w| !w.is_empty())
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let mut dirs = vec![windows.join("Fonts")];
    if let Some(local) = env::var_os("LOCALAPPDATA").filter(|l| !l.is_empty()) {
        dirs.push(PathBuf::from(local).join(r"Microsoft\Windows\Fonts"));
    }
    dirs
}

/// Linux and the other Unix systems: the folders fontconfig's default
/// `fonts.conf` lists (`/usr/share/fonts`, `/usr/local/share/fonts`, the
/// XDG data folder's `fonts`, `$XDG_DATA_HOME/fonts` defaulting to
/// `~/.local/share/fonts`, and the legacy `~/.fonts`). A machine whose
/// `fonts.conf` adds folders of its own is not followed: the file is not
/// read.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn platform_directories() -> Vec<PathBuf> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/fonts"),
        PathBuf::from("/usr/local/share/fonts"),
    ];
    let home = env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from);
    let data = env::var_os("XDG_DATA_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".local/share")));
    if let Some(data) = data {
        dirs.push(data.join("fonts"));
    }
    if let Some(home) = home {
        dirs.push(home.join(".fonts"));
    }
    dirs
}

/// The families the operating system installs with itself that end a chain
/// whose app set reads none of its last-resort faces, in the order they are
/// tried: a Latin family first, then families for the scripts it lacks, as
/// [`crate::app_fonts::LAST_RESORT_FAMILIES`] orders the app set's.
#[must_use]
pub fn os_last_resort_families() -> &'static [&'static str] {
    PLATFORM_LAST_RESORT
}

/// macOS: the families of the files macOS installs in `/System/Library/Fonts`
/// and its `Supplemental` folder (Apple's 「Fonts included with macOS」,
/// support.apple.com/en-us/103203).
#[cfg(target_os = "macos")]
const PLATFORM_LAST_RESORT: &[&str] = &[
    "Helvetica",
    "Apple SD Gothic Neo",
    "Hiragino Sans GB",
    "Geeza Pro",
    "Arial Hebrew",
    "Kohinoor Devanagari",
    "Thonburi",
    "STIX Two Math",
    "Arial Unicode MS",
];

/// Windows: the families of Microsoft's 「Windows 10 font list」 (learn.microsoft.com,
/// typography/fonts/windows_10_font_list) that every edition installs.
#[cfg(target_os = "windows")]
const PLATFORM_LAST_RESORT: &[&str] = &[
    "Arial",
    "Malgun Gothic",
    "Yu Gothic",
    "Microsoft YaHei",
    "Microsoft JhengHei",
    "Nirmala UI",
    "Leelawadee UI",
    "Cambria Math",
    "Segoe UI Symbol",
];

/// Linux and the other Unix systems: the families the common distributions
/// install with their desktop (DejaVu with fontconfig's default
/// configuration, Noto with GNOME and KDE).
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const PLATFORM_LAST_RESORT: &[&str] = &[
    "DejaVu Sans",
    "Noto Sans",
    "Noto Sans CJK KR",
    "Noto Sans Arabic",
    "Noto Sans Hebrew",
    "Noto Sans Devanagari",
    "Noto Sans Thai",
];
