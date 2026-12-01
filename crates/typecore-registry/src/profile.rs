//! Lint profiles (`docs/design/agent-authoring.md`, lint profiles): a module is checked as
//! authored unless it is marked imported, by its first line or by a path rule of the deck
//! config. The profile is a module's, never an element's.

use std::collections::BTreeSet;

/// The first line the printer writes into every module it prints, which marks the module
/// as imported (`docs/design/import-restructuring.md`, the imported module's mark).
pub const IMPORT_MARKER: &str = "// typecore: imported";

/// The marks earlier printers wrote, which still mark a module as imported: decks keep them.
const EARLIER_IMPORT_MARKERS: &[&str] = &["// slideglance: imported"];

/// The rule set a module is checked with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Profile {
    /// Every registry check and every lint rule.
    Authored,
    /// The registry checks only: the module keeps the original deck's hex colors, library
    /// forms with residue and schema props.
    Imported,
}

/// Whether a module's source starts with the import marker.
pub fn is_marked(source: &str) -> bool {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let first = source.lines().next().map(str::trim_end);
    first.is_some_and(|line| line == IMPORT_MARKER || EARLIER_IMPORT_MARKERS.contains(&line))
}

/// A path pattern of the deck config: `/`-separated segments, `*` any run of characters
/// within a segment, `?` one character, and a `**` segment any number of segments.
pub fn glob_matches(pattern: &str, path: &str) -> bool {
    let pattern: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    let path: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    segments_match(&pattern, &path)
}

fn segments_match(pattern: &[&str], path: &[&str]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => (0..=path.len()).any(|skip| segments_match(rest, &path[skip..])),
        Some((first, rest)) => match path.split_first() {
            Some((segment, others)) => {
                segment_matches(first.as_bytes(), segment.as_bytes())
                    && segments_match(rest, others)
            }
            None => false,
        },
    }
}

fn segment_matches(pattern: &[u8], text: &[u8]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some((b'*', rest)) => (0..=text.len()).any(|skip| segment_matches(rest, &text[skip..])),
        Some((b'?', rest)) => {
            // One character, which may take several bytes.
            let width = text.first().map_or(0, |b| utf8_width(*b)).min(text.len());
            width > 0 && segment_matches(rest, &text[width..])
        }
        Some((c, rest)) => text.first() == Some(c) && segment_matches(rest, &text[1..]),
    }
}

fn utf8_width(first: u8) -> usize {
    match first {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        _ => 4,
    }
}

/// The deck config's path rules: the modules checked as imported and those checked as
/// authored whatever their first line says. A path both name is authored.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfileRules {
    pub imported: Vec<String>,
    pub authored: Vec<String>,
}

/// The profile of every module of a deck.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Profiles {
    imported: BTreeSet<String>,
}

impl Profiles {
    /// The profiles of `modules` (deck-relative path and source text): a module a path rule
    /// of `rules` names takes that rule's profile, whatever its first line says; any other
    /// module is imported when its first line is the import marker.
    pub fn new<'f, I>(modules: I, rules: &ProfileRules) -> Self
    where
        I: IntoIterator<Item = (&'f str, &'f str)>,
    {
        let named = |list: &[String], path: &str| list.iter().any(|r| glob_matches(r, path));
        let imported = modules
            .into_iter()
            .filter(|(path, source)| {
                if named(&rules.authored, path) {
                    false
                } else {
                    named(&rules.imported, path) || is_marked(source)
                }
            })
            .map(|(path, _)| path.to_string())
            .collect();
        Profiles { imported }
    }

    /// These profiles with each of `modules` (deck-relative path, and its source text or
    /// `None` for one the deck no longer has) taken anew as [`Profiles::new`] takes it.
    pub fn updated<'f, I>(&self, modules: I, rules: &ProfileRules) -> Self
    where
        I: IntoIterator<Item = (&'f str, Option<&'f str>)>,
    {
        let mut out = self.clone();
        for (path, source) in modules {
            out.imported.remove(path);
            if let Some(source) = source {
                out.imported
                    .extend(Profiles::new([(path, source)], rules).imported);
            }
        }
        out
    }

    /// The profile of the module at `file`. A file no module is (an element built with no
    /// source) is authored.
    pub fn of(&self, file: &str) -> Profile {
        if self.imported.contains(file) {
            Profile::Imported
        } else {
            Profile::Authored
        }
    }

    /// The profile an element written at `source` is checked with. An element with no
    /// source was written in no module and is checked by no lint rule.
    pub fn at(&self, source: Option<&crate::node::Source>) -> Option<Profile> {
        source.map(|s| self.of(&s.file))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_marker_is_the_first_line_only() {
        assert!(is_marked("// typecore: imported\nexport default 1;\n"));
        assert!(is_marked("// slideglance: imported\nexport default 1;\n"));
        assert!(is_marked("\u{feff}// slideglance: imported  \r\nx"));
        assert!(!is_marked("\n// slideglance: imported\n"));
        assert!(!is_marked("// slideglance: imported later\n"));
    }

    #[test]
    fn globs_match_by_segment() {
        assert!(glob_matches("slides/*.tsx", "slides/a.tsx"));
        assert!(!glob_matches("slides/*.tsx", "slides/old/a.tsx"));
        assert!(glob_matches("slides/**/*.tsx", "slides/old/a.tsx"));
        assert!(glob_matches("slides/**", "slides/a.tsx"));
        assert!(glob_matches("**/imported-?.tsx", "x/y/imported-한.tsx"));
        assert!(!glob_matches("masters/*", "slides/a.tsx"));
    }

    #[test]
    fn a_rule_or_the_marker_makes_a_module_imported() {
        let files = [
            ("deck.tsx", "export default 1;"),
            ("slides/a.tsx", "// typecore: imported\nexport default 1;"),
            ("legacy/b.tsx", "export default 1;"),
            (
                "slides/c.tsx",
                "// slideglance: imported\nexport default 1;",
            ),
        ];
        let rules = ProfileRules {
            imported: vec!["legacy/**".to_string()],
            authored: vec!["slides/c.tsx".to_string()],
        };
        let profiles = Profiles::new(files, &rules);
        assert_eq!(profiles.of("deck.tsx"), Profile::Authored);
        assert_eq!(profiles.of("slides/a.tsx"), Profile::Imported);
        assert_eq!(profiles.of("legacy/b.tsx"), Profile::Imported);
        // The rule outranks the marker.
        assert_eq!(profiles.of("slides/c.tsx"), Profile::Authored);
        assert_eq!(profiles.at(None), None);
    }
}
