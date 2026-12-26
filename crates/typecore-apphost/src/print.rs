//! A document an app made ready to print, and what became of it once the system was asked to
//! print it. The app composes the pages and makes them one PDF; the shell of the system it runs
//! on shows the print window over them (`typecore-desktop`, `typecore-web`).

use std::sync::Arc;

use crate::identity::AppIdentity;
use crate::names::{PDF_EXTENSION, file_stem};

/// A document ready for the system's print window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintDocument {
    /// The name the print window and the print queue show: the document's.
    pub title: String,
    /// The name of a file it is written to.
    pub file_name: String,
    /// The pages as one PDF, each the size of the paper it goes on.
    pub pdf: Arc<[u8]>,
}

impl PrintDocument {
    /// The document `title` of `identity`'s app, its pages in `pdf`.
    #[must_use]
    pub fn new(identity: &AppIdentity, title: String, pdf: Vec<u8>) -> Self {
        PrintDocument {
            file_name: format!("{}{PDF_EXTENSION}", file_stem(identity, &title)),
            title,
            pdf: pdf.into(),
        }
    }
}

/// What became of a document the system was asked to print.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Printed {
    /// Its print window was shown, and the person printed or cancelled there.
    Shown,
    /// The system gives an app no print window over a PDF: its PDF app opened the document,
    /// where the person prints it.
    Opened,
    /// The browser prints no PDF inside a page: it saved the document as a file.
    Saved,
    /// The system neither showed nor opened nor saved it.
    Failed,
}
