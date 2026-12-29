//! The integration tests of the crate, linked as one binary: each test file is a module here.

mod common;
#[path = "common/pseudo.rs"]
mod pseudo;

mod access;
mod button_size;
mod color_picker;
mod entry_sends;
mod field_height;
mod field_ime;
mod find_popover;
mod front;
mod gesture;
mod hosts;
mod icon_build;
mod icons;
mod key_order;
mod lint;
mod lint_paths;
mod list_edit;
mod long_words;
mod look;
mod menu_reason;
mod menu_rows;
mod menu_size;
mod menu_toggle;
mod narrow_settings;
mod pace;
mod pane_sizes;
mod panes;
mod scroll_thumb;
mod status_ends;
mod themes;
mod toolbar_size;
mod touch_page;
mod widgets;
