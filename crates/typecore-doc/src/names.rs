//! The names of a document's files as file systems compare them. Two paths that differ in letter
//! case alone name one file on macOS and Windows, and on macOS so do two that differ in how a
//! letter is composed (a Hangul syllable written as one character or as its jamo): a file written
//! at the second would replace the first.

use std::collections::BTreeMap;

use unicode_normalization::UnicodeNormalization;

/// Names taken, each path counted under the name file systems compare it by.
///
/// Bound: one entry per path taken. Work: a lookup per question.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileNames(BTreeMap<String, usize>);

/// `path` as file systems compare it.
fn compared(path: &str) -> String {
    match path.is_ascii() {
        true => path.to_ascii_lowercase(),
        false => path.nfc().flat_map(char::to_lowercase).nfc().collect(),
    }
}

impl FileNames {
    /// Whether a file written at `path` would stand on one whose name is taken.
    #[must_use]
    pub fn holds(&self, path: &str) -> bool {
        self.0.contains_key(&compared(path))
    }

    /// Takes the name of the file at `path`.
    pub fn take(&mut self, path: &str) {
        *self.0.entry(compared(path)).or_default() += 1;
    }

    /// Gives back the name of the file at `path`, taken once before.
    pub(crate) fn give_back(&mut self, path: &str) {
        let name = compared(path);
        match self.0.get_mut(&name) {
            Some(count) if *count > 1 => *count -= 1,
            _ => {
                self.0.remove(&name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_taken_in_any_letter_case_and_composition() {
        let mut names = FileNames::default();
        names.take("img/Logo.png");
        // The syllables composed; the same as jamo is the path a macOS file dialog hands over.
        names.take("img/로고.png");
        for path in [
            "img/Logo.png",
            "img/logo.PNG",
            "IMG/logo.png",
            "img/\u{1105}\u{1169}\u{1100}\u{1169}.png",
        ] {
            assert!(names.holds(path), "{path}");
        }
        for path in ["img/logo-2.png", "logo.png", "img/로그.png"] {
            assert!(!names.holds(path), "{path}");
        }
    }

    #[test]
    fn a_name_two_paths_take_is_free_once_both_are_gone() {
        let mut names = FileNames::default();
        names.take("img/a.png");
        names.take("img/A.png");
        names.give_back("img/a.png");
        assert!(names.holds("img/a.png"));
        names.give_back("img/A.png");
        assert_eq!(names, FileNames::default());
    }
}
