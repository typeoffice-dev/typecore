//! The rows a start page lists the recent documents by: each entry's name, the folder it is
//! in and when it last changed, read from the file system. The app writes the time relative to
//! today with its localizer (viewer.md 「시작 쪽과 최근 목록」) and hands the rows to the start
//! page widget.

use std::fs;
use std::path::Path;
use std::time::SystemTime;

use icu_calendar::Date;
use icu_datetime::input::Time;
use jiff::Timestamp;
use jiff::civil::DateTime as CivilDateTime;
use jiff::tz::TimeZone;
use typecore_l10n::DateTime;

use super::{RecentKind, RecentList};
use crate::names::shown_name;

/// One row of the start page's recent list.
#[derive(Clone, Debug, PartialEq)]
pub struct RecentRow {
    /// The folder's name or the file's name without its extension, as written.
    pub name: String,
    /// The folder it is in, the home folder written `~`.
    pub location: String,
    /// When it was last changed, on the system's clock in its time zone; `None` when the
    /// system does not say.
    pub modified: Option<DateTime>,
    pub kind: RecentKind,
}

/// The rows of the first `shown` entries of `list`, read from the file system now. `module` is
/// the file name of a document folder's entry module, whose change dates the folder too.
#[must_use]
pub fn rows(list: &RecentList, shown: usize, module: &str) -> Vec<RecentRow> {
    let home = dirs::home_dir();
    list.entries()
        .iter()
        .take(shown)
        .map(|entry| RecentRow {
            name: entry.name(),
            location: location(entry.path.parent().unwrap_or(&entry.path), home.as_deref()),
            modified: changed(&entry.path, entry.kind, module).and_then(local_date_time),
            kind: entry.kind,
        })
        .collect()
}

/// `path` as the start page shows it: below the home folder `home` as `~/…`.
#[must_use]
pub fn location(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~/{}", shown_name(&rest.to_string_lossy())),
        None => shown_name(&path.to_string_lossy()),
    }
}

/// How many entries of a document's folder are read for its date: more than a document keeps
/// beside its entry module, and a bound for a folder that holds anything else.
const ENTRIES_READ: usize = 256;

/// When the document at `path` last changed: a file's modification time, and for a folder the
/// latest of the folder's, its entry module's (`module`) and those of the folders it holds, which
/// a file written into one of them dates. A hidden folder is the app's own and dates nothing.
#[must_use]
pub fn changed(path: &Path, kind: RecentKind, module: &str) -> Option<SystemTime> {
    let at = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
    if !kind.folder {
        return at(path);
    }
    let held = fs::read_dir(path)
        .into_iter()
        .flatten()
        .take(ENTRIES_READ)
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|entry| entry.metadata().and_then(|m| m.modified()).ok())
        .max();
    at(path).max(at(&path.join(module))).max(held)
}

/// When the file or the folder at `path` was made, where the file system keeps it.
#[must_use]
pub fn made(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.created()).ok()
}

/// `at` in the system's time zone.
#[must_use]
pub fn local_civil(at: SystemTime) -> Option<CivilDateTime> {
    let zoned = Timestamp::try_from(at)
        .ok()?
        .to_zoned_datetime(TimeZone::system());
    Some(zoned.datetime())
}

/// `at` on the system's clock in the system's time zone, to the second.
#[must_use]
pub fn local_date_time(at: SystemTime) -> Option<DateTime> {
    let civil = local_civil(at)?;
    let date = Date::try_new_iso(
        i32::from(civil.year()),
        u8::try_from(civil.month()).ok()?,
        u8::try_from(civil.day()).ok()?,
    )
    .ok()?;
    let time = Time::try_new(
        u8::try_from(civil.hour()).ok()?,
        u8::try_from(civil.minute()).ok()?,
        u8::try_from(civil.second()).ok()?,
        0,
    )
    .ok()?;
    Some(DateTime { date, time })
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;
    use crate::recent::RecentEntry;
    use crate::test_app::{FILE, FOLDER};

    #[test]
    fn a_path_below_home_is_written_from_the_tilde() {
        let home = Path::new("/Users/someone");
        assert_eq!(
            location(Path::new("/Users/someone/Decks/q"), Some(home)),
            "~/Decks/q"
        );
        assert_eq!(location(Path::new("/Users/someone"), Some(home)), "~");
        assert_eq!(
            location(Path::new("/Volumes/x/q"), Some(home)),
            "/Volumes/x/q"
        );
        assert_eq!(location(Path::new("/Volumes/x/q"), None), "/Volumes/x/q");
    }

    #[test]
    fn the_unix_epoch_is_a_civil_date() {
        let at = local_date_time(UNIX_EPOCH).unwrap();
        // 1970-01-01 at UTC and east of it, 1969-12-31 west of it.
        let year = at.date.era_year().extended_year;
        assert!(year == 1970 || year == 1969, "{year}");
    }

    /// A slide written into the deck's folder of slides dates the deck, which itself and whose
    /// entry module stand as they were; what the app keeps in a folder of its own does not.
    #[cfg(unix)]
    #[test]
    fn a_folder_is_dated_by_the_folders_it_holds() {
        let dir = std::env::temp_dir().join(format!("typecore-changed-{}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).unwrap();
        }
        for folder in ["slides", ".own"] {
            fs::create_dir_all(dir.join(folder)).unwrap();
        }
        let dated = |folder: &str, days: u64| {
            let at = SystemTime::now() + Duration::from_secs(86_400 * days);
            let opened = File::open(dir.join(folder)).unwrap();
            opened.set_modified(at).unwrap();
            at
        };
        let slides = dated("slides", 2);
        dated(".own", 5);
        assert_eq!(changed(&dir, FOLDER, "deck.tsx"), Some(slides));
        assert!(made(&dir).is_none_or(|at| at < slides));
        assert_eq!(made(&dir.join("gone")), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A row is named by its entry and dated by the later of the folder and its entry module;
    /// only the entries shown are read, and an entry that is gone has no date.
    #[test]
    fn the_rows_are_the_entries_shown_dated_by_the_folder_or_its_module() {
        let dir = std::env::temp_dir().join(format!("typecore-rows-{}", std::process::id()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).unwrap();
        }
        let deck = dir.join("quarterly");
        std::fs::create_dir_all(&deck).unwrap();
        let module = deck.join("deck.tsx");
        std::fs::write(&module, b"export default null").unwrap();
        let later = SystemTime::now() + Duration::from_secs(86_400 * 3);
        File::options()
            .write(true)
            .open(&module)
            .unwrap()
            .set_modified(later)
            .unwrap();
        let mut list = RecentList::default();
        for (path, kind, opened) in [
            (dir.join("never-read"), FOLDER, 1),
            (deck.clone(), FOLDER, 2),
            (dir.join("gone.pptx"), FILE, 3),
        ] {
            list.record(RecentEntry { path, kind, opened });
        }
        let read = rows(&list, 2, "deck.tsx");
        let names: Vec<&str> = read.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, ["gone", "quarterly"]);
        assert_eq!(read[0].modified, None);
        assert_eq!(read[0].kind, FILE);
        assert_eq!(read[1].modified, local_date_time(later));
        let folder = std::fs::metadata(&deck).unwrap().modified().unwrap();
        assert_eq!(
            rows(&list, 2, "other.tsx")[1].modified,
            local_date_time(folder)
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
