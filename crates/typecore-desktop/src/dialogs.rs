//! The system's file dialogs and its print window: the open dialog 「열기」 asks for
//! (`App::take_open_request`), the save dialog the PDF export's 「위치」 asks for
//! (`App::take_location_request`) and the print window over a document the app made ready
//! (`App::take_print_request`).
//! The app has one host of them for all its windows, [`FileDialogs`] (viewer.md 「여러 창」
//! 대화상자): a window hands it what its app asked for after the app's frame, never inside
//! it ([`take_ask`]), and the host shows one dialog at a time without waiting for it, so every
//! window keeps drawing and answering screen readers while the dialog is up; a request made
//! meanwhile waits for it to close. macOS runs its print window over the whole app instead
//! ([`System::print`]). On macOS a file dialog is a sheet on the app's main window, so
//! the window that asked is brought forward first and the dialog is shown once it is in front.
//! The user's answer goes back to the
//! window that asked on the first frame after it arrives ([`Answered`]); a window closed
//! meanwhile is not there to take it.

use std::collections::VecDeque;
use std::future::{Future, ready};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context as TaskContext, Poll, Wake, Waker};

use eframe::egui::Context;
use rfd::AsyncFileDialog;
use typecore_app::App;
use typecore_app::export::LocationRequest;
use typecore_app::keys::APP_OPEN_DIALOG_TITLE;
use typecore_apphost::print::{PrintDocument, Printed};

use crate::print;

/// The answer of a dialog shown: the path the user chose, or `None` when they cancelled.
pub type Answer = Pin<Box<dyn Future<Output = Option<PathBuf>>>>;

/// What became of a document given to the system to print.
pub type PrintAnswer = Pin<Box<dyn Future<Output = Printed>>>;

/// What the system shows: each call starts a dialog and returns at once, with the answer to
/// come.
pub trait System {
    /// The open dialog titled `title`, its files named `filter`: a document folder or a
    /// document file.
    fn open(&self, title: &str, filter: &str) -> Answer;

    /// The save dialog `request` describes.
    fn save(&self, request: &LocationRequest) -> Answer;

    /// The print window over `document`. It may run over the whole app and return with the
    /// answer given.
    fn print(&self, document: &PrintDocument) -> PrintAnswer;
}

/// The system's dialogs: the file dialogs as `rfd` shows them, opening the files with
/// `extensions` and the folders whose entry module has the extension `entry`, and the print
/// window ([`print::show`]).
#[derive(Clone, Copy)]
pub struct Rfd {
    extensions: &'static [&'static str],
    #[cfg_attr(
        target_os = "macos",
        expect(dead_code, reason = "macOS's dialog picks the folder itself")
    )]
    entry: &'static str,
}

impl Rfd {
    /// The dialogs of an app that opens files with `extensions` and folders whose entry module
    /// has the extension `entry`.
    #[must_use]
    pub const fn new(extensions: &'static [&'static str], entry: &'static str) -> Self {
        Rfd { extensions, entry }
    }
}

impl System for Rfd {
    /// macOS picks a folder or a file in one dialog. The other desktops' dialogs pick a file
    /// or a folder, not both, so they pick a file: a document file, or a folder's entry module,
    /// which opens its folder (`App::open_path`).
    fn open(&self, title: &str, filter: &str) -> Answer {
        let dialog = AsyncFileDialog::new().set_title(title);
        #[cfg(target_os = "macos")]
        let picked = dialog
            .add_filter(filter, self.extensions)
            .pick_file_or_folder();
        #[cfg(not(target_os = "macos"))]
        let picked = {
            let mut extensions = self.extensions.to_vec();
            extensions.push(self.entry);
            dialog.add_filter(filter, &extensions).pick_file()
        };
        Box::pin(async move { picked.await.map(PathBuf::from) })
    }

    fn save(&self, request: &LocationRequest) -> Answer {
        let dialog = AsyncFileDialog::new()
            .set_title(&request.title)
            .set_file_name(&request.file_name)
            .add_filter("PDF", &["pdf"]);
        let dialog = match &request.folder {
            Some(folder) => dialog.set_directory(folder),
            None => dialog,
        };
        let chosen = dialog.save_file();
        Box::pin(async move { chosen.await.map(PathBuf::from) })
    }

    fn print(&self, document: &PrintDocument) -> PrintAnswer {
        Box::pin(ready(print::show(document)))
    }
}

/// A dialog a window asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// The open dialog, with its title and the name of its files in the window's language.
    Open { title: String, filter: String },
    /// The save dialog of the PDF export.
    Location(LocationRequest),
    /// The print window over a document.
    Print(PrintDocument),
}

/// What the user answered a dialog with: the path chosen, `None` when they cancelled; or what
/// became of the document to print.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answered {
    Open(Option<PathBuf>),
    Location(Option<PathBuf>),
    Print(Printed),
}

/// The dialog `app` asked for since the last call, if it did: the open dialog first, then the
/// save dialog, then the print window, when it asked for more than one.
pub fn take_ask(app: &mut App) -> Option<Ask> {
    if app.take_open_request() {
        let l10n = app.localizer();
        return Some(Ask::Open {
            title: l10n.text(APP_OPEN_DIALOG_TITLE).as_str().to_owned(),
            filter: l10n
                .text(app.texts().open_dialog_filter)
                .as_str()
                .to_owned(),
        });
    }
    app.take_location_request()
        .map(Ask::Location)
        .or_else(|| app.take_print_request().map(Ask::Print))
}

/// The answer to come of the dialog shown, whichever it is.
type Shown = Pin<Box<dyn Future<Output = Answered>>>;

/// The app's one host of the system's file dialogs and its print window, for windows named `W`.
///
/// Bound: one dialog shown, and one waiting request per window that asked while it is up (a
/// window asks again only after its app's frame, and an app keeps one request of each
/// kind).
pub struct FileDialogs<S, W> {
    system: S,
    shown: Option<(W, Shown)>,
    waiting: VecDeque<(W, Ask)>,
}

impl<S: System, W: Copy + PartialEq> FileDialogs<S, W> {
    /// The host showing `system`'s dialogs.
    pub fn new(system: S) -> Self {
        FileDialogs {
            system,
            shown: None,
            waiting: VecDeque::new(),
        }
    }

    /// Takes the dialog the window `window` asked for, shown when the one up closes.
    pub fn ask(&mut self, window: W, ask: Ask) {
        self.waiting.push_back((window, ask));
    }

    /// Forgets what the window `window` asked for: it closed.
    pub fn forget(&mut self, window: W) {
        self.waiting.retain(|(w, _)| *w != window);
    }

    /// Runs once a frame of the app's first window: shows the next dialog asked for when none is
    /// shown and its window is `ready` (in front, so the sheet goes on it), else names that
    /// window to bring forward first; and gives back the answer of the one shown once the user
    /// gave it, with the window that asked. The answer arriving asks `ctx` for a frame, which
    /// hands it over.
    pub fn update(
        &mut self,
        ctx: &Context,
        ready: impl Fn(W) -> bool,
    ) -> (Option<W>, Option<(W, Answered)>) {
        let mut opened = None;
        if self.shown.is_none()
            && let Some((window, _)) = self.waiting.front()
            && !ready(*window)
        {
            return (Some(*window), None);
        }
        if self.shown.is_none()
            && let Some((window, ask)) = self.waiting.pop_front()
        {
            self.shown = Some((window, self.show(&ask)));
            opened = Some(window);
        }
        let Some((window, answer)) = &mut self.shown else {
            return (opened, None);
        };
        let waker = Waker::from(Arc::new(Repaint(ctx.clone())));
        let Poll::Ready(answered) = answer.as_mut().poll(&mut TaskContext::from_waker(&waker))
        else {
            return (opened, None);
        };
        let window = *window;
        self.shown = None;
        // The next request waits for the next frame, which this answer asks for.
        ctx.request_repaint();
        (opened, Some((window, answered)))
    }

    /// Has the system show the dialog `ask` names.
    fn show(&self, ask: &Ask) -> Shown {
        match ask {
            Ask::Open { title, filter } => {
                let answer = self.system.open(title, filter);
                Box::pin(async move { Answered::Open(answer.await) })
            }
            Ask::Location(request) => {
                let answer = self.system.save(request);
                Box::pin(async move { Answered::Location(answer.await) })
            }
            Ask::Print(document) => {
                let answer = self.system.print(document);
                Box::pin(async move { Answered::Print(answer.await) })
            }
        }
    }
}

/// Wakes the app when a dialog answers: a frame, which hands the answer over.
struct Repaint(Context);

impl Wake for Repaint {
    fn wake(self: Arc<Self>) {
        self.0.request_repaint();
    }
}
