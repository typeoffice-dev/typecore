//! The desktop shell an app built on the shared library runs in: what it asks of the system
//! beside its windows.

// One of the five modules of the crate that may use `unsafe`: it receives macOS's
// open-documents events and nothing else (see its documentation).
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub mod open_documents;
// Another: it installs the event monitor that reads macOS's click counts and nothing else. The
// third is `print::sheets`, the view that tells AppKit the pages of a print.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub mod click_counts;
// The fourth: it shows macOS's photo picker, takes its answer and does nothing else.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub mod photo_picker;
// The fifth: it observes macOS's notices of a moved window and does nothing else.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub mod window_moves;

#[cfg(not(target_arch = "wasm32"))]
pub mod colour;
#[cfg(target_os = "macos")]
pub mod dialog_language;
#[cfg(not(target_arch = "wasm32"))]
pub mod dialogs;
#[cfg(not(target_arch = "wasm32"))]
pub mod editor;
#[cfg(not(target_arch = "wasm32"))]
pub mod export;
#[cfg(not(target_arch = "wasm32"))]
pub mod fonts;
#[cfg(not(target_arch = "wasm32"))]
pub mod host;
#[cfg(target_os = "macos")]
pub mod menu;
#[cfg(not(target_arch = "wasm32"))]
pub mod motion;
#[cfg(not(target_arch = "wasm32"))]
pub mod print;
