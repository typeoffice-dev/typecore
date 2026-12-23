//! The system's print window over a document the app made ready to print (`App::take_print_request`).
//!
//! macOS shows its print window over the document's pages. Windows and Linux give an app no
//! print window over a PDF: the document is written to the system's temporary folder and opened
//! in the PDF app, whose print command the person uses. It stands in a folder only this user can
//! read, until the next print or the app's end ([`forget`]).

use typecore_apphost::print::{PrintDocument, Printed};

#[cfg(any(not(target_os = "macos"), test))]
use std::fs::OpenOptions;
#[cfg(all(unix, any(not(target_os = "macos"), test)))]
use std::fs::Permissions;
#[cfg(any(not(target_os = "macos"), test))]
use std::io::{self, Write};
#[cfg(all(unix, any(not(target_os = "macos"), test)))]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
#[cfg(any(not(target_os = "macos"), test))]
use std::path::{Path, PathBuf};
#[cfg(any(not(target_os = "macos"), test))]
use std::sync::{Mutex, PoisonError};

#[cfg(any(not(target_os = "macos"), test))]
use tempfile::{Builder, TempDir};

#[cfg(not(target_os = "macos"))]
use typecore_apphost::file_manager;

// The view a print's sheets come from: the methods AppKit asks it for its pages.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod sheets;
#[cfg(target_os = "macos")]
mod window;

/// Shows the print window over `document`, on the app's main thread, and returns once the
/// person printed or cancelled there; or opens it in the PDF app where the system has no such
/// window.
#[must_use]
pub fn show(document: &PrintDocument) -> Printed {
    #[cfg(target_os = "macos")]
    let printed = window::show(document);
    #[cfg(not(target_os = "macos"))]
    let printed = match open(document) {
        Ok(()) => Printed::Opened,
        Err(error) => {
            log::error!("the pages to print were not opened: {error}");
            Printed::Failed
        }
    };
    printed
}

/// Removes the document printed last, which a PDF app may have open: the app calls it as it ends.
pub fn forget() {
    #[cfg(not(target_os = "macos"))]
    HELD.hold(None);
}

/// The document the PDF app was given last.
#[cfg(not(target_os = "macos"))]
static HELD: Held = Held::new();

/// Writes `document` and opens it in the PDF app; the document printed before goes.
#[cfg(not(target_os = "macos"))]
fn open(document: &PrintDocument) -> io::Result<()> {
    let (folder, file) = write(document, &std::env::temp_dir())?;
    file_manager::open(&file)?;
    HELD.hold(Some(folder));
    Ok(())
}

/// The folder of the document a PDF app was given. Bound: one, whose place the next takes.
#[cfg(any(not(target_os = "macos"), test))]
struct Held(Mutex<Option<TempDir>>);

#[cfg(any(not(target_os = "macos"), test))]
impl Held {
    const fn new() -> Self {
        Held(Mutex::new(None))
    }

    /// Holds `folder` and removes the one held before with its document.
    fn hold(&self, folder: Option<TempDir>) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(before) = std::mem::replace(&mut *held, folder) else {
            return;
        };
        // Windows refuses while a PDF app holds the file open.
        if let Err(error) = before.close() {
            log::warn!("a printed document stays in the temporary folder: {error}");
        }
    }
}

/// Writes `document` below `temp`, in a folder of its own that no other user of the system can
/// open or list, and answers the folder, which goes when dropped, and the file.
#[cfg(any(not(target_os = "macos"), test))]
fn write(document: &PrintDocument, temp: &Path) -> io::Result<(TempDir, PathBuf)> {
    let mut builder = Builder::new();
    builder.prefix("typecore-print-");
    #[cfg(unix)]
    builder.permissions(Permissions::from_mode(0o700));
    let folder = builder.tempdir_in(temp)?;

    let path = folder.path().join(&document.file_name);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    options.open(&path)?.write_all(&document.pdf)?;
    Ok((folder, path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::Arc;

    fn document(pdf: &[u8]) -> PrintDocument {
        PrintDocument {
            title: "Report".into(),
            file_name: "Report.pdf".into(),
            pdf: Arc::from(pdf),
        }
    }

    #[test]
    fn a_printed_document_goes_with_the_next_and_at_the_end() {
        let temp = tempfile::tempdir().expect("a folder");
        let held = Held::new();
        let (folder, first) = write(&document(b"%PDF first"), temp.path()).expect("written");
        held.hold(Some(folder));
        assert_eq!(
            first.file_name().and_then(|n| n.to_str()),
            Some("Report.pdf")
        );
        assert_eq!(fs::read(&first).expect("the file"), b"%PDF first");

        let (folder, second) = write(&document(b"%PDF second"), temp.path()).expect("written");
        held.hold(Some(folder));
        assert!(!first.exists(), "the document printed before went");
        assert_eq!(fs::read(&second).expect("the file"), b"%PDF second");

        held.hold(None);
        let left = fs::read_dir(temp.path()).expect("the folder").count();
        assert_eq!(left, 0, "nothing is left as the app ends");
    }

    #[cfg(unix)]
    #[test]
    fn no_other_user_can_read_a_printed_document() {
        let temp = tempfile::tempdir().expect("a folder");
        let (folder, file) = write(&document(b"%PDF"), temp.path()).expect("written");
        let mode = |path: &Path| fs::metadata(path).expect("there").permissions().mode() & 0o777;
        assert_eq!(mode(folder.path()), 0o700);
        assert_eq!(mode(&file), 0o600);
    }
}
