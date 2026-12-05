//! The desktop apps' log: the lines the viewer and the editor write through the `log` facade
//! (app data they could not read or save, events of the system they do not receive, and at
//! [`LogLevel::Info`] what they did with an input), kept in a file in the app data folder so a
//! reason left there is found after the app closed (viewer.md 「저장하는 값」).
//!
//! Level: the environment variable [`LEVEL_VAR`] names it (`error`, `warn`, `info`, `debug`);
//! unset, the log writes warnings and errors, and a value that names no level is written to the
//! log as a warning. The apps have no setting for it.
//!
//! Input source: a line written to one of the targets the app names at install
//! ([`AppLog::install_noting_source`]) ends with the keyboard input source the system holds
//! selected at that moment (macOS, [`crate::input_source`]), so a key typed into words is told
//! apart by the source it came through.
//!
//! Bound: the file being written, [`log_file`] in [`LOG_FOLDER`], is closed and kept once it
//! passes the bound ([`LOG_FILE_BOUND`] bytes unless the app sets one), and the
//! [`LOG_FILES_KEPT`] closed files written last are kept beside it; an older one is deleted
//! when a newer one is closed. The log holds at most `(LOG_FILES_KEPT + 1)` bounds and a line.
//! Lines below the level are not written. The file is released when the [`AppLog`] the app
//! holds is dropped, on exit.

use std::ffi::OsStr;
use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::identity::AppIdentity;
use flexi_logger::{
    Cleanup, Criterion, DeferredNow, FileSpec, FlexiLoggerError, Logger, LoggerHandle, Naming,
    WriteMode, detailed_format,
};
use log::Record;

/// The folder of the log in the app data folder.
pub const LOG_FOLDER: &str = "logs";

/// The environment variable that names the log's level.
pub const LEVEL_VAR: &str = "TYPECORE_LOG";

/// The suffix of the log files.
const LOG_SUFFIX: &str = "log";

/// The name of the file being written by the app of `identity`, named by its log stem; a closed
/// one takes a number in place of `CURRENT` (`viewer_r00000.log`).
#[must_use]
pub fn log_file(identity: &AppIdentity) -> String {
    format!("{}_rCURRENT.{LOG_SUFFIX}", identity.log_stem)
}

/// The size in bytes past which the file being written is closed and a new one started.
pub const LOG_FILE_BOUND: u64 = 1 << 20;

/// How many closed files are kept beside the one being written.
pub const LOG_FILES_KEPT: usize = 2;

/// Which lines the log writes: those of the level and above.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogLevel {
    /// What failed.
    Error,
    /// What the app could not do, and errors.
    #[default]
    Warn,
    /// Those, and the lines that say what the app did with an input: a press that found no
    /// handle, a checkbox changed and by what, a key that reached text entry.
    Info,
    /// Those, and the lines the libraries the app runs on write for their own tracing.
    Debug,
}

impl LogLevel {
    /// The level `name` names (`error`, `warn`, `info`, `debug`, in any case), if any.
    #[must_use]
    pub fn named(name: &str) -> Option<LogLevel> {
        [
            LogLevel::Error,
            LogLevel::Warn,
            LogLevel::Info,
            LogLevel::Debug,
        ]
        .into_iter()
        .find(|level| name.trim().eq_ignore_ascii_case(level.spec()))
    }

    /// The level the value of [`LEVEL_VAR`] names, and the value itself when it names none
    /// (the level is then the default).
    #[must_use]
    pub fn from_var(value: Option<&OsStr>) -> (LogLevel, Option<String>) {
        let Some(value) = value else {
            return (LogLevel::default(), None);
        };
        match value.to_str().and_then(LogLevel::named) {
            Some(level) => (level, None),
            None => (
                LogLevel::default(),
                Some(value.to_string_lossy().into_owned()),
            ),
        }
    }

    /// The level below which lines are not written, as the logger reads it.
    fn spec(self) -> &'static str {
        match self {
            LogLevel::Error => "error",
            LogLevel::Warn => "warn",
            LogLevel::Info => "info",
            LogLevel::Debug => "debug",
        }
    }
}

/// How the log is installed.
#[derive(Clone, Copy, Debug)]
pub struct LogSetup {
    /// The lowest level written.
    pub level: LogLevel,
    /// The size in bytes past which the file being written is closed.
    pub bound: u64,
    /// The targets whose lines end with the input source selected at that moment.
    pub source_targets: &'static [&'static str],
}

impl Default for LogSetup {
    fn default() -> Self {
        LogSetup {
            level: LogLevel::default(),
            bound: LOG_FILE_BOUND,
            source_targets: &[],
        }
    }
}

/// The targets whose lines carry the input source, set once with the process's logger.
static SOURCE_TARGETS: OnceLock<&'static [&'static str]> = OnceLock::new();

/// The log installed for the process; dropping it writes what is buffered and closes the file.
pub struct AppLog {
    handle: LoggerHandle,
    dir: PathBuf,
}

impl AppLog {
    /// Installs the process's logger for the app of `identity`, writing into [`LOG_FOLDER`]
    /// under the app data folder `app_data`, at the level [`LEVEL_VAR`] names, with the file
    /// bound [`LOG_FILE_BOUND`].
    ///
    /// # Errors
    ///
    /// When a logger is installed already or the folder cannot be made.
    pub fn install(identity: &AppIdentity, app_data: &Path) -> Result<AppLog, FlexiLoggerError> {
        AppLog::install_noting_source(identity, app_data, &[])
    }

    /// [`AppLog::install`], with the lines written to `targets` ending in the input source.
    ///
    /// # Errors
    ///
    /// When a logger is installed already or the folder cannot be made.
    pub fn install_noting_source(
        identity: &AppIdentity,
        app_data: &Path,
        targets: &'static [&'static str],
    ) -> Result<AppLog, FlexiLoggerError> {
        let (level, unknown) = LogLevel::from_var(std::env::var_os(LEVEL_VAR).as_deref());
        let log = AppLog::install_at(
            identity,
            app_data,
            LogSetup {
                level,
                source_targets: targets,
                ..LogSetup::default()
            },
        )?;
        if let Some(value) = unknown {
            log::warn!(
                "{LEVEL_VAR}={value:?} names no level (error, warn, info, debug): the log writes warn and above"
            );
        }
        Ok(log)
    }

    /// [`AppLog::install`] at the default level with the file bound `bound` bytes.
    ///
    /// # Errors
    ///
    /// When a logger is installed already or the folder cannot be made.
    pub fn install_bounded(
        identity: &AppIdentity,
        app_data: &Path,
        bound: u64,
    ) -> Result<AppLog, FlexiLoggerError> {
        AppLog::install_at(
            identity,
            app_data,
            LogSetup {
                bound,
                ..LogSetup::default()
            },
        )
    }

    /// Installs the process's logger as `setup` states.
    ///
    /// # Errors
    ///
    /// When a logger is installed already or the folder cannot be made.
    pub fn install_at(
        identity: &AppIdentity,
        app_data: &Path,
        setup: LogSetup,
    ) -> Result<AppLog, FlexiLoggerError> {
        let dir = app_data.join(LOG_FOLDER);
        // The process holds one logger: the targets of the first install stand.
        SOURCE_TARGETS.get_or_init(|| setup.source_targets);
        let handle = Logger::try_with_str(setup.level.spec())?
            .log_to_file(
                FileSpec::default()
                    .directory(&dir)
                    .basename(identity.log_stem)
                    .suffix(LOG_SUFFIX)
                    .suppress_timestamp(),
            )
            .rotate(
                Criterion::Size(setup.bound),
                Naming::Numbers,
                Cleanup::KeepLogFiles(LOG_FILES_KEPT),
            )
            .cleanup_in_background_thread(false)
            .append()
            .write_mode(WriteMode::Direct)
            .format_for_files(line)
            .start()?;
        Ok(AppLog { handle, dir })
    }

    /// The folder the log files are in.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Writes what is buffered to the file.
    pub fn flush(&self) {
        self.handle.flush();
    }
}

/// One line of the log: its time, level, place and text, and for a target that notes the input
/// source, the source selected now.
fn line(w: &mut dyn Write, now: &mut DeferredNow, record: &Record) -> io::Result<()> {
    detailed_format(w, now, record)?;
    if SOURCE_TARGETS
        .get()
        .is_some_and(|targets| targets.contains(&record.target()))
    {
        write_source(w)?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn write_source(w: &mut dyn Write) -> io::Result<()> {
    match crate::input_source::selected() {
        Ok(source) => write!(w, "; input source {source}"),
        Err(why) => write!(w, "; input source unread: {why}"),
    }
}

/// Elsewhere the system's selected source is not read: the line carries the events alone.
#[cfg(not(target_os = "macos"))]
fn write_source(_: &mut dyn Write) -> io::Result<()> {
    Ok(())
}

impl fmt::Debug for AppLog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppLog")
            .field("dir", &self.dir)
            .finish_non_exhaustive()
    }
}

impl Drop for AppLog {
    fn drop(&mut self) {
        self.handle.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDENTITY: AppIdentity = AppIdentity {
        name: "Log Test",
        bundle_id: "dev.typecore.log-test",
        data_folder: "TypecoreLogTest",
        document_dir: ".typecore-log-test",
        default_stem: "document",
        open_extensions: &[],
        recent_kinds: &[],
        earlier: &[],
        log_stem: "log-test",
        window_document: "log-test-window.json",
    };

    const TYPED: &str = "log-test-typing";

    /// At the info level an info line is written and a debug line is not, and a line of a
    /// target that notes the input source ends with it on macOS; the process's logger is
    /// installed once, so this is the only test that installs it.
    #[test]
    fn the_info_level_writes_info_lines_and_no_finer() {
        let dir = std::env::temp_dir().join(format!("typecore-app-log-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let log = AppLog::install_at(
            &IDENTITY,
            &dir,
            LogSetup {
                level: LogLevel::Info,
                source_targets: &[TYPED],
                ..LogSetup::default()
            },
        )
        .expect("the log installs");
        log::info!("a press found no handle");
        log::info!(target: TYPED, "a key reached text entry");
        log::debug!("a frame was drawn");
        log.flush();
        let text = std::fs::read_to_string(log.dir().join(log_file(&IDENTITY)))
            .expect("the log file reads");
        drop(log);
        std::fs::remove_dir_all(&dir).expect("the folder is removed");
        let press = text.lines().find(|l| l.contains("a press found no handle"));
        assert!(press.is_some_and(|l| !l.contains("input source")), "{text}");
        let typed = text
            .lines()
            .find(|l| l.contains("a key reached text entry"));
        assert_eq!(
            typed.is_some_and(|l| l.contains("; input source ")),
            cfg!(target_os = "macos"),
            "{text}"
        );
        assert!(!text.contains("a frame was drawn"), "{text}");
    }

    /// The variable names a level in any case; unset or naming none, the level is warn, and a
    /// value naming none is handed back to be logged.
    #[test]
    fn the_level_is_read_from_the_variable() {
        assert_eq!(LogLevel::from_var(None), (LogLevel::Warn, None));
        for (value, level) in [
            ("error", LogLevel::Error),
            ("warn", LogLevel::Warn),
            ("Info", LogLevel::Info),
            (" debug ", LogLevel::Debug),
        ] {
            assert_eq!(
                LogLevel::from_var(Some(OsStr::new(value))),
                (level, None),
                "{value}"
            );
        }
        assert_eq!(
            LogLevel::from_var(Some(OsStr::new("verbose"))),
            (LogLevel::Warn, Some("verbose".to_owned()))
        );
        assert_eq!(LogLevel::default(), LogLevel::Warn);
    }
}
