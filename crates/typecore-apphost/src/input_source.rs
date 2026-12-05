//! The keyboard input source the system holds selected on macOS, as its preferences file
//! `~/Library/Preferences/com.apple.HIToolbox.plist` states it, for the app's log: a line that
//! records a key typed into words names the source the key came through.
//!
//! The file is read at the moment of the line; nothing is cached, so a switch the system has
//! written is read by the next line.

use std::fmt;
use std::path::PathBuf;

use plist::{Dictionary, Value};

/// The preferences file of the input sources, under the home folder.
const PREFERENCES: &str = "Library/Preferences/com.apple.HIToolbox.plist";

/// The array of the sources selected now.
const SELECTED: &str = "AppleSelectedInputSources";

/// The selected keyboard input source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputSource {
    /// An input method's mode, by its identifier (`com.apple.inputmethod.Korean.2SetKorean`).
    Mode(String),
    /// A keyboard layout, by its name (`ABC`).
    Layout(String),
}

impl fmt::Display for InputSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InputSource::Mode(id) => f.write_str(id),
            InputSource::Layout(name) => write!(f, "layout {name}"),
        }
    }
}

/// Why the selected source was not read.
#[derive(Debug)]
pub enum SourceUnread {
    /// The system names no home folder.
    NoHome,
    /// The preferences file could not be read or parsed.
    File(plist::Error),
    /// The file holds no selected keyboard source.
    NoneSelected,
}

impl fmt::Display for SourceUnread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SourceUnread::NoHome => f.write_str("no home folder"),
            SourceUnread::File(why) => write!(f, "the preferences file: {why}"),
            SourceUnread::NoneSelected => f.write_str("no keyboard source selected"),
        }
    }
}

/// The keyboard input source selected now, read from the user's preferences file.
///
/// # Errors
///
/// When the file cannot be found or read, or names no keyboard source selected.
pub fn selected() -> Result<InputSource, SourceUnread> {
    let path: PathBuf = dirs::home_dir()
        .ok_or(SourceUnread::NoHome)?
        .join(PREFERENCES);
    let value = Value::from_file(path).map_err(SourceUnread::File)?;
    selected_in(&value).ok_or(SourceUnread::NoneSelected)
}

/// The keyboard source among the sources `preferences` holds selected: an input method's mode,
/// else a keyboard layout. A source that takes no keys (the accent menu of a held key, the
/// character viewer) is passed over.
#[must_use]
pub fn selected_in(preferences: &Value) -> Option<InputSource> {
    let sources = preferences
        .as_dictionary()?
        .get(SELECTED)?
        .as_array()?
        .iter()
        .filter_map(Value::as_dictionary);
    let mut layout = None;
    for source in sources {
        match text(source, "InputSourceKind") {
            Some("Input Mode") => {
                if let Some(mode) = text(source, "Input Mode") {
                    return Some(InputSource::Mode(mode.to_owned()));
                }
            }
            Some("Keyboard Layout") => {
                if let Some(name) = text(source, "KeyboardLayout Name") {
                    layout.get_or_insert_with(|| InputSource::Layout(name.to_owned()));
                }
            }
            _ => {}
        }
    }
    layout
}

fn text<'a>(source: &'a Dictionary, key: &str) -> Option<&'a str> {
    source.get(key).and_then(Value::as_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(pairs: &[(&str, &str)]) -> Value {
        Value::Dictionary(
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), Value::String((*v).to_owned())))
                .collect(),
        )
    }

    fn preferences(selected: Vec<Value>) -> Value {
        Value::Dictionary(
            [(SELECTED.to_owned(), Value::Array(selected))]
                .into_iter()
                .collect(),
        )
    }

    /// The Korean mode is read past the accent menu listed before it, and a layout alone is
    /// read by its name.
    #[test]
    fn the_keyboard_source_is_read_past_the_sources_that_take_no_keys() {
        let korean = preferences(vec![
            source(&[
                ("Bundle ID", "com.apple.PressAndHold"),
                ("InputSourceKind", "Non Keyboard Input Method"),
            ]),
            source(&[
                ("Bundle ID", "com.apple.inputmethod.Korean"),
                ("Input Mode", "com.apple.inputmethod.Korean.2SetKorean"),
                ("InputSourceKind", "Input Mode"),
            ]),
        ]);
        assert_eq!(
            selected_in(&korean),
            Some(InputSource::Mode(
                "com.apple.inputmethod.Korean.2SetKorean".to_owned()
            ))
        );
        let abc = preferences(vec![source(&[
            ("InputSourceKind", "Keyboard Layout"),
            ("KeyboardLayout Name", "ABC"),
        ])]);
        assert_eq!(
            selected_in(&abc).map(|s| s.to_string()),
            Some("layout ABC".to_owned())
        );
        assert_eq!(selected_in(&preferences(Vec::new())), None);
    }
}
