//! The text around the caret as the input method reads it: what the application published
//! last, in UTF-16 units, kept current between two publications with what the input method
//! wrote since.

use std::ffi::c_void;
use std::ops::Range;

use core_foundation::array::{CFArrayGetCount, CFArrayGetValueAtIndex};
use core_foundation::base::{CFEqual, CFRelease, CFTypeRef, TCFType};
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::CFString;

use super::ffi;
use crate::platform::macos::{ImeReplacement, ImeSurroundingText};

/// How many replacements wait for the application at most; the oldest is dropped past it.
const REPLACEMENTS_KEPT: usize = 8;

#[derive(Debug)]
pub(super) struct ImeText {
    units: Vec<u16>,
    /// What the next text replaces: the selection, or the range a composition stands over.
    selection: Range<usize>,
}

/// Whether `unit` starts a character: every unit but the second of a surrogate pair.
fn starts_char(unit: u16) -> bool {
    !(0xDC00..=0xDFFF).contains(&unit)
}

fn chars_in(units: &[u16]) -> usize {
    units.iter().filter(|unit| starts_char(**unit)).count()
}

impl ImeText {
    pub(super) fn new(surrounding: &ImeSurroundingText) -> Self {
        let text = surrounding.text();
        let units_before = |bytes: usize| text[..bytes].encode_utf16().count();
        let cursor = units_before(surrounding.cursor());
        let anchor = units_before(surrounding.anchor());
        Self {
            units: text.encode_utf16().collect(),
            selection: cursor.min(anchor)..cursor.max(anchor),
        }
    }

    pub(super) fn selection(&self) -> Range<usize> {
        self.selection.clone()
    }

    /// `range` kept inside the text, when it touches the selection: the selection widened
    /// to hold it. `None` for a range apart from the selection, which no event can name.
    fn joined(&self, range: &Range<usize>) -> Option<Range<usize>> {
        let start = range.start.min(self.units.len());
        let end = range.end.clamp(start, self.units.len());
        if end < self.selection.start || start > self.selection.end {
            return None;
        }
        Some(start.min(self.selection.start)..end.max(self.selection.end))
    }

    /// The characters `range` takes before and after the selection, when it touches the
    /// selection and takes any.
    pub(super) fn around(&self, range: &Range<usize>) -> Option<(usize, usize)> {
        let joined = self.joined(range)?;
        let before = chars_in(&self.units[joined.start..self.selection.start]);
        let after = chars_in(&self.units[self.selection.end..joined.end]);
        (before + after > 0).then_some((before, after))
    }

    /// A composition stands over `range` and the selection from now on.
    pub(super) fn compose_over(&mut self, range: &Range<usize>) {
        if let Some(joined) = self.joined(range) {
            self.selection = joined;
        }
    }

    /// `text` written over the selection, and over `range` when it touches the selection:
    /// the caret stands after it.
    pub(super) fn write(&mut self, range: Option<&Range<usize>>, text: &str) {
        let over = range.and_then(|range| self.joined(range)).unwrap_or_else(|| self.selection());
        let written: Vec<u16> = text.encode_utf16().collect();
        let caret = over.start + written.len();
        self.units.splice(over, written);
        self.selection = caret..caret;
    }

    /// The units of `range` of the text with `marked` standing over the selection, and the
    /// range they are, kept inside that text.
    pub(super) fn substring(
        &self,
        marked: &[u16],
        range: &Range<usize>,
    ) -> (Range<usize>, Vec<u16>) {
        let length = self.units.len() - self.selection.len() + marked.len();
        let start = range.start.min(length);
        let end = range.end.clamp(start, length);
        let units = self.units[..self.selection.start]
            .iter()
            .chain(marked)
            .chain(&self.units[self.selection.end..])
            .skip(start)
            .take(end - start)
            .copied()
            .collect();
        (start..end, units)
    }
}

/// Whether the input source `id` names is a keyboard layout: not an input method, nor one of
/// an input method's modes, nor a source the system does not list.
fn names_keyboard_layout(id: &str) -> bool {
    let id = CFString::new(id);
    // SAFETY: the key is a constant string of the system, the list is checked and released
    // here, and the source read is one the list holds until then.
    unsafe {
        let key = CFString::wrap_under_get_rule(ffi::kTISPropertyInputSourceID);
        let wanted = CFDictionary::from_CFType_pairs(&[(key, id)]);
        let sources = ffi::TISCreateInputSourceList(wanted.as_concrete_TypeRef(), ffi::FALSE);
        if sources.is_null() {
            return false;
        }
        let layout = CFArrayGetCount(sources) > 0 && {
            let source = CFArrayGetValueAtIndex(sources, 0) as ffi::TISInputSourceRef;
            let kind = ffi::TISGetInputSourceProperty(source, ffi::kTISPropertyInputSourceType);
            !kind.is_null()
                && CFEqual(kind as CFTypeRef, ffi::kTISTypeKeyboardLayout as CFTypeRef) != 0
        };
        CFRelease(sources as *const c_void);
        layout
    }
}

/// Whether the current input source is a keyboard layout, asked of the system once for each
/// change of its identifier.
#[derive(Debug, Default)]
pub(super) struct SourceKind(Option<(String, bool)>);

impl SourceKind {
    /// Whether `source`, the identifier of the current input source, is a keyboard layout.
    pub(super) fn is_keyboard_layout(&mut self, source: String) -> bool {
        match &self.0 {
            Some((known, layout)) if *known == source => *layout,
            _ => {
                let layout = names_keyboard_layout(&source);
                self.0 = Some((source, layout));
                layout
            },
        }
    }
}

/// The replacements the application has not taken yet, oldest first.
#[derive(Debug, Default)]
pub(super) struct Replacements(Vec<ImeReplacement>);

impl Replacements {
    pub(super) fn push(&mut self, replacement: ImeReplacement) {
        if self.0.len() == REPLACEMENTS_KEPT {
            self.0.remove(0);
        }
        self.0.push(replacement);
    }

    pub(super) fn take(&mut self) -> Vec<ImeReplacement> {
        std::mem::take(&mut self.0)
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str, cursor: usize, anchor: usize) -> ImeText {
        ImeText::new(&ImeSurroundingText::new(text, cursor, anchor).unwrap())
    }

    #[test]
    fn the_selection_is_counted_in_utf16_units() {
        // "é" is two bytes and one unit, "😀" four bytes and two units.
        assert_eq!(text("é😀x", 6, 6).selection(), 3..3);
        assert_eq!(text("é😀x", 7, 2).selection(), 1..4);
    }

    #[test]
    fn a_range_before_the_caret_is_counted_in_characters() {
        let held = text("ge", 2, 2);
        assert_eq!(held.around(&(1..2)), Some((1, 0)));
        // A surrogate pair before the caret is one character.
        assert_eq!(text("a😀", 5, 5).around(&(1..3)), Some((1, 0)));
        assert_eq!(text("abcd", 2, 2).around(&(1..4)), Some((1, 2)));
        // Inside the selection there is nothing more to take, and apart from it no answer.
        assert_eq!(text("abcd", 1, 3).around(&(1..3)), None);
        assert_eq!(text("abcd", 4, 4).around(&(0..2)), None);
    }

    #[test]
    fn text_written_over_a_range_leaves_the_caret_after_it() {
        let mut held = text("ge", 2, 2);
        held.write(Some(&(1..2)), "é");
        assert_eq!(held.selection(), 2..2);
        assert_eq!(held.substring(&[], &(0..9)), (0..2, "gé".encode_utf16().collect()));
        held.write(None, "x");
        assert_eq!(held.substring(&[], &(0..9)), (0..3, "géx".encode_utf16().collect()));
    }

    #[test]
    fn a_composition_stands_over_the_range_it_replaces() {
        let mut held = text("gu", 2, 2);
        held.compose_over(&(1..2));
        assert_eq!(held.selection(), 1..2);
        let marked: Vec<u16> = "ù".encode_utf16().collect();
        assert_eq!(held.substring(&marked, &(0..9)), (0..2, "gù".encode_utf16().collect()));
        held.write(None, "ú");
        assert_eq!(held.substring(&[], &(0..9)), (0..2, "gú".encode_utf16().collect()));
    }

    #[test]
    fn the_oldest_replacement_is_dropped_past_the_bound() {
        let mut kept = Replacements::default();
        for n in 0..REPLACEMENTS_KEPT + 2 {
            kept.push(ImeReplacement {
                text: n.to_string(),
                commit: true,
                before_chars: 1,
                after_chars: 0,
            });
        }
        let taken = kept.take();
        assert_eq!(taken.len(), REPLACEMENTS_KEPT);
        assert_eq!(taken[0].text, "2");
        assert!(kept.take().is_empty());
    }
}
