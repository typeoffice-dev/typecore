//! The widgets every viewer screen draws (viewer.md 「위젯」). Each takes its text as
//! [`ScreenText`] and draws from the tokens; none keeps state between frames beyond what egui
//! keeps for focus and pointer.

mod about;
mod button;
mod catalogue;
mod checkbox;
mod color_picker;
mod command_bar;
mod command_button;
mod dialog;
mod disclosure;
mod dropdown;
mod entry;
mod failure;
mod field;
mod field_compose;
mod focus;
mod fold;
mod hatch;
mod host;
mod keys;
mod layout;
mod license_table;
mod list;
mod list_option;
mod logo;
mod menu;
mod message;
mod outline;
mod overlay;
pub mod page;
mod page_title;
mod pane_close;
mod panes;
mod popover;
mod radio;
mod settings;
mod side_menu;
mod start;
mod status;
mod swatches;
mod text;
mod title_bar;
mod toolbar;
mod variant_bar;
mod warning_line;
mod wrap;
mod zoom;

use std::sync::Arc;

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Color32, FontFamily, FontId, Galley, Id, Rect, Response, Role, Sense, Ui, UiBuilder, WidgetInfo,
};
use typecore_l10n::ScreenText;

pub use about::{AboutCard, Crumb};
pub use button::Button;
pub use catalogue::{CATALOGUE, CatalogueEntry};
pub use checkbox::Checkbox;
pub use color_picker::{ColorPicker, PickerAnswer, PickerState};
pub use command_bar::{
    FindField, FindStep, FindSteps, Toolbar, ToolbarCommand, ToolbarItem, ToolbarResponse,
};
pub use command_button::{CommandButton, Place};
pub use dialog::{
    ButtonPlace, Dialog, DialogButton, DialogKind, DialogResponse, DialogSize, body_room,
    list_height,
};
pub use disclosure::{Disclosure, tree_item};
pub use dropdown::{Dropdown, ToggleOption, ValueList};
pub use entry::{Entered, EntryLayouter, TextEntry};
pub use failure::{BuildFailure, ErrorRow, FailedPage};
pub use field::TextField;
pub use focus::{focus_ring, focus_ring_except, focus_shown};
pub use fold::FoldSection;
pub use hatch::hatch;
pub use host::{
    Bar, BarAction, BarOutcome, DialogHost, DialogLayout, DialogOutcome, DialogSpec, MessageHost,
    PopoverHost,
};
pub use keys::{KeyCap, KeyRow, key_card, key_columns};
pub use layout::{
    Edge, Surface, WindowLayout, button_row, rule, scrolled, scrolled_across, scrolled_past,
};
pub use license_table::{LicenseRow, LicenseTable};
pub use list::{
    HeaderMenu, HeaderRows, ListDrag, ListPlace, ListResponse, ListRow, ListSection, Renamed,
    SectionName, SectionedList,
};
pub use list_option::ListOption;
pub use logo::{Logo, LogoError, rasterize_logo};
pub use menu::{
    ContextItem, ContextRow, MenuAnswer, MenuItem, MenuKind, RowCheck, context_menu,
    context_menu_answer, context_menu_at, context_menu_items, light_submenu, list_heading,
    menu_frame, menu_heading, menu_separator, why_disabled, why_disabled_with,
};
pub use message::{MessageBar, MessageBarResponse, MessageKind};
pub use outline::{Outline, OutlineAnswer, OutlineEntry, OutlinePlace, apply_outline};
pub use overlay::{Drawer, OverlayResponse, Sheet};
pub use page_title::PageTitle;
pub use pane_close::PaneClose;
pub use panes::{PaneStep, Panes, stands_for_pane};
pub use popover::{Report, ReportAnswer, ReportRow, ReportSection, report_frame};
pub use radio::{Radio, radio_dot};
pub use settings::{AppearanceGroup, SettingGroup, SettingRow, StartGroup, StartPick};
pub use side_menu::{SideMenu, SideMenuAnswer, SideMenuEntry};
pub use start::{
    RecentAction, RecentEntry, RecentKind, RecentList, RecentTexts, StartAction, StartPage,
    StartTexts,
};
pub use status::{StatusSegment, StatusState, status_bar_frame, status_group};
pub use swatches::Swatches;
pub use text::{Label, Notice, Tone};
pub use title_bar::{TitleBar, TitleBarResponse, TitleMore};
pub use toolbar::{ToolbarButton, toolbar_frame, toolbar_separator};
pub use variant_bar::{VariantAxis, VariantBar};
pub use warning_line::WarningLine;
pub use wrap::{wrap_job, wrap_text};
pub use zoom::{ZoomAnswer, ZoomNames, ZoomSlider};

pub use crate::tokens::dialog::DIALOG_WIDTH;
pub use crate::tokens::recent::RECENT_LIMIT;
pub use crate::tokens::settings::SETTING_VALUE_WIDTH;
pub use crate::tokens::status::STATUS_BAR_HEIGHT;
pub use crate::tokens::toolbar::TOOLBAR_HEIGHT;

/// `text` laid out on one line in `size` points of `family`, in `color`.
fn line(ui: &Ui, text: &ScreenText, size: f32, family: FontFamily, color: Color32) -> Arc<Galley> {
    ui.painter()
        .layout_no_wrap(text.as_str().to_owned(), FontId::new(size, family), color)
}

/// `text` laid out on one line, cut with an ellipsis to fit `width`.
fn line_within(ui: &Ui, text: &str, size: f32, color: Color32, width: f32) -> Arc<Galley> {
    line_cut(ui, text, FontId::proportional(size), color, width)
}

/// [`line_within`] in `font`.
fn line_cut(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

/// `text` laid out to wrap at `width`, in `size` points.
fn wrapped(ui: &Ui, text: &ScreenText, size: f32, color: Color32, width: f32) -> Arc<Galley> {
    wrap_text(
        ui,
        text.as_str().to_owned(),
        FontId::new(size, FontFamily::Proportional),
        color,
        width,
    )
}

/// Gives the screen reader node of `response` the description `text`: what a widget draws
/// under its name (a checkbox's or a setting's explanation), or what a screen draws apart from
/// the widget that it explains.
pub fn describe(response: &Response, text: &ScreenText) {
    let description = text.as_str().to_owned();
    response
        .ctx
        .accesskit_node_builder(response.id, move |node| {
            node.set_description(description);
        });
}

/// Names `response` to screen readers as a widget of `kind` called `text`.
fn name(response: &Response, kind: Role, enabled: bool, text: &ScreenText) {
    let label = text.as_str().to_owned();
    response.widget_info(move || WidgetInfo::labeled(kind, enabled, label.clone()));
}

/// Names each cell of a table row to screen readers: a node of `role` for each `(rect, text)`
/// with text, under the node `parent` (the row, or the table for a header row), in column
/// order. The nodes sense no press, so the row keeps the pointer.
pub fn table_cells(ui: &mut Ui, parent: Id, role: Role, cells: &[(Rect, &str)]) {
    let inside = ui.new_child(
        UiBuilder::new()
            .max_rect(ui.max_rect())
            .accessibility_parent(parent),
    );
    for (column, (rect, text)) in cells.iter().enumerate() {
        if text.is_empty() {
            continue;
        }
        let label = (*text).to_owned();
        inside
            .interact(*rect, parent.with(("cell", column)), Sense::hover())
            .widget_info(move || WidgetInfo::labeled(role, true, &label));
    }
}
