//! What the PDF export shows: the dialog, the question when the file exists, and the content
//! of the bar that says where the file went or why there is none, which the window's one bar
//! host shows (`hosts.rs`). Every text is a key of `pdf.ftl`; the state they show is
//! `export.rs`'s.

use std::path::Path;

use typecore_l10n::{Args, Key, Message};
use typecore_look::widgets::MessageKind;

use crate::App;
use crate::export::{LeftOut, LeftOutKind, Stage, cause_text};
use crate::keys;
use typecore_apphost::names::shown_name;

/// What a button of the export bar asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportBarAction {
    /// 「Finder에서 보기」: shows the saved file in the file manager.
    Reveal,
    /// 「열기」: opens the saved file in the system's PDF app.
    Open,
    /// 「다시 시도」: exports again with the same settings.
    Retry,
}

/// The bar the export shows once it ended: how it reads, what it says, its buttons.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportBar {
    pub kind: MessageKind,
    pub message: Message,
    pub actions: Vec<(Key, ExportBarAction)>,
}

impl App {
    /// The bar the export shows once it ended, if it did.
    pub fn export_bar(&self) -> Option<ExportBar> {
        match &self.export.stage {
            Stage::Saved(done) => {
                let args = Args::new()
                    .text("file", &done.file)
                    .text("folder", &done.folder);
                let (kind, message) = if done.left_out.is_empty() {
                    (MessageKind::Info, Message::new(keys::APP_PDF_DONE, args))
                } else {
                    (
                        MessageKind::Warning,
                        Message::new(
                            keys::APP_PDF_DONE_PARTLY,
                            args.text("reason", self.left_out_text(&done.left_out)),
                        ),
                    )
                };
                Some(ExportBar {
                    kind,
                    message,
                    actions: vec![
                        (keys::APP_PDF_REVEAL, ExportBarAction::Reveal),
                        (keys::APP_PDF_OPEN, ExportBarAction::Open),
                    ],
                })
            }
            Stage::Failed(failed) => Some(ExportBar {
                kind: MessageKind::Error,
                message: Message::new(
                    keys::APP_PDF_FAILURE,
                    Args::new().text("reason", cause_text(&self.l10n, self.texts, &failed.cause)),
                ),
                actions: vec![(keys::APP_PDF_RETRY, ExportBarAction::Retry)],
            }),
            _ => None,
        }
    }

    /// The sentences that say, for each kind of content the document left out in the order of
    /// [`LeftOutKind`], which pages it concerns.
    fn left_out_text(&self, left_out: &[LeftOut]) -> String {
        let pages = |l: &LeftOut| {
            l.pages
                .iter()
                .map(|number| {
                    self.l10n
                        .text_with(
                            keys::APP_PDF_PAGE,
                            &Args::new().number("number", *number as f64),
                        )
                        .to_string()
                })
                .collect::<Vec<_>>()
                .join(" \u{b7} ")
        };
        [
            (LeftOutKind::Text, keys::APP_PDF_LEFT_OUT_TEXT),
            (LeftOutKind::SvgPicture, keys::APP_PDF_LEFT_OUT_SVG),
            (LeftOutKind::Picture, keys::APP_PDF_LEFT_OUT_PICTURE),
        ]
        .into_iter()
        .filter_map(|(kind, key)| {
            let left = left_out.iter().find(|l| l.kind == kind)?;
            Some(
                self.l10n
                    .text_with(key, &Args::new().text("pages", pages(left)))
                    .to_string(),
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
    }

    /// Closes the bar the export showed once it ended.
    pub(crate) fn close_export_bar(&mut self) {
        if matches!(self.export.stage, Stage::Saved(_) | Stage::Failed(_)) {
            self.export.stage = Stage::Idle;
        }
    }
}

/// The name of `folder` as the dialog and the bars say it: its last part.
pub fn folder_name(folder: &Path) -> String {
    folder.file_name().map_or_else(
        || shown_name(&folder.display().to_string()),
        |n| shown_name(&n.to_string_lossy()),
    )
}
