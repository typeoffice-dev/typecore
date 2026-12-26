//! What a window prints: the pages the product composed, made one PDF off the UI thread with
//! their number in the status line meanwhile, handed to the app's shell for the system's print
//! window ([`App::take_print_request`], [`App::answer_print`]), and the bar that says where the
//! document went when no such window was shown or why nothing was printed.
//!
//! A print reads the document the window shows when it starts, as the PDF export does
//! (`export.rs`): the canvas draws an edit that arrives meanwhile as it always does, and the
//! print keeps the document it started with. The copy is made once per print, never per edit.

use typecore_apphost::print::{PrintDocument, Printed};
#[cfg(not(target_arch = "wasm32"))]
use typecore_l10n::ScreenText;
use typecore_l10n::{Args, Message};
use typecore_look::widgets::MessageKind;

use crate::App;
#[cfg(not(target_arch = "wasm32"))]
use crate::export::{ExportCause, cause_message};
#[cfg(not(target_arch = "wasm32"))]
use crate::jobs::{self, JobControl, JobEnd, JobId, JobRunner};
use crate::keys;
#[cfg(not(target_arch = "wasm32"))]
use crate::texts::AppTexts;
#[cfg(not(target_arch = "wasm32"))]
use egui::Context;

/// The print of a window. Bound: one document, from the moment its pages are made (one entry of
/// the job runner, which holds one job) until the shell took it.
pub struct Printing {
    stage: Stage,
    /// Makes the pages; the PDF, or why there is none.
    #[cfg(not(target_arch = "wasm32"))]
    jobs: JobRunner<Vec<u8>, ExportCause>,
}

impl Default for Printing {
    fn default() -> Self {
        Printing {
            stage: Stage::Idle,
            #[cfg(not(target_arch = "wasm32"))]
            jobs: JobRunner::new(1),
        }
    }
}

/// Where a print stands.
#[derive(Default)]
enum Stage {
    /// Nothing is printed and nothing is said of a print.
    #[default]
    Idle,
    /// The pages of the document `title` are being made.
    #[cfg(not(target_arch = "wasm32"))]
    Making {
        title: String,
        total: usize,
        job: JobId,
    },
    /// The document is made and the shell has not taken it yet.
    Ready(PrintDocument),
    /// The shell took the document `title` and has not answered.
    Shown { title: String },
    /// The shell answered, and the bar says what became of the document `title`.
    Answered { title: String, printed: Printed },
    /// Nothing was printed, and the bar says why.
    Failed(Message),
}

impl App {
    /// Makes the document `title` ready to print off the UI thread: `make` draws its pages,
    /// tells its control after each of them how many of the `total` are drawn, and answers
    /// their PDF. The bar of the print before goes. Nothing happens while one is made or shown
    /// ([`App::is_printing`]).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn start_print(
        &mut self,
        ctx: &Context,
        title: String,
        total: usize,
        make: impl FnOnce(&JobControl) -> Result<Vec<u8>, ExportCause> + Send + 'static,
    ) {
        if self.is_printing() {
            return;
        }
        let started = self
            .printing
            .jobs
            .start(jobs::waker(ctx), "print", total, make);
        self.printing.stage = match started {
            Ok(job) => Stage::Making { title, total, job },
            Err(_) => Stage::Failed(print_cause(self.texts, &ExportCause::Unstarted)),
        };
    }

    /// Hands the document `title`, its pages in `pdf`, to the shell to print: a page on the web
    /// makes it at once, having no thread to make it on.
    pub fn print(&mut self, title: String, pdf: Vec<u8>) {
        self.printing.stage = Stage::Ready(PrintDocument::new(self.identity, title, pdf));
    }

    /// Says that nothing is printed, and why.
    pub fn refuse_print(&mut self, reason: Message) {
        self.printing.stage = Stage::Failed(reason);
    }

    /// Whether a document is made or shown to print; no other is started meanwhile.
    #[must_use]
    pub fn is_printing(&self) -> bool {
        match &self.printing.stage {
            Stage::Idle | Stage::Answered { .. } | Stage::Failed(_) => false,
            Stage::Ready(_) | Stage::Shown { .. } => true,
            #[cfg(not(target_arch = "wasm32"))]
            Stage::Making { .. } => true,
        }
    }

    /// Takes the end of the pages being made, and asks for the next look while they are.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn poll_print(&mut self, ctx: &Context) {
        let ends = jobs::poll(&mut self.printing.jobs, ctx);
        let Stage::Making { job, .. } = &self.printing.stage else {
            return;
        };
        let Some((_, end)) = ends.into_iter().find(|(id, _)| id == job) else {
            return;
        };
        let Stage::Making { title, .. } = std::mem::take(&mut self.printing.stage) else {
            return;
        };
        self.printing.stage = match end {
            JobEnd::Done(pdf) => Stage::Ready(PrintDocument::new(self.identity, title, pdf)),
            JobEnd::Failed(cause) => Stage::Failed(print_cause(self.texts, &cause)),
            JobEnd::Interrupted => {
                Stage::Failed(print_cause(self.texts, &ExportCause::Interrupted))
            }
        };
    }

    /// The document made ready since the last call, which the app's shell shows the system's
    /// print window over and answers with [`App::answer_print`].
    pub fn take_print_request(&mut self) -> Option<PrintDocument> {
        match std::mem::take(&mut self.printing.stage) {
            Stage::Ready(document) => {
                self.printing.stage = Stage::Shown {
                    title: document.title.clone(),
                };
                Some(document)
            }
            stage => {
                self.printing.stage = stage;
                None
            }
        }
    }

    /// Takes what became of the document the shell took.
    pub fn answer_print(&mut self, printed: Printed) {
        let Stage::Shown { title } = std::mem::take(&mut self.printing.stage) else {
            return;
        };
        self.printing.stage = match printed {
            // The person printed or cancelled in the system's own window: nothing is left to say.
            Printed::Shown => Stage::Idle,
            printed => Stage::Answered { title, printed },
        };
    }

    /// The status line's text while pages are made to print.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn print_progress(&self) -> Option<ScreenText> {
        let Stage::Making { total, job, .. } = &self.printing.stage else {
            return None;
        };
        let done = self.printing.jobs.progress(*job).map_or(0, |p| p.done);
        Some(
            self.l10n.text_with(
                keys::APP_PRINT_PROGRESS,
                &Args::new()
                    .number("done", done as f64)
                    .number("total", *total as f64),
            ),
        )
    }

    /// What the bar says of the last print, if anything: its kind and its text.
    #[must_use]
    pub fn print_bar(&self) -> Option<(MessageKind, Message)> {
        match &self.printing.stage {
            Stage::Answered { title, printed } => {
                let named = || Args::new().text("title", title);
                match printed {
                    Printed::Shown => None,
                    Printed::Opened => Some((
                        MessageKind::Info,
                        Message::new(keys::APP_PRINT_OPENED, named()),
                    )),
                    Printed::Saved => Some((
                        MessageKind::Info,
                        Message::new(keys::APP_PRINT_SAVED, named()),
                    )),
                    Printed::Failed => Some((
                        MessageKind::Error,
                        Message::from(keys::APP_PRINT_WINDOW_FAILED),
                    )),
                }
            }
            Stage::Failed(reason) => Some((
                MessageKind::Error,
                Message::new(
                    keys::APP_PRINT_FAILURE,
                    Args::new().message("reason", reason.clone()),
                ),
            )),
            _ => None,
        }
    }

    /// Closes the bar that says what became of the last print.
    pub(crate) fn close_print_bar(&mut self) {
        if matches!(
            self.printing.stage,
            Stage::Answered { .. } | Stage::Failed(_)
        ) {
            self.printing.stage = Stage::Idle;
        }
    }

    /// Drops the print of the document that was shown: pages being made stop at the next one,
    /// and the bar goes. A document the shell took stays with the system's window.
    pub fn reset_print(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.printing.jobs.cancel_all();
        if !matches!(self.printing.stage, Stage::Shown { .. }) {
            self.printing.stage = Stage::Idle;
        }
    }
}

/// Why the pages to print could not be made: an export's causes, worded for a print where the
/// export's sentence names the export.
#[cfg(not(target_arch = "wasm32"))]
fn print_cause(texts: &AppTexts, cause: &ExportCause) -> Message {
    match cause {
        ExportCause::NoPages => Message::from(keys::APP_PRINT_CAUSE_NO_PAGES),
        ExportCause::Unstarted => Message::from(keys::APP_PRINT_CAUSE_UNSTARTED),
        ExportCause::Interrupted => Message::from(keys::APP_PRINT_CAUSE_INTERRUPTED),
        cause => cause_message(texts, cause),
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
