//! The system's part of an app's export on the desktop: showing the file in the file manager and
//! opening it in the app the system gives its kind ([`file_manager`]). The save dialog is the
//! window's file dialog host's.

use std::io;
use std::path::Path;

use typecore_app::export::ExportHost;
use typecore_apphost::file_manager;

/// The system's part of the export. The name and the folder a new export starts from are the
/// app's, read from the document it opened.
pub struct Host;

impl ExportHost for Host {
    fn reveal(&self, file: &Path) -> io::Result<()> {
        file_manager::reveal(file)
    }

    fn open(&self, file: &Path) -> io::Result<()> {
        file_manager::open(file)
    }
}
