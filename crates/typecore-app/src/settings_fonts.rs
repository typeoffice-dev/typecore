//! The settings page's 「글꼴」 section (mockup 「뷰어 · 설정 · 글꼴」): whether the fonts
//! installed on the machine are read (desktop), the fetched groups' size and folder with
//! 「Finder에서 보기」 and 「받은 글꼴 지우기」, 「모두 받기」, and the table of the font groups,
//! each with its size, its state and 「받기」 · 「지우기」 · 「취소」 ([`crate::font_fetch`]).
//!
//! A fetch keeps running when the page closes; the status bar shows it.

#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

use egui::Ui;
use typecore_l10n::{Args, Localizer, Message};
use typecore_look::Look;
use typecore_look::widgets::{Button, SettingRow};

use crate::App;
use crate::components::font_table::{FontGroupRow, FontGroupState, FontGroupTable};
use crate::font_fetch::{FontDownloads, FontPlace, GroupState};
use crate::fonts_ui::{group_name, place_summary};
use crate::keys;
#[cfg(not(target_arch = "wasm32"))]
use typecore_apphost::recent::location;
use typecore_look::widgets::SettingGroup;
use typecore_panels::FontTexts;

/// What the user did in the 「글꼴」 section beside the installed fonts row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontIntent {
    /// 「받기」 on a group's row.
    Fetch(String),
    /// 「지우기」 on a group's row.
    Forget(String),
    /// 「취소」 on the row of the group being fetched.
    Cancel,
    /// 「모두 받기」.
    FetchAll,
    /// 「받은 글꼴 지우기」.
    ForgetAll,
    /// 「Finder에서 보기」 (desktop).
    #[cfg(not(target_arch = "wasm32"))]
    Reveal,
}

/// `bytes` in megabytes to one decimal.
fn megabytes(bytes: u64) -> f64 {
    (bytes as f64 / 1_000_000.0 * 10.0).round() / 10.0
}

/// 「컴퓨터에 설치된 글꼴 사용」, standing `on`: what the user changed it to.
#[cfg(not(target_arch = "wasm32"))]
pub fn installed_fonts_row(
    ui: &mut Ui,
    (look, l10n, texts): (&Look, &Localizer, &FontTexts),
    on: bool,
) -> Option<bool> {
    let mut chosen = on;
    SettingRow::new(l10n.text(texts.installed_fonts))
        .description(l10n.text(texts.installed_fonts_description))
        .checkbox(ui, look, &mut chosen);
    (chosen != on).then_some(chosen)
}

/// The rows the section begins with (`first`), the fetched groups' row, 「모두 받기」 and the
/// table of the groups as `downloads` stand; what the user did.
pub fn font_set_rows(
    ui: &mut Ui,
    (look, l10n, texts): (&Look, &Localizer, &FontTexts),
    downloads: &FontDownloads<&'static str>,
    first: impl FnOnce(&mut Ui),
) -> Vec<FontIntent> {
    let mut intents = Vec::new();
    let Some(store) = downloads.store() else {
        // Without the store of the app font set there are no groups to list.
        SettingGroup::untitled().show(ui, first);
        return intents;
    };
    let fetched = store.fetched_bytes();
    let missing: u64 = store
        .groups()
        .iter()
        .filter(|g| !g.essential && !store.holds_group(&g.id))
        .map(|g| g.bytes)
        .sum();
    SettingGroup::untitled().show(ui, |ui| {
        first(ui);
        let size = Args::new().number("size", megabytes(fetched));
        #[cfg(not(target_arch = "wasm32"))]
        let description = match store.fetched_folder() {
            Some(folder) => l10n.text_with(
                keys::APP_SETTINGS_DOWNLOADED_FONTS_WHERE,
                &size
                    .clone()
                    .text("folder", location(folder, dirs::home_dir().as_deref())),
            ),
            None => l10n.text_with(keys::APP_SETTINGS_DOWNLOADED_FONTS_SIZE, &size),
        };
        #[cfg(target_arch = "wasm32")]
        let description = l10n.text_with(keys::APP_SETTINGS_DOWNLOADED_FONTS_SIZE, &size);
        SettingRow::new(l10n.text(keys::APP_SETTINGS_DOWNLOADED_FONTS))
            .description(description)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    #[cfg(not(target_arch = "wasm32"))]
                    if ui
                        .add(Button::secondary(
                            look,
                            l10n.text(keys::APP_SETTINGS_REVEAL),
                        ))
                        .clicked()
                    {
                        intents.push(FontIntent::Reveal);
                    }
                    let forget =
                        Button::secondary(look, l10n.text(keys::APP_SETTINGS_DELETE_FONTS))
                            .enabled(fetched > 0);
                    if ui.add(forget).clicked() {
                        intents.push(FontIntent::ForgetAll);
                    }
                });
            });
        SettingRow::new(l10n.text(texts.fetch_all))
            .description(l10n.text(texts.fetch_all_description))
            .show(ui, |ui| {
                let all = Button::secondary(
                    look,
                    l10n.text_with(
                        keys::APP_SETTINGS_DOWNLOAD_ALL,
                        &Args::new().number("size", megabytes(missing)),
                    ),
                )
                .enabled(missing > 0);
                if ui.add(all).clicked() {
                    intents.push(FontIntent::FetchAll);
                }
            });
        // Where the sets are downloaded from: the domain, and the mirror font-origin.json
        // names when it names one.
        if let Some(place) = downloads.place() {
            let key = match place {
                FontPlace::Lock(_) => keys::APP_SETTINGS_FONT_SOURCE__LOCK,
                FontPlace::Mirror(_) => keys::APP_SETTINGS_FONT_SOURCE__MIRROR,
                FontPlace::Page(_) => keys::APP_SETTINGS_FONT_SOURCE__PAGE,
            };
            let args = Args::new().message("place", place_summary(&place));
            SettingRow::new(l10n.text(keys::APP_SETTINGS_FONT_SOURCE))
                .description(l10n.text_with(key, &args))
                .show(ui, |_| {});
            // The full base address of each folder, one to a line.
            let addresses = Args::new().text("addresses", place.bases().join("\n"));
            SettingRow::new(l10n.text(keys::APP_SETTINGS_FONT_ADDRESSES))
                .description(
                    l10n.text_with(keys::APP_SETTINGS_FONT_ADDRESSES__DESCRIPTION, &addresses),
                )
                .show(ui, |_| {});
        }
    });
    let rows: Vec<FontGroupRow> = store
        .groups()
        .iter()
        .map(|g| {
            let family = g
                .files
                .first()
                .and_then(|f| store.file(f))
                .map_or_else(String::new, |f| f.family.clone());
            // The base group names its scripts; every other names its family after it.
            let name = match (group_name(&g.id), g.essential && g.id == "base") {
                (Some(key), true) => l10n.text(key),
                (Some(key), false) => l10n.text_with(
                    keys::APP_FONTS_SET_ROW,
                    &Args::new()
                        .message("name", Message::from(key))
                        .text("family", family),
                ),
                (None, _) => l10n.text_with(
                    keys::APP_FONTS_SET_ROW,
                    &Args::new().text("name", &g.id).text("family", family),
                ),
            };
            let size = l10n.text_with(
                keys::APP_SETTINGS_DOWNLOADED_FONTS_SIZE,
                &Args::new().number("size", megabytes(g.bytes)),
            );
            let (state, action) = match downloads.state_of(g) {
                GroupState::Included => (
                    FontGroupState::Text(l10n.text(keys::APP_FONTS_STATE_INCLUDED)),
                    None,
                ),
                GroupState::Fetched => (
                    FontGroupState::Fetched(l10n.text(keys::APP_FONTS_STATE_DOWNLOADED)),
                    Some(l10n.text(keys::APP_FONTS_DELETE)),
                ),
                GroupState::Missing => (
                    FontGroupState::Text(l10n.text(keys::APP_FONTS_STATE_NOT_DOWNLOADED)),
                    Some(l10n.text(keys::APP_FONTS_DOWNLOAD)),
                ),
                GroupState::Fetching(share) => (
                    FontGroupState::Fetching(share, l10n.text(keys::APP_FONTS_STATE_DOWNLOADING)),
                    Some(l10n.text(keys::APP_FONTS_CANCEL)),
                ),
                GroupState::Queued => (
                    FontGroupState::Fetching(0.0, l10n.text(keys::APP_FONTS_STATE_DOWNLOADING)),
                    Some(l10n.text(keys::APP_FONTS_CANCEL)),
                ),
            };
            FontGroupRow {
                name,
                size,
                state,
                action,
            }
        })
        .collect();
    let table = FontGroupTable {
        look,
        headers: [
            l10n.text(keys::APP_FONTS_COLUMN_NAME),
            l10n.text(keys::APP_FONTS_COLUMN_SIZE),
            l10n.text(keys::APP_FONTS_COLUMN_STATE),
        ],
        rows: &rows,
    };
    if let Some(index) = table.show(ui)
        && let Some(group) = store.groups().get(index)
    {
        intents.push(match downloads.state_of(group) {
            GroupState::Fetched => FontIntent::Forget(group.id.clone()),
            GroupState::Fetching(_) | GroupState::Queued => FontIntent::Cancel,
            GroupState::Missing | GroupState::Included => FontIntent::Fetch(group.id.clone()),
        });
    }
    intents
}

/// What the app does after [`apply_font_intent`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontIntentEnd {
    Done,
    /// The fonts folder refused a removal: the files before it are gone, the rest stay.
    Kept,
    /// The folder of the fetched groups is shown in the system's file manager.
    #[cfg(not(target_arch = "wasm32"))]
    Reveal(PathBuf),
}

/// Does in `downloads` what the user did in the 「글꼴」 section, and answers what is left to
/// the app.
pub fn apply_font_intent(
    downloads: &mut FontDownloads<&'static str>,
    intent: FontIntent,
) -> FontIntentEnd {
    let groups = |downloads: &FontDownloads<&'static str>| -> Vec<String> {
        downloads
            .store()
            .map(|s| s.groups().iter().map(|g| g.id.clone()).collect())
            .unwrap_or_default()
    };
    let forgot = match intent {
        FontIntent::Fetch(group) => {
            downloads.fetch([group.as_str()]);
            Ok(())
        }
        FontIntent::Forget(group) => downloads.forget(&group),
        FontIntent::Cancel => {
            downloads.cancel();
            Ok(())
        }
        FontIntent::FetchAll => {
            let groups = groups(downloads);
            downloads.fetch(groups.iter().map(String::as_str));
            Ok(())
        }
        FontIntent::ForgetAll => groups(downloads)
            .iter()
            .try_for_each(|g| downloads.forget(g)),
        #[cfg(not(target_arch = "wasm32"))]
        FontIntent::Reveal => {
            let folder = downloads.store().and_then(|s| s.fetched_folder());
            return folder.map_or(FontIntentEnd::Done, |folder| {
                FontIntentEnd::Reveal(folder.to_path_buf())
            });
        }
    };
    match forgot {
        Ok(()) => FontIntentEnd::Done,
        Err(_) => FontIntentEnd::Kept,
    }
}

impl App {
    /// [`font_set_rows`] of this app's fetches.
    pub(crate) fn font_set_rows(
        &self,
        ui: &mut Ui,
        first: impl FnOnce(&mut Ui),
    ) -> Vec<FontIntent> {
        let names = (&self.look, &self.l10n, self.texts.fonts);
        font_set_rows(ui, names, &self.font_downloads, first)
    }

    /// Does what the user did in the 「글꼴」 section.
    pub(crate) fn apply_font_intent(&mut self, intent: FontIntent) {
        match apply_font_intent(&mut self.font_downloads, intent) {
            FontIntentEnd::Done => {}
            FontIntentEnd::Kept => self.notify(Message::from(keys::APP_REASON_WRITE)),
            #[cfg(not(target_arch = "wasm32"))]
            FontIntentEnd::Reveal(folder) => self.reveal_folder(&folder),
        }
    }
}
